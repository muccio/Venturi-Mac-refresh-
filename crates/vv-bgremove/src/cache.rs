use std::collections::{HashMap, VecDeque};
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use flate2::Compression;
use flate2::read::DeflateDecoder;
use flate2::write::DeflateEncoder;

use crate::model::{Ben3Variant, effective_models_dir};
use crate::preprocess::{AlphaMask, resize_u8_mask};

/// Default maximum memory held by the 8-bit alpha mask LRU cache (32 MiB).
pub const DEFAULT_MASK_CACHE_BYTES: usize = 32 * 1024 * 1024;

const DISK_MAGIC: [u8; 4] = *b"VBM1";

/// Directory storing compact deflate-compressed 8-bit alpha masks on disk,
/// colocated inside the user's configured models directory.
pub fn disk_cache_dir(custom_models_dir: Option<&Path>) -> PathBuf {
    effective_models_dir(custom_models_dir).join("mask-cache")
}

/// Disk path for a baked 8-bit alpha mask (independent of preview downsample).
pub fn disk_mask_path(
    custom_models_dir: Option<&Path>,
    source_id: u64,
    source_frame: i64,
    variant: Ben3Variant,
    hypothesis: Option<u8>,
) -> PathBuf {
    let hyp_tag = match hypothesis {
        Some(h) if variant.supports_hypotheses() => format!("h{h}"),
        _ => "auto".to_string(),
    };
    disk_cache_dir(custom_models_dir)
        .join(format!("{source_id:016x}_{}_{hyp_tag}", variant.id()))
        .join(format!("{source_frame}.vbm"))
}

pub fn has_disk_mask(
    custom_models_dir: Option<&Path>,
    source_id: u64,
    source_frame: i64,
    variant: Ben3Variant,
    hypothesis: Option<u8>,
) -> bool {
    disk_mask_path(custom_models_dir, source_id, source_frame, variant, hypothesis).is_file()
}

/// Saves an 8-bit alpha mask compressed with fast deflate (~20-50 KiB for 1024x1024).
pub fn save_disk_mask(
    custom_models_dir: Option<&Path>,
    source_id: u64,
    source_frame: i64,
    variant: Ben3Variant,
    hypothesis: Option<u8>,
    mask: &AlphaMask,
) -> std::io::Result<()> {
    let path = disk_mask_path(custom_models_dir, source_id, source_frame, variant, hypothesis);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let tmp = path.with_extension("vbm.tmp");
    {
        let mut file = File::create(&tmp)?;
        file.write_all(&DISK_MAGIC)?;
        file.write_all(&mask.width.to_le_bytes())?;
        file.write_all(&mask.height.to_le_bytes())?;
        let mut enc = DeflateEncoder::new(file, Compression::fast());
        enc.write_all(&mask.data)?;
        let mut file = enc.finish()?;
        file.flush()?;
    }
    fs::rename(&tmp, &path)?;
    Ok(())
}

/// Loads a compressed alpha mask from disk, optionally downsampling to
/// `target_dim` so preview RAM stays tiny while export keeps full 1024px.
pub fn load_disk_mask(
    custom_models_dir: Option<&Path>,
    source_id: u64,
    source_frame: i64,
    variant: Ben3Variant,
    hypothesis: Option<u8>,
    target_dim: u32,
) -> Option<AlphaMask> {
    let path = disk_mask_path(custom_models_dir, source_id, source_frame, variant, hypothesis);
    let mut file = File::open(path).ok()?;
    let mut header = [0u8; 12];
    file.read_exact(&mut header).ok()?;
    if header[..4] != DISK_MAGIC {
        return None;
    }
    let width = u32::from_le_bytes(header[4..8].try_into().ok()?);
    let height = u32::from_le_bytes(header[8..12].try_into().ok()?);
    let expected = (width as usize).checked_mul(height as usize)?;
    if expected == 0 || expected > 4096 * 4096 {
        return None;
    }
    let mut data = Vec::with_capacity(expected);
    DeflateDecoder::new(file).read_to_end(&mut data).ok()?;
    if data.len() != expected {
        return None;
    }
    let mask = AlphaMask {
        width,
        height,
        data,
    };
    if target_dim < width {
        Some(resize_u8_mask(&mask, target_dim))
    } else {
        Some(mask)
    }
}

/// Removes all compressed masks from the disk cache directory.
pub fn clear_disk_cache(custom_models_dir: Option<&Path>) -> std::io::Result<()> {
    let dir = disk_cache_dir(custom_models_dir);
    if dir.exists() {
        fs::remove_dir_all(dir)?;
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct MaskCacheKey {
    pub source_id: u64,
    pub source_frame: i64,
    pub variant: Ben3Variant,
    pub hypothesis: Option<u8>,
    pub mask_dim: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MaskCacheStats {
    pub entries: usize,
    pub bytes: usize,
    pub budget_bytes: usize,
}

/// Strictly bounded LRU cache of compact 8-bit `AlphaMask`s.
pub struct LruMaskCache {
    map: HashMap<MaskCacheKey, Arc<AlphaMask>>,
    order: VecDeque<MaskCacheKey>,
    bytes: usize,
    budget_bytes: usize,
}

impl LruMaskCache {
    pub fn new(budget_bytes: usize) -> Self {
        Self {
            map: HashMap::new(),
            order: VecDeque::new(),
            bytes: 0,
            budget_bytes: budget_bytes.max(1024 * 1024),
        }
    }

    pub fn set_budget(&mut self, budget_bytes: usize) {
        self.budget_bytes = budget_bytes.max(1024 * 1024);
        self.evict_to_budget();
    }

    pub fn get(&mut self, key: &MaskCacheKey) -> Option<Arc<AlphaMask>> {
        let mask = self.map.get(key).cloned()?;
        if let Some(pos) = self.order.iter().position(|k| k == key) {
            self.order.remove(pos);
        }
        self.order.push_back(*key);
        Some(mask)
    }

    pub fn insert(&mut self, key: MaskCacheKey, mask: Arc<AlphaMask>) {
        if let Some(old) = self.map.insert(key, Arc::clone(&mask)) {
            self.bytes = self.bytes.saturating_sub(old.byte_len());
            if let Some(pos) = self.order.iter().position(|k| k == &key) {
                self.order.remove(pos);
            }
        }
        self.bytes += mask.byte_len();
        self.order.push_back(key);
        self.evict_to_budget();
    }

    pub fn clear(&mut self) {
        self.map.clear();
        self.order.clear();
        self.bytes = 0;
    }

    pub fn stats(&self) -> MaskCacheStats {
        MaskCacheStats {
            entries: self.map.len(),
            bytes: self.bytes,
            budget_bytes: self.budget_bytes,
        }
    }

    fn evict_to_budget(&mut self) {
        while self.bytes > self.budget_bytes && self.map.len() > 1 {
            let Some(oldest) = self.order.pop_front() else {
                break;
            };
            if let Some(removed) = self.map.remove(&oldest) {
                self.bytes = self.bytes.saturating_sub(removed.byte_len());
            }
        }
    }
}
