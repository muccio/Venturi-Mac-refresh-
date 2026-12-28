use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use ort::environment::Environment;
use ort::session::Session;
use ort::session::builder::GraphOptimizationLevel;
use ort::value::TensorRef;

use crate::model::{BEN3_INPUT_SIZE, Ben3Variant, is_model_installed, resolve_model_path};
use crate::preprocess::{AlphaMask, SourcePixels, quantize_alpha_mask, select_hypothesis_index};

/// Default idle duration after which the ONNX session and input buffer are
/// dropped from RAM automatically.
pub const DEFAULT_IDLE_UNLOAD_SECS: u64 = 30;

/// Runtime configuration of the BEN3 engine.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ben3Config {
    pub custom_models_dir: Option<PathBuf>,
    pub variant: Ben3Variant,
    /// Preview mask resolution (512 = 256 KiB/frame, 1024 = 1 MiB/frame).
    pub preview_mask_size: u32,
    pub idle_unload_secs: u64,
}

impl Default for Ben3Config {
    fn default() -> Self {
        Self {
            custom_models_dir: None,
            variant: Ben3Variant::Fp16,
            preview_mask_size: 512,
            idle_unload_secs: DEFAULT_IDLE_UNLOAD_SECS,
        }
    }
}

struct LoadedSession {
    session: Session,
    variant: Ben3Variant,
    model_path: PathBuf,
    /// Single reused `[1, 3, 1024, 1024]` input buffer (12 MiB), freed on unload.
    input_buf: Vec<f32>,
    last_used: Instant,
}

/// Lazy-loaded, low-memory ONNX Runtime engine for BEN3 background removal.
/// Holds 0 bytes of model weights and scratch buffers until the first inference,
/// and drops them completely on `unload()` or idle timeout.
pub struct Ben3Engine {
    loaded: Option<LoadedSession>,
}

impl Default for Ben3Engine {
    fn default() -> Self {
        Self::new()
    }
}

impl Ben3Engine {
    pub fn new() -> Self {
        Self { loaded: None }
    }

    pub fn is_loaded(&self) -> bool {
        self.loaded.is_some()
    }

    pub fn loaded_variant(&self) -> Option<Ben3Variant> {
        self.loaded.as_ref().map(|s| s.variant)
    }

    /// Drops the ONNX session and scratch buffer immediately, freeing RAM.
    pub fn unload(&mut self) {
        self.loaded = None;
    }

    /// Unloads the session if it has not been used for `timeout`.
    pub fn maybe_unload_idle(&mut self, timeout: Duration) -> bool {
        if timeout.is_zero() {
            return false;
        }
        if let Some(ref loaded) = self.loaded
            && loaded.last_used.elapsed() >= timeout
        {
            self.loaded = None;
            return true;
        }
        false
    }

    /// Runs single-frame BEN3 inference and returns a compact 8-bit alpha mask.
    pub fn infer(
        &mut self,
        custom_dir: Option<&Path>,
        variant: Ben3Variant,
        pixels: &SourcePixels,
        hypothesis: Option<u8>,
        target_mask_size: u32,
    ) -> Result<AlphaMask, String> {
        self.ensure_loaded(custom_dir, variant)?;
        let loaded = self.loaded.as_mut().unwrap();
        loaded.last_used = Instant::now();

        pixels.write_ben3_nchw(variant.needs_imagenet_norm(), &mut loaded.input_buf);

        let size = BEN3_INPUT_SIZE as usize;
        let input_tensor = TensorRef::from_array_view((
            [1usize, 3, size, size],
            loaded.input_buf.as_slice(),
        ))
        .map_err(|e| format!("Failed to wrap BEN3 input tensor: {e}"))?;

        let input_name = loaded
            .session
            .inputs()
            .first()
            .map(|i| i.name().to_string())
            .unwrap_or_else(|| variant.input_name().to_string());

        let outputs = loaded
            .session
            .run(ort::inputs![input_name.as_str() => input_tensor])
            .map_err(|e| format!("BEN3 ONNX inference failed: {e}"))?;

        match variant {
            Ben3Variant::Fp16 => {
                let (_shape, mask_data) = outputs[0]
                    .try_extract_tensor::<f32>()
                    .map_err(|e| format!("Failed to read BEN3 FP16 alpha output: {e}"))?;
                let plane_len = size * size;
                if mask_data.len() < plane_len {
                    return Err(format!(
                        "Unexpected BEN3 alpha output length: {} < {}",
                        mask_data.len(),
                        plane_len
                    ));
                }
                Ok(quantize_alpha_mask(
                    &mask_data[..plane_len],
                    BEN3_INPUT_SIZE,
                    target_mask_size,
                ))
            }
            Ben3Variant::Fp32 => {
                let (mask_shape, masks_data) = outputs[0]
                    .try_extract_tensor::<f32>()
                    .map_err(|e| format!("Failed to read BEN3 FP32 masks output: {e}"))?;
                let plane_len = size * size;
                let num_masks = if mask_shape.len() >= 2 {
                    mask_shape[1].max(1) as usize
                } else {
                    1
                };
                let scores_slice = outputs
                    .get("scores")
                    .or_else(|| (outputs.len() > 1).then(|| &outputs[1]))
                    .and_then(|v| v.try_extract_tensor::<f32>().ok())
                    .map(|(_, data)| data.to_vec())
                    .unwrap_or_default();

                let chosen = select_hypothesis_index(&scores_slice, hypothesis, num_masks);
                let start = chosen * plane_len;
                let end = start + plane_len;
                if end > masks_data.len() {
                    return Err(format!(
                        "Unexpected BEN3 masks output length: {} < {}",
                        masks_data.len(),
                        end
                    ));
                }
                Ok(quantize_alpha_mask(
                    &masks_data[start..end],
                    BEN3_INPUT_SIZE,
                    target_mask_size,
                ))
            }
        }
    }

