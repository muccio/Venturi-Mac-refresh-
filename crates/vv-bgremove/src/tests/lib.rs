use std::sync::Arc;
use std::time::Duration;

use crate::cache::{LruMaskCache, MaskCacheKey};
use crate::engine::{Ben3Config, Ben3Engine};
use crate::model::{
    BEN3_INPUT_SIZE, Ben3Variant, effective_models_dir, is_model_installed, resolve_model_path,
};
use crate::preprocess::{
    AlphaMask, SourcePixels, quantize_alpha_mask, rgba_to_ben3_nchw, select_hypothesis_index,
    yuv420_to_ben3_nchw,
};
use crate::worker::Ben3Service;

#[test]
fn variants_have_distinct_filenames_and_valid_urls() {
    assert_ne!(Ben3Variant::Fp16.filename(), Ben3Variant::Fp32.filename());
    assert!(Ben3Variant::Fp16.download_url().starts_with("https://huggingface.co/"));
    assert!(Ben3Variant::Fp32.download_url().starts_with("https://huggingface.co/"));
    assert!(Ben3Variant::Fp16.approx_size_bytes() < Ben3Variant::Fp32.approx_size_bytes());
    assert!(Ben3Variant::Fp16.needs_imagenet_norm());
    assert!(!Ben3Variant::Fp32.needs_imagenet_norm());
    assert!(!Ben3Variant::Fp16.supports_hypotheses());
    assert!(Ben3Variant::Fp32.supports_hypotheses());
}

