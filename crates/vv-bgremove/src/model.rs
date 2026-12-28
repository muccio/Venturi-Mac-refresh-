use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// BEN3 ONNX model spatial input size (1024x1024 RGB).
pub const BEN3_INPUT_SIZE: u32 = 1024;

/// Minimum valid file size (1 MiB) to distinguish real weights from stubs/partials.
const MIN_VALID_MODEL_BYTES: u64 = 1024 * 1024;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Ben3Variant {
    /// Compact FP16 ONNX graph (~217 MB, lowest disk and RAM footprint).
    #[default]
    Fp16,
    /// Official FP32 ONNX graph from PramaLLC/BEN3 (~431 MB, multi-hypothesis).
    Fp32,
}

impl Ben3Variant {
    pub const ALL: [Self; 2] = [Self::Fp16, Self::Fp32];

    pub const fn id(self) -> &'static str {
        match self {
            Self::Fp16 => "fp16",
            Self::Fp32 => "fp32",
        }
    }

    pub const fn filename(self) -> &'static str {
        match self {
            Self::Fp16 => "ben3-fp16.onnx",
            Self::Fp32 => "ben3-fp32.onnx",
        }
    }

    pub const fn download_url(self) -> &'static str {
        match self {
            Self::Fp16 => {
                "https://huggingface.co/geek-at/BEN3-ONNX/resolve/main/onnx/model_fp16.onnx"
            }
            Self::Fp32 => "https://huggingface.co/PramaLLC/BEN3/resolve/main/ben3.onnx",
        }
    }

    pub const fn approx_size_bytes(self) -> u64 {
        match self {
            Self::Fp16 => 216_904_922,
            Self::Fp32 => 431_727_379,
        }
    }

    pub const fn approx_size_mb(self) -> u32 {
        (self.approx_size_bytes() / 1_000_000) as u32
    }

    pub const fn input_name(self) -> &'static str {
        match self {
            Self::Fp16 => "input",
            Self::Fp32 => "images",
        }
    }

    /// The FP16 graph expects ImageNet-normalized input; official FP32 embeds
    /// the mean/std normalization inside the ONNX graph.
    pub const fn needs_imagenet_norm(self) -> bool {
        matches!(self, Self::Fp16)
    }

    pub const fn supports_hypotheses(self) -> bool {
        matches!(self, Self::Fp32)
    }
}

/// Platform default directory where BEN3 weights are stored when no custom
/// directory is configured.
pub fn default_models_dir() -> PathBuf {
    #[cfg(target_os = "macos")]
    {
        if let Some(home) = std::env::var_os("HOME").filter(|h| !h.is_empty()) {
            return PathBuf::from(home)
                .join("Library")
                .join("Application Support")
                .join("Venturi")
                .join("models");
        }
    }
    #[cfg(target_os = "windows")]
    {
        if let Some(dir) = std::env::var_os("LOCALAPPDATA").filter(|d| !d.is_empty()) {
            return PathBuf::from(dir).join("Venturi").join("models");
        }
        if let Some(dir) = std::env::var_os("USERPROFILE").filter(|d| !d.is_empty()) {
            return PathBuf::from(dir).join(".venturi").join("models");
        }
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        if let Some(dir) = std::env::var_os("XDG_DATA_HOME").filter(|d| !d.is_empty()) {
            return PathBuf::from(dir).join("venturi").join("models");
        }
        if let Some(home) = std::env::var_os("HOME").filter(|h| !h.is_empty()) {
            return PathBuf::from(home)
                .join(".local")
                .join("share")
                .join("venturi")
                .join("models");
        }
    }
    std::env::temp_dir().join("venturi-models")
}

/// Effective directory for BEN3 weights.
pub fn effective_models_dir(custom_dir: Option<&Path>) -> PathBuf {
    match custom_dir.filter(|p| !p.as_os_str().is_empty()) {
        Some(dir) => dir.to_path_buf(),
        None => default_models_dir(),
    }
}

/// Resolved path for a specific BEN3 ONNX variant.
pub fn resolve_model_path(custom_dir: Option<&Path>, variant: Ben3Variant) -> PathBuf {
    let dir = effective_models_dir(custom_dir);
    let primary = dir.join(variant.filename());
    if primary.exists() {
        return primary;
    }
    // Also accept manually dropped official filenames in the custom directory.
    let alt = match variant {
        Ben3Variant::Fp16 => dir.join("model_fp16.onnx"),
        Ben3Variant::Fp32 => dir.join("ben3.onnx"),
    };
    if alt.exists() {
        return alt;
    }
    primary
}

/// Whether a usable ONNX file for `variant` is present in the directory.
pub fn is_model_installed(custom_dir: Option<&Path>, variant: Ben3Variant) -> bool {
    let path = resolve_model_path(custom_dir, variant);
    std::fs::metadata(path)
        .map(|m| m.is_file() && m.len() >= MIN_VALID_MODEL_BYTES)
        .unwrap_or(false)
}

/// File size on disk if installed.
pub fn installed_model_size(custom_dir: Option<&Path>, variant: Ben3Variant) -> Option<u64> {
    let path = resolve_model_path(custom_dir, variant);
    let meta = std::fs::metadata(path).ok()?;
    (meta.is_file() && meta.len() >= MIN_VALID_MODEL_BYTES).then_some(meta.len())
}

/// Removes the downloaded weights for `variant` from the directory.
pub fn delete_model(custom_dir: Option<&Path>, variant: Ben3Variant) -> std::io::Result<()> {
    let path = resolve_model_path(custom_dir, variant);
    if path.exists() {
        std::fs::remove_file(&path)?;
    }
    let part = part_path(&path);
    if part.exists() {
        let _ = std::fs::remove_file(part);
    }
    Ok(())
}

pub(crate) fn part_path(dest: &Path) -> PathBuf {
    let mut os = dest.as_os_str().to_os_string();
    os.push(".part");
    PathBuf::from(os)
}