    fn ensure_loaded(&mut self, custom_dir: Option<&Path>, variant: Ben3Variant) -> Result<(), String> {
        let model_path = resolve_model_path(custom_dir, variant);
        if let Some(ref loaded) = self.loaded
            && loaded.variant == variant
            && loaded.model_path == model_path
        {
            return Ok(());
        }
        // Drop any previous session before allocating the new one to avoid
        // holding two graphs in RAM simultaneously.
        self.loaded = None;

        if !is_model_installed(custom_dir, variant) {
            return Err(format!(
                "BEN3 model ({}) is not downloaded in {}",
                variant.filename(),
                model_path.display()
            ));
        }

        let session = build_low_memory_session(&model_path)?;
        let size = BEN3_INPUT_SIZE as usize;
        let input_buf = vec![0.0f32; 3 * size * size];
        self.loaded = Some(LoadedSession {
            session,
            variant,
            model_path,
            input_buf,
            last_used: Instant::now(),
        });
        Ok(())
    }
}

/// ONNX Runtime permits at most one `OrtEnv` per process; initialize it lazily
/// once and reuse the lightweight handle across preview, batch, and export
/// sessions while still dropping heavy `Session` graphs on unload.
pub(crate) fn shared_ort_env() -> Result<&'static Environment, String> {
    static ORT_ENV: OnceLock<Result<Environment, String>> = OnceLock::new();
    ORT_ENV
        .get_or_init(|| {
            ort::init()
                .with_name("venturi-ben3")
                .with_telemetry(false)
                .build()
                .map_err(|e| format!("Failed to initialize ONNX Runtime environment: {e}"))
        })
        .as_ref()
        .map_err(Clone::clone)
}

fn build_low_memory_session(model_path: &Path) -> Result<Session, String> {
    let threads = std::thread::available_parallelism()
        .map(|n| n.get().clamp(2, 4))
        .unwrap_or(2);

    let env = shared_ort_env()?;

    let mut builder = Session::builder(env)
        .map_err(|e| format!("Failed to create ONNX session builder: {e}"))?
        .with_optimization_level(GraphOptimizationLevel::Level3)
        .map_err(|e| format!("Failed to set optimization level: {e}"))?
        .with_intra_threads(threads)
        .map_err(|e| format!("Failed to set intra threads: {e}"))?
        .with_inter_threads(1)
        .map_err(|e| format!("Failed to set inter threads: {e}"))?
        .with_parallel_execution(false)
        .map_err(|e| format!("Failed to enable sequential execution: {e}"))?
        .with_memory_pattern(false)
        .map_err(|e| format!("Failed to disable memory pattern: {e}"))?;

    // Ask ORT to return CPU arena memory between frames when possible.
    if let Ok(b) = builder
        .clone()
        .with_config_entry("session.enable_cpu_mem_arena", "0")
    {
        builder = b;
    }

    #[cfg(target_os = "macos")]
    {
        let coreml = ort::ep::CoreML::default().build();
        let cpu = ort::ep::CPU::default().build();
        if let Ok(b) = builder.clone().with_execution_providers([coreml, cpu]) {
            builder = b;
        }
    }

    #[cfg(target_os = "windows")]
    {
        let dml = ort::ep::DirectML::default().build();
        let cpu = ort::ep::CPU::default().build();
        if let Ok(b) = builder.clone().with_execution_providers([dml, cpu]) {
            builder = b;
        }
    }

    builder
        .commit_from_file(model_path)
        .map_err(|e| format!("Failed to load BEN3 ONNX model {}: {e}", model_path.display()))
}