#[test]
fn custom_models_dir_resolves_and_detects_alternate_official_names() {
    let dir = std::env::temp_dir().join(format!("vv-bgremove-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();

    assert_eq!(effective_models_dir(Some(&dir)), dir);
    assert!(!is_model_installed(Some(&dir), Ben3Variant::Fp16));

    // Tiny stub file must not be treated as valid weights.
    let fp16_alt = dir.join("model_fp16.onnx");
    std::fs::write(&fp16_alt, vec![0u8; 64]).unwrap();
    assert_eq!(resolve_model_path(Some(&dir), Ben3Variant::Fp16), fp16_alt);
    assert!(!is_model_installed(Some(&dir), Ben3Variant::Fp16));

    // >= 1 MiB file counts as installed.
    std::fs::write(&fp16_alt, vec![1u8; 1024 * 1024 + 16]).unwrap();
    assert!(is_model_installed(Some(&dir), Ben3Variant::Fp16));

    crate::model::delete_model(Some(&dir), Ben3Variant::Fp16).unwrap();
    assert!(!is_model_installed(Some(&dir), Ben3Variant::Fp16));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn rgba_and_yuv420_preprocess_write_expected_ranges() {
    let size = BEN3_INPUT_SIZE as usize;
    let mut dst = vec![0.0f32; 3 * size * size];

    // Pure white RGBA -> ~1.0 without ImageNet norm.
    let white_rgba = vec![255u8; 4 * 4 * 4];
    rgba_to_ben3_nchw(&white_rgba, 4, 4, false, &mut dst);
    let plane = size * size;
    assert!((dst[0] - 1.0).abs() < 1e-4);
    assert!((dst[plane] - 1.0).abs() < 1e-4);
    assert!((dst[2 * plane] - 1.0).abs() < 1e-4);

    // Pure white RGBA with ImageNet norm -> (1 - mean) / std.
    rgba_to_ben3_nchw(&white_rgba, 4, 4, true, &mut dst);
    assert!((dst[0] - (1.0 - 0.485) / 0.229).abs() < 1e-3);

    // BT.709 limited-range white (Y=235, U=128, V=128) -> ~1.0.
    let y = vec![235u8; 4 * 4];
    let u = vec![128u8; 2 * 2];
    let v = vec![128u8; 2 * 2];
    yuv420_to_ben3_nchw(&y, 4, &u, 2, &v, 2, 4, 4, false, &mut dst);
    assert!((dst[0] - 1.0).abs() < 1e-2);
    assert!((dst[plane] - 1.0).abs() < 1e-2);
    assert!((dst[2 * plane] - 1.0).abs() < 1e-2);
}

#[test]
fn hypothesis_selection_picks_highest_score_or_explicit_override() {
    let scores = [0.2, 0.9, 0.4];
    assert_eq!(select_hypothesis_index(&scores, None, 3), 1);
    assert_eq!(select_hypothesis_index(&scores, Some(2), 3), 2);
    assert_eq!(select_hypothesis_index(&scores, Some(9), 3), 1);
}

#[test]
fn quantize_alpha_mask_downsamples_and_clamps() {
    let src_size = 128u32;
    let mut mask = vec![0.0f32; (src_size * src_size) as usize];
    for v in mask.iter_mut().take((src_size * src_size / 2) as usize) {
        *v = 1.25;
    }
    let out = quantize_alpha_mask(&mask, src_size, 64);
    assert_eq!(out.width, 64);
    assert_eq!(out.height, 64);
    assert_eq!(out.data.len(), 64 * 64);
    assert_eq!(out.data[0], 255);
    assert_eq!(*out.data.last().unwrap(), 0);
}

#[test]
fn lru_cache_evicts_oldest_entries_within_budget() {
    // Budget clamped to minimum 1 MiB.
    let mut cache = LruMaskCache::new(1024 * 1024);
    let make_mask = |v: u8| {
        Arc::new(AlphaMask {
            width: 1024,
            height: 512,
            data: vec![v; 512 * 1024], // 512 KiB each
        })
    };
    let k = |f: i64| MaskCacheKey {
        source_id: 1,
        source_frame: f,
        variant: Ben3Variant::Fp16,
        hypothesis: None,
        mask_dim: 512,
    };

    cache.insert(k(0), make_mask(10));
    cache.insert(k(1), make_mask(20));
    assert_eq!(cache.stats().entries, 2);
    assert_eq!(cache.stats().bytes, 1024 * 1024);

    // Touch k(0) so k(1) becomes LRU, then insert k(2).
    assert!(cache.get(&k(0)).is_some());
    cache.insert(k(2), make_mask(30));

    assert_eq!(cache.stats().entries, 2);
    assert!(cache.get(&k(0)).is_some());
    assert!(cache.get(&k(2)).is_some());
    assert!(cache.get(&k(1)).is_none());
}

#[test]
fn engine_starts_unloaded_and_reports_missing_weights_cleanly() {
    let mut engine = Ben3Engine::new();
    assert!(!engine.is_loaded());
    assert!(!engine.maybe_unload_idle(Duration::from_secs(1)));

    let empty_dir = std::env::temp_dir().join(format!("vv-bgremove-empty-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&empty_dir);
    let pixels = SourcePixels::Rgba {
        width: 4,
        height: 4,
        data: vec![0; 64],
    };
    let err = engine
        .infer(Some(&empty_dir), Ben3Variant::Fp16, &pixels, None, 512)
        .unwrap_err();
    assert!(err.contains("not downloaded"));
    assert!(!engine.is_loaded());
}

#[test]
fn service_starts_with_zero_loaded_memory_and_shuts_down_cleanly() {
    let empty_dir = std::env::temp_dir().join(format!("vv-bgremove-svc-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&empty_dir);
    let service = Ben3Service::new(
        Ben3Config {
            custom_models_dir: Some(empty_dir),
            ..Ben3Config::default()
        },
        4 * 1024 * 1024,
    );
    let st = service.status();
    assert!(!st.model_loaded);
    assert!(!st.busy);
    assert_eq!(st.cache.entries, 0);
    assert!(!service.is_model_installed());
}

#[test]
fn http_agent_has_working_tls_provider_for_https() {
    let agent = crate::download::build_http_agent();
    // Verify the configured TLS provider initializes without the
    // "provider Rustls requires feature: rustls" misconfiguration.
    let res = agent.head(Ben3Variant::Fp16.download_url()).call();
    if let Err(err) = res {
        let msg = err.to_string();
        assert!(
            !msg.contains("requires feature"),
            "TLS provider misconfigured: {msg}"
        );
    }
}

#[test]
fn disk_mask_cache_roundtrips_and_downsamples_compactly() {
    let dir = std::env::temp_dir().join(format!("vv-bgremove-disk-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);

    let mut data = vec![0u8; 128 * 128];
    for y in 0..128 {
        for x in 0..64 {
            data[y * 128 + x] = 255;
        }
    }
    let mask = AlphaMask {
        width: 128,
        height: 128,
        data,
    };

    assert!(!crate::has_disk_mask(
        Some(&dir),
        42,
        7,
        Ben3Variant::Fp16,
        None
    ));
    crate::save_disk_mask(Some(&dir), 42, 7, Ben3Variant::Fp16, None, &mask).unwrap();
    assert!(crate::has_disk_mask(
        Some(&dir),
        42,
        7,
        Ben3Variant::Fp16,
        None
    ));

    // Full resolution load matches byte-for-byte.
    let full = crate::load_disk_mask(Some(&dir), 42, 7, Ben3Variant::Fp16, None, 128).unwrap();
    assert_eq!(full, mask);

    // Preview downsample load returns 64x64 with foreground left / background right.
    let half = crate::load_disk_mask(Some(&dir), 42, 7, Ben3Variant::Fp16, None, 64).unwrap();
    assert_eq!((half.width, half.height), (64, 64));
    assert_eq!(half.data[0], 255);
    assert_eq!(half.data[63], 0);

    crate::clear_disk_cache(Some(&dir)).unwrap();
    assert!(!crate::has_disk_mask(
        Some(&dir),
        42,
        7,
        Ben3Variant::Fp16,
        None
    ));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn shared_ort_env_can_be_reused_across_multiple_calls_and_threads() {
    let e1 = crate::engine::shared_ort_env().expect("first init");
    let e2 = crate::engine::shared_ort_env().expect("second reuse");
    assert!(std::ptr::eq(e1, e2));

    let t = std::thread::spawn(|| {
        crate::engine::shared_ort_env().expect("cross-thread reuse");
    });
    t.join().unwrap();
}
