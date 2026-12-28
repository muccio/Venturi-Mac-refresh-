//! Background batch processor that pre-computes BEN3 alpha masks for every
//! unique displayed source frame of a clip and stores them in the compact
//! compressed disk cache, unloading the ONNX session immediately on completion.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

use vv_core::{Clip, ClipId, ClipSource, FrameIdx, Project};

use crate::frame_provider::{bg_remove_source_id, frame_yuv_to_source_pixels};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BgBatchState {
    Running,
    Completed,
    Cancelled,
    Failed(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BgBatchProgress {
    pub clip_id: ClipId,
    pub processed: usize,
    pub total: usize,
    pub skipped_cached: usize,
    pub state: BgBatchState,
}

impl BgBatchProgress {
    pub fn is_running(&self) -> bool {
        self.state == BgBatchState::Running
    }

    pub fn fraction(&self) -> f32 {
        if self.total == 0 {
            1.0
        } else {
            (self.processed as f32 / self.total as f32).clamp(0.0, 1.0)
        }
    }
}

struct SharedBatch {
    clip_id: ClipId,
    processed: AtomicUsize,
    skipped_cached: AtomicUsize,
    total: usize,
    cancel: AtomicBool,
    state: Mutex<BgBatchState>,
}

/// Handle to a running (or finished) full-clip BEN3 background-removal job.
pub struct BgBatchJob {
    shared: Arc<SharedBatch>,
    handle: Option<JoinHandle<()>>,
}

/// Unique sorted source frames displayed across `clip`'s timeline span.
pub fn clip_unique_picture_frames(clip: &Clip) -> Vec<FrameIdx> {
    let mut frames: Vec<FrameIdx> = (clip.timeline_start..clip.timeline_end())
        .map(|t| clip.picture_frame_at(t))
        .collect();
    frames.sort_unstable();
    frames.dedup();
    frames
}

/// Counts how many of `clip`'s displayed source frames already have a baked
/// mask on disk for `(config, hypothesis)`, using a single directory scan.
pub fn clip_cached_mask_count(
    project: &Project,
    clip: &Clip,
    config: &vv_bgremove::Ben3Config,
    hypothesis: Option<u8>,
) -> (usize, usize) {
    let source_id = bg_remove_source_id(project, clip);
    let frames = clip_unique_picture_frames(clip);
    let total = frames.len();
    if total == 0 {
        return (0, 0);
    }
    let sample = vv_bgremove::cache::disk_mask_path(
        config.custom_models_dir.as_deref(),
        source_id,
        0,
        config.variant,
        hypothesis,
    );
    let Some(dir) = sample.parent() else {
        return (0, total);
    };
    let Ok(entries) = std::fs::read_dir(dir) else {
        return (0, total);
    };
    let existing: std::collections::HashSet<FrameIdx> = entries
        .flatten()
        .filter_map(|e| {
            let name = e.file_name();
            let s = name.to_str()?;
            let stem = s.strip_suffix(".vbm")?;
            stem.parse::<FrameIdx>().ok()
        })
        .collect();
    let cached = frames.iter().filter(|f| existing.contains(f)).count();
    (cached, total)
}

impl BgBatchJob {
    /// Starts pre-computing BEN3 masks for all unique displayed frames of `clip`.
    /// Returns `Err` if `clip` is not backed by a real media file (e.g. solid/text/compound).
    pub fn start(
        project: &Project,
        clip: &Clip,
        config: vv_bgremove::Ben3Config,
        hypothesis: Option<u8>,
        hw_decode: Vec<vv_media::HwDevice>,
        on_progress: Option<Arc<dyn Fn() + Send + Sync>>,
    ) -> Result<Self, String> {
        let ClipSource::Media(media_id) = clip.source else {
            return Err("Background removal batch only supports video/image media clips".into());
        };
        let item = project
            .media_pool
            .get(media_id)
            .ok_or_else(|| "Clip media not found in media pool".to_string())?;
        if item.compound.is_some() {
            return Err("Compound clips are not supported for direct frame batching".into());
        }
        let media_path = item.path.clone();
        let is_image = item.meta.is_image();
        let source_id = bg_remove_source_id(project, clip);
        let frames = clip_unique_picture_frames(clip);

        Ok(Self::start_raw(
            clip.id,
            source_id,
            media_path,
            is_image,
            frames,
            config,
            hypothesis,
            hw_decode,
            on_progress,
        ))
    }

    pub fn start_raw(
        clip_id: ClipId,
        source_id: u64,
        media_path: PathBuf,
        is_image: bool,
        frames: Vec<FrameIdx>,
        config: vv_bgremove::Ben3Config,
        hypothesis: Option<u8>,
        hw_decode: Vec<vv_media::HwDevice>,
        on_progress: Option<Arc<dyn Fn() + Send + Sync>>,
    ) -> Self {
        let shared = Arc::new(SharedBatch {
            clip_id,
            processed: AtomicUsize::new(0),
            skipped_cached: AtomicUsize::new(0),
            total: frames.len(),
            cancel: AtomicBool::new(false),
            state: Mutex::new(BgBatchState::Running),
        });
        let w_shared = Arc::clone(&shared);
        let handle = std::thread::Builder::new()
            .name("ben3-batch".into())
            .spawn(move || {
                run_batch(
                    source_id,
                    &media_path,
                    is_image,
                    &frames,
                    &config,
                    hypothesis,
                    &hw_decode,
                    &w_shared,
                    on_progress.as_deref(),
                );
            })
            .ok();
        Self { shared, handle }
    }

    pub fn cancel(&self) {
        self.shared.cancel.store(true, Ordering::Relaxed);
    }

    pub fn clip_id(&self) -> ClipId {
        self.shared.clip_id
    }

    pub fn progress(&self) -> BgBatchProgress {
        BgBatchProgress {
            clip_id: self.shared.clip_id,
            processed: self.shared.processed.load(Ordering::Relaxed),
            total: self.shared.total,
            skipped_cached: self.shared.skipped_cached.load(Ordering::Relaxed),
            state: self.shared.state.lock().unwrap().clone(),
        }
    }
}

impl Drop for BgBatchJob {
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

fn run_batch(
    source_id: u64,
    media_path: &std::path::Path,
    is_image: bool,
    frames: &[FrameIdx],
    config: &vv_bgremove::Ben3Config,
    hypothesis: Option<u8>,
    hw_decode: &[vv_media::HwDevice],
    shared: &SharedBatch,
    on_progress: Option<&(dyn Fn() + Send + Sync)>,
) {
    let mut pending = Vec::new();
    for &f in frames {
        if vv_bgremove::has_disk_mask(
            config.custom_models_dir.as_deref(),
            source_id,
            f,
            config.variant,
            hypothesis,
        ) {
            shared.processed.fetch_add(1, Ordering::Relaxed);
            shared.skipped_cached.fetch_add(1, Ordering::Relaxed);
        } else {
            pending.push(f);
        }
    }
    notify(on_progress);

    if pending.is_empty() {
        *shared.state.lock().unwrap() = BgBatchState::Completed;
        notify(on_progress);
        return;
    }

    if !vv_bgremove::is_model_installed(config.custom_models_dir.as_deref(), config.variant) {
        *shared.state.lock().unwrap() =
            BgBatchState::Failed("BEN3 model is not downloaded yet".into());
        notify(on_progress);
        return;
    }

    let mut decoder = match if is_image {
        vv_media::Decoder::open_image(media_path)
    } else {
        vv_media::Decoder::open_with(media_path, hw_decode, vv_media::HwPriority::Low)
    } {
        Ok(d) => d,
        Err(e) => {
            *shared.state.lock().unwrap() = BgBatchState::Failed(format!("Decoder open failed: {e}"));
            notify(on_progress);
            return;
        }
    };

    if !is_image && let Some(&first_frame) = pending.first() && first_frame > 0 {
        let secs = first_frame as f64 / decoder.fps().as_f64().max(1e-9);
        let _ = decoder.seek_to_time(secs);
    }

    let mut engine = vv_bgremove::Ben3Engine::new();
    let mut last_decoded: Option<(FrameIdx, Arc<vv_media::FrameYuv420>)> = None;

    for &target_frame in &pending {
        if shared.cancel.load(Ordering::Relaxed) {
            engine.unload();
            *shared.state.lock().unwrap() = BgBatchState::Cancelled;
            notify(on_progress);
            return;
        }

        let frame_yuv = if let Some((idx, ref f)) = last_decoded
            && idx >= target_frame
        {
            Some(Arc::clone(f))
        } else {
            let mut found = None;
            loop {
                match decoder.next_frame() {
                    Ok(Some((idx, f))) if idx >= target_frame => {
                        last_decoded = Some((idx, Arc::clone(&f)));
                        found = Some(f);
                        break;
                    }
                    Ok(Some(_)) => continue,
                    Ok(None) => break,
                    Err(e) => {
                        engine.unload();
                        *shared.state.lock().unwrap() =
                            BgBatchState::Failed(format!("Decode error at frame {target_frame}: {e}"));
                        notify(on_progress);
                        return;
                    }
                }
            }
            found
        };

        if let Some(frame_yuv) = frame_yuv {
            let pixels = frame_yuv_to_source_pixels(&frame_yuv);
            match engine.infer(
                config.custom_models_dir.as_deref(),
                config.variant,
                &pixels,
                hypothesis,
                vv_bgremove::BEN3_INPUT_SIZE,
            ) {
                Ok(mask) => {
                    if let Err(e) = vv_bgremove::save_disk_mask(
                        config.custom_models_dir.as_deref(),
                        source_id,
                        target_frame,
                        config.variant,
                        hypothesis,
                        &mask,
                    ) {
                        engine.unload();
                        *shared.state.lock().unwrap() =
                            BgBatchState::Failed(format!("Failed saving mask cache: {e}"));
                        notify(on_progress);
                        return;
                    }
                }
                Err(e) => {
                    engine.unload();
                    *shared.state.lock().unwrap() = BgBatchState::Failed(e);
                    notify(on_progress);
                    return;
                }
            }
        }

        shared.processed.fetch_add(1, Ordering::Relaxed);
        notify(on_progress);
    }

    // Immediately release ONNX weights and input buffer back to the OS.
    engine.unload();
    *shared.state.lock().unwrap() = BgBatchState::Completed;
    notify(on_progress);
}

#[cfg(test)]
#[path = "tests/bg_batch.rs"]
mod tests;
