//! Local, low-memory BEN3 (Background Erase Network 3) video background removal
//! powered by ONNX Runtime.

pub mod cache;
pub mod download;
pub mod engine;
pub mod model;
pub mod preprocess;
pub mod worker;

pub use cache::{
    DEFAULT_MASK_CACHE_BYTES, LruMaskCache, MaskCacheKey, MaskCacheStats, clear_disk_cache,
    disk_cache_dir, has_disk_mask, load_disk_mask, save_disk_mask,
};
pub use download::{DownloadStatus, ModelDownloader};
pub use engine::{Ben3Config, Ben3Engine, DEFAULT_IDLE_UNLOAD_SECS};
pub use model::{
    BEN3_INPUT_SIZE, Ben3Variant, default_models_dir, delete_model, effective_models_dir,
    installed_model_size, is_model_installed, resolve_model_path,
};
pub use preprocess::{
    AlphaMask, SourcePixels, quantize_alpha_mask, resize_u8_mask, select_hypothesis_index,
};
pub use worker::{Ben3Service, RuntimeStatus};

#[cfg(test)]
#[path = "tests/lib.rs"]
mod tests;
