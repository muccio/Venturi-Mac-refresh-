use std::collections::{HashMap, VecDeque};
use std::sync::Arc;

use crate::model::Ben3Variant;
use crate::preprocess::AlphaMask;

/// Default maximum memory held by the 8-bit alpha mask LRU cache (32 MiB).
pub const DEFAULT_MASK_CACHE_BYTES: usize = 32 * 1024 * 1024;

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
