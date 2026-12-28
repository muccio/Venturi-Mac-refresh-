use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

use crate::cache::{
    DEFAULT_MASK_CACHE_BYTES, LruMaskCache, MaskCacheKey, MaskCacheStats, clear_disk_cache,
    load_disk_mask, save_disk_mask,
};
use crate::engine::{Ben3Config, Ben3Engine};
use crate::model::{BEN3_INPUT_SIZE, Ben3Variant, is_model_installed};
use crate::preprocess::{AlphaMask, SourcePixels};

type SyncReply = Arc<(Mutex<Option<Result<Arc<AlphaMask>, String>>>, Condvar)>;
type ReadyCallback = Arc<Mutex<Option<Arc<dyn Fn() + Send + Sync>>>>;

#[derive(Debug, Clone)]
pub struct RuntimeStatus {
    pub model_loaded: bool,
    pub busy: bool,
    pub last_error: Option<String>,
    pub cache: MaskCacheStats,
}

struct PendingJob {
    key: MaskCacheKey,
    pixels: SourcePixels,
    reply: Option<SyncReply>,
}

struct WorkerState {
    config: Ben3Config,
    /// Latest preview job (coalesced so fast scrubbing skips obsolete frames).
    pending_preview: Option<PendingJob>,
    /// Priority synchronous job used by video export.
    pending_sync: Option<PendingJob>,
    unload_requested: bool,
    shutdown: bool,
    busy: bool,
    model_loaded: bool,
    last_error: Option<String>,
}

/// Thread-safe background removal service shared by interactive preview and
/// synchronous video export.
///
/// - Preview calls `get_or_request()` which hits the 8-bit LRU cache with zero
///   blocking, or queues a single coalesced background job and invokes
///   `on_mask_ready` upon completion.
/// - Export calls `compute_sync()` to obtain the exact frame's alpha matte.
/// - Idle eviction automatically unloads the ONNX session from RAM after
///   `idle_unload_secs`.
pub struct Ben3Service {
    cache: Arc<Mutex<LruMaskCache>>,
    state: Arc<(Mutex<WorkerState>, Condvar)>,
    on_mask_ready: ReadyCallback,
    alive: Arc<AtomicBool>,
    handle: Option<JoinHandle<()>>,
}

impl Ben3Service {
    pub fn new(config: Ben3Config, cache_budget_bytes: usize) -> Self {
        let cache = Arc::new(Mutex::new(LruMaskCache::new(cache_budget_bytes)));
        let state = Arc::new((
            Mutex::new(WorkerState {
                config,
                pending_preview: None,
                pending_sync: None,
                unload_requested: false,
                shutdown: false,
                busy: false,
                model_loaded: false,
                last_error: None,
            }),
            Condvar::new(),
        ));
        let on_mask_ready: ReadyCallback = Arc::new(Mutex::new(None));
        let alive = Arc::new(AtomicBool::new(true));

        let w_cache = Arc::clone(&cache);
        let w_state = Arc::clone(&state);
        let w_cb = Arc::clone(&on_mask_ready);
        let handle = std::thread::Builder::new()
            .name("ben3-worker".into())
            .spawn(move || worker_loop(w_cache, w_state, w_cb))
            .ok();

        Self {
            cache,
            state,
            on_mask_ready,
            alive,
            handle,
        }
    }

    pub fn with_defaults() -> Self {
        Self::new(Ben3Config::default(), DEFAULT_MASK_CACHE_BYTES)
    }

    pub fn set_on_mask_ready(&self, cb: Arc<dyn Fn() + Send + Sync>) {
        *self.on_mask_ready.lock().unwrap() = Some(cb);
    }

    pub fn update_config(&self, config: Ben3Config, cache_budget_bytes: usize) {
        self.cache.lock().unwrap().set_budget(cache_budget_bytes);
        let (lock, cv) = &*self.state;
        let mut st = lock.lock().unwrap();
        let variant_or_dir_changed = st.config.variant != config.variant
            || st.config.custom_models_dir != config.custom_models_dir;
        st.config = config;
        if variant_or_dir_changed {
            st.last_error = None;
            st.unload_requested = true;
            cv.notify_one();
        }
    }

