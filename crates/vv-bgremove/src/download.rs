use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

use crate::model::{Ben3Variant, part_path, resolve_model_path};

const STREAM_CHUNK_BYTES: usize = 64 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DownloadStatus {
    Idle,
    Downloading {
        variant: Ben3Variant,
        downloaded_bytes: u64,
        total_bytes: u64,
    },
    Completed {
        variant: Ben3Variant,
        path: PathBuf,
    },
    Cancelled,
    Failed(String),
}

impl DownloadStatus {
    pub fn is_active(&self) -> bool {
        matches!(self, Self::Downloading { .. })
    }

    pub fn fraction(&self) -> Option<f32> {
        match *self {
            Self::Downloading {
                downloaded_bytes,
                total_bytes,
                ..
            } if total_bytes > 0 => Some((downloaded_bytes as f64 / total_bytes as f64) as f32),
            _ => None,
        }
    }
}

struct SharedState {
    downloaded: AtomicU64,
    total: AtomicU64,
    cancel: AtomicBool,
    phase: Mutex<DownloadPhase>,
}

#[derive(Debug, Clone)]
enum DownloadPhase {
    Downloading(Ben3Variant),
    Completed(Ben3Variant, PathBuf),
    Cancelled,
    Failed(String),
}

/// Background streaming downloader for BEN3 ONNX weights. Writes directly to
/// disk in 64 KiB chunks into a `.part` file and renames atomically on success.
pub struct ModelDownloader {
    shared: Arc<SharedState>,
    handle: Option<JoinHandle<()>>,
}

impl ModelDownloader {
    pub fn start(
        custom_dir: Option<&Path>,
        variant: Ben3Variant,
        on_update: Option<Arc<dyn Fn() + Send + Sync>>,
    ) -> Self {
        let dest = resolve_model_path(custom_dir, variant);
        Self::start_from_url(variant.download_url().to_string(), dest, variant, on_update)
    }

    pub fn start_from_url(
        url: String,
        dest: PathBuf,
        variant: Ben3Variant,
        on_update: Option<Arc<dyn Fn() + Send + Sync>>,
    ) -> Self {
        let shared = Arc::new(SharedState {
            downloaded: AtomicU64::new(0),
            total: AtomicU64::new(variant.approx_size_bytes()),
            cancel: AtomicBool::new(false),
            phase: Mutex::new(DownloadPhase::Downloading(variant)),
        });
        let worker_shared = Arc::clone(&shared);
        let handle = std::thread::Builder::new()
            .name("ben3-download".into())
            .spawn(move || {
                run_download(&url, &dest, variant, &worker_shared, on_update.as_deref());
            })
            .ok();
        Self { shared, handle }
    }

    pub fn cancel(&self) {
        self.shared.cancel.store(true, Ordering::Relaxed);
    }

    pub fn status(&self) -> DownloadStatus {
        let phase = self.shared.phase.lock().unwrap().clone();
        match phase {
            DownloadPhase::Downloading(variant) => DownloadStatus::Downloading {
                variant,
                downloaded_bytes: self.shared.downloaded.load(Ordering::Relaxed),
                total_bytes: self.shared.total.load(Ordering::Relaxed),
            },
            DownloadPhase::Completed(variant, path) => DownloadStatus::Completed { variant, path },
            DownloadPhase::Cancelled => DownloadStatus::Cancelled,
            DownloadPhase::Failed(err) => DownloadStatus::Failed(err),
        }
    }

    pub fn is_finished(&self) -> bool {
        !self.status().is_active()
    }
}

impl Drop for ModelDownloader {
    fn drop(&mut self) {
        self.cancel();
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

fn notify(cb: Option<&(dyn Fn() + Send + Sync)>) {
    if let Some(cb) = cb {
        cb();
    }
}

fn run_download(
    url: &str,
    dest: &Path,
    variant: Ben3Variant,
    shared: &SharedState,
    on_update: Option<&(dyn Fn() + Send + Sync)>,
) {
    if let Some(parent) = dest.parent()
        && let Err(e) = fs::create_dir_all(parent)
    {
        *shared.phase.lock().unwrap() =
            DownloadPhase::Failed(format!("Cannot create models directory: {e}"));
        notify(on_update);
        return;
    }

    let tmp = part_path(dest);
    let result = stream_to_file(url, &tmp, shared, on_update);
    match result {
        Ok(()) => {
            if shared.cancel.load(Ordering::Relaxed) {
                let _ = fs::remove_file(&tmp);
                *shared.phase.lock().unwrap() = DownloadPhase::Cancelled;
            } else if let Err(e) = fs::rename(&tmp, dest) {
                let _ = fs::remove_file(&tmp);
                *shared.phase.lock().unwrap() =
                    DownloadPhase::Failed(format!("Failed to finalize model file: {e}"));
            } else {
                *shared.phase.lock().unwrap() =
                    DownloadPhase::Completed(variant, dest.to_path_buf());
            }
        }
        Err(e) => {
            let _ = fs::remove_file(&tmp);
            if shared.cancel.load(Ordering::Relaxed) {
                *shared.phase.lock().unwrap() = DownloadPhase::Cancelled;
            } else {
                *shared.phase.lock().unwrap() = DownloadPhase::Failed(e);
            }
        }
    }
    notify(on_update);
}

pub(crate) fn build_http_agent() -> ureq::Agent {
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    let tls_provider = ureq::tls::TlsProvider::NativeTls;
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    let tls_provider = ureq::tls::TlsProvider::Rustls;

    let tls = ureq::tls::TlsConfig::builder()
        .provider(tls_provider)
        .build();

    let config = ureq::Agent::config_builder()
        .tls_config(tls)
        .timeout_connect(Some(Duration::from_secs(30)))
        .timeout_recv_body(None)
        .max_redirects(10)
        .build();
    config.into()
}

fn stream_to_file(
    url: &str,
    tmp: &Path,
    shared: &SharedState,
    on_update: Option<&(dyn Fn() + Send + Sync)>,
) -> Result<(), String> {
    let agent = build_http_agent();
    let mut response = agent
        .get(url)
        .header("User-Agent", "Venturi-Video-Editor")
        .call()
        .map_err(|e| format!("Download request failed: {e}"))?;

    if let Some(len) = response
        .headers()
        .get("content-length")
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.parse::<u64>().ok())
        && len > 0
    {
        shared.total.store(len, Ordering::Relaxed);
    }

    let mut reader = response.body_mut().as_reader();
    let mut file = File::create(tmp).map_err(|e| format!("Cannot create file: {e}"))?;
    let mut buf = vec![0u8; STREAM_CHUNK_BYTES];
    let mut downloaded = 0u64;
    let mut last_notified = 0u64;

    loop {
        if shared.cancel.load(Ordering::Relaxed) {
            return Ok(());
        }
        let n = reader
            .read(&mut buf)
            .map_err(|e| format!("Network read failed: {e}"))?;
        if n == 0 {
            break;
        }
        file.write_all(&buf[..n])
            .map_err(|e| format!("Disk write failed: {e}"))?;
        downloaded += n as u64;
        shared.downloaded.store(downloaded, Ordering::Relaxed);
        if downloaded - last_notified >= 256 * 1024 {
            last_notified = downloaded;
            notify(on_update);
        }
    }

    file.flush().map_err(|e| format!("Disk flush failed: {e}"))?;
    shared.total.store(downloaded, Ordering::Relaxed);
    Ok(())
}
