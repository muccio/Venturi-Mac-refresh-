use std::path::PathBuf;

use vv_core::{Clip, ClipId, ClipSource, Project, Rational};

use crate::bg_batch::{BgBatchJob, BgBatchState, clip_cached_mask_count, clip_unique_picture_frames};
use crate::frame_provider::bg_remove_source_id;

#[test]
fn unique_picture_frames_deduplicates_slowed_clips() {
    let clip = Clip::new(
        ClipId(1),
        ClipSource::SolidColor,
        0,
        0,
        10,
        Rational::one(),
        Rational::new(1, 2),
    );
    let frames = clip_unique_picture_frames(&clip);
    assert_eq!(frames.len(), 5);
    assert_eq!(frames, vec![0, 1, 2, 3, 4]);
}

#[test]
fn batch_completes_immediately_when_all_frames_already_cached_on_disk() {
    let dir = std::env::temp_dir().join(format!("vv-session-bgbatch-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);

    let cfg = vv_bgremove::Ben3Config {
        custom_models_dir: Some(dir.clone()),
        ..Default::default()
    };
    let mask = vv_bgremove::AlphaMask {
        width: 8,
        height: 8,
        data: vec![255; 64],
    };
    for f in 0..3 {
        vv_bgremove::save_disk_mask(Some(&dir), 99, f, cfg.variant, None, &mask).unwrap();
    }

    let job = BgBatchJob::start_raw(
        ClipId(1),
        99,
        PathBuf::from("/nonexistent.mp4"),
        false,
        vec![0, 1, 2],
        cfg,
        None,
        Vec::new(),
        None,
    );
    let start = std::time::Instant::now();
    while job.progress().is_running() && start.elapsed().as_secs() < 5 {
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    let p = job.progress();
    assert_eq!(p.state, BgBatchState::Completed);
    assert_eq!(p.processed, 3);
    assert_eq!(p.skipped_cached, 3);
    assert_eq!(p.total, 3);

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn source_id_and_cached_count_align_for_media_clips() {
    let project = Project::default();
    let clip = Clip::new(
        ClipId(2),
        ClipSource::SolidColor,
        0,
        0,
        5,
        Rational::one(),
        Rational::one(),
    );
    let id = bg_remove_source_id(&project, &clip);
    assert_ne!(id, 0);
    let cfg = vv_bgremove::Ben3Config {
        custom_models_dir: Some(
            std::env::temp_dir().join(format!("vv-session-bgcount-{}", std::process::id())),
        ),
        ..Default::default()
    };
    let (cached, total) = clip_cached_mask_count(&project, &clip, &cfg, None);
    assert_eq!(cached, 0);
    assert_eq!(total, 5);
}