    pub fn config(&self) -> Ben3Config {
        self.state.0.lock().unwrap().config.clone()
    }

    pub fn is_model_installed(&self) -> bool {
        let cfg = self.config();
        is_model_installed(cfg.custom_models_dir.as_deref(), cfg.variant)
    }

    pub fn request_unload(&self) {
        let (lock, cv) = &*self.state;
        let mut st = lock.lock().unwrap();
        st.unload_requested = true;
        cv.notify_one();
    }

    pub fn clear_cache(&self) {
        self.cache.lock().unwrap().clear();
        let cfg = self.config();
        let _ = clear_disk_cache(cfg.custom_models_dir.as_deref());
    }

    pub fn status(&self) -> RuntimeStatus {
        let cache = self.cache.lock().unwrap().stats();
        let st = self.state.0.lock().unwrap();
        RuntimeStatus {
            model_loaded: st.model_loaded,
            busy: st.busy,
            last_error: st.last_error.clone(),
            cache,
        }
    }

    /// Non-blocking lookup for interactive preview. Returns the cached alpha
    /// mask immediately if present; otherwise schedules background inference
    /// (coalescing to the latest frame) and returns `None`.
    pub fn get_or_request(
        &self,
        source_id: u64,
        source_frame: i64,
        hypothesis: Option<u8>,
        make_pixels: impl FnOnce() -> Option<SourcePixels>,
    ) -> Option<Arc<AlphaMask>> {
        let cfg = self.config();
        let effective_hyp = cfg.variant.supports_hypotheses().then_some(hypothesis).flatten();
        let key = MaskCacheKey {
            source_id,
            source_frame,
            variant: cfg.variant,
            hypothesis: effective_hyp,
            mask_dim: cfg.preview_mask_size.clamp(64, BEN3_INPUT_SIZE),
        };
        if let Some(hit) = self.cache.lock().unwrap().get(&key) {
            return Some(hit);
        }
        // Check compact compressed disk cache (baked frames): zero ONNX RAM needed!
        if let Some(disk_mask) = load_disk_mask(
            cfg.custom_models_dir.as_deref(),
            source_id,
            source_frame,
            cfg.variant,
            effective_hyp,
            key.mask_dim,
        ) {
            let arc = Arc::new(disk_mask);
            self.cache.lock().unwrap().insert(key, Arc::clone(&arc));
            return Some(arc);
        }
        if !is_model_installed(cfg.custom_models_dir.as_deref(), cfg.variant) {
            return None;
        }
        let pixels = make_pixels()?;
        let (lock, cv) = &*self.state;
        let mut st = lock.lock().unwrap();
        st.pending_preview = Some(PendingJob {
            key,
            pixels,
            reply: None,
        });
        cv.notify_one();
        None
    }

    /// Synchronous frame-accurate mask computation for video export.
    /// Uses full 1024x1024 resolution by default.
    pub fn compute_sync(
        &self,
        source_id: u64,
        source_frame: i64,
        hypothesis: Option<u8>,
        pixels: SourcePixels,
    ) -> Result<Arc<AlphaMask>, String> {
        let cfg = self.config();
        let effective_hyp = cfg.variant.supports_hypotheses().then_some(hypothesis).flatten();
        let key = MaskCacheKey {
            source_id,
            source_frame,
            variant: cfg.variant,
            hypothesis: effective_hyp,
            mask_dim: BEN3_INPUT_SIZE,
        };
        if let Some(hit) = self.cache.lock().unwrap().get(&key) {
            return Ok(hit);
        }
        if !self.alive.load(Ordering::Relaxed) {
            return Err("BEN3 worker is shut down".into());
        }
        let reply = Arc::new((Mutex::new(None), Condvar::new()));
        {
            let (lock, cv) = &*self.state;
            let mut st = lock.lock().unwrap();
            st.pending_sync = Some(PendingJob {
                key,
                pixels,
                reply: Some(Arc::clone(&reply)),
            });
            cv.notify_one();
        }
        let (rlock, rcv) = &*reply;
        let mut guard = rlock.lock().unwrap();
        while guard.is_none() {
            guard = rcv.wait(guard).unwrap();
        }
        guard.take().unwrap()
    }
}

impl Drop for Ben3Service {
    fn drop(&mut self) {
        self.alive.store(false, Ordering::Relaxed);
        {
            let (lock, cv) = &*self.state;
            let mut st = lock.lock().unwrap();
            st.shutdown = true;
            st.pending_preview = None;
            st.pending_sync = None;
            cv.notify_one();
        }
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

fn worker_loop(
    cache: Arc<Mutex<LruMaskCache>>,
    state: Arc<(Mutex<WorkerState>, Condvar)>,
    on_mask_ready: ReadyCallback,
) {
    let mut engine = Ben3Engine::new();
    let (lock, cv) = &*state;

    loop {
        let (job, custom_dir, idle_timeout) = {
            let mut st = lock.lock().unwrap();
            loop {
                if st.shutdown {
                    engine.unload();
                    return;
                }
                if st.unload_requested {
                    st.unload_requested = false;
                    engine.unload();
                    st.model_loaded = false;
                }
                if let Some(sync_job) = st.pending_sync.take() {
                    st.busy = true;
                    break (
                        Some(sync_job),
                        st.config.custom_models_dir.clone(),
                        Duration::from_secs(st.config.idle_unload_secs),
                    );
                }
                if let Some(preview_job) = st.pending_preview.take() {
                    st.busy = true;
                    break (
                        Some(preview_job),
                        st.config.custom_models_dir.clone(),
                        Duration::from_secs(st.config.idle_unload_secs),
                    );
                }
                let timeout = Duration::from_secs(2);
                let (guard, wait_res) = cv.wait_timeout(st, timeout).unwrap();
                st = guard;
                if wait_res.timed_out() {
                    let idle = Duration::from_secs(st.config.idle_unload_secs);
                    if engine.maybe_unload_idle(idle) {
                        st.model_loaded = false;
                    }
                }
            }
        };

        let Some(job) = job else {
            continue;
        };

        let result = run_job(&mut engine, &cache, custom_dir, &job);
        let notify_ui = job.reply.is_none() && result.is_ok();

        {
            let mut st = lock.lock().unwrap();
            st.busy = false;
            st.model_loaded = engine.is_loaded();
            match &result {
                Ok(_) => st.last_error = None,
                Err(e) => st.last_error = Some(e.clone()),
            }
            if idle_timeout.is_zero() {
                engine.unload();
                st.model_loaded = false;
            }
        }

        if let Some(reply) = job.reply {
            let (rlock, rcv) = &*reply;
            *rlock.lock().unwrap() = Some(result);
            rcv.notify_one();
        } else if notify_ui
            && let Some(cb) = on_mask_ready.lock().unwrap().as_ref().cloned()
        {
            cb();
        }
    }
}

fn run_job(
    engine: &mut Ben3Engine,
    cache: &Arc<Mutex<LruMaskCache>>,
    custom_dir: Option<PathBuf>,
    job: &PendingJob,
) -> Result<Arc<AlphaMask>, String> {
    if let Some(hit) = cache.lock().unwrap().get(&job.key) {
        return Ok(hit);
    }
    let mask = engine.infer(
        custom_dir.as_deref(),
        job.key.variant,
        &job.pixels,
        job.key.hypothesis,
        job.key.mask_dim,
    )?;
    let _ = save_disk_mask(
        custom_dir.as_deref(),
        job.key.source_id,
        job.key.source_frame,
        job.key.variant,
        job.key.hypothesis,
        &mask,
    );
    let arc = Arc::new(mask);
    cache.lock().unwrap().insert(job.key, Arc::clone(&arc));
    Ok(arc)
}

/// Convenience helper for standalone synchronous export without a long-lived service.
pub fn run_export_inference(
    engine: &mut Ben3Engine,
    custom_dir: Option<&std::path::Path>,
    variant: Ben3Variant,
    pixels: &SourcePixels,
    hypothesis: Option<u8>,
) -> Result<AlphaMask, String> {
    engine.infer(custom_dir, variant, pixels, hypothesis, BEN3_INPUT_SIZE)
}
