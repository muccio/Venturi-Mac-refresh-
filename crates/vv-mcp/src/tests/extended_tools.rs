use serde_json::Value;
use vv_session::Session;

use crate::dispatch::tests::{error, ok};
use crate::tools::*;

fn with_timeline(session: &mut Session) -> String {
    ok(
        session,
        ToolCall::CreateTimeline(CreateTimelineArgs {
            name: "Main".into(),
            from_media: None,
            fps: Some([25, 1]),
            resolution: Some([1280, 720]),
        }),
    )["id"]
        .as_str()
        .unwrap()
        .to_string()
}

fn solid(session: &mut Session, timeline: &str, at: i64, duration: i64, track: Option<&str>) -> String {
    ok(
        session,
        ToolCall::AddSolidColor(AddSolidColorArgs {
            timeline_id: timeline.into(),
            if_revision: None,
            at,
            duration: Some(duration),
            track: track.map(Into::into),
            color: Some([0.0, 1.0, 0.0, 1.0]),
        }),
    )["clips"][0]["id"]
        .as_str()
        .unwrap()
        .to_string()
}

fn clip_detail(session: &mut Session, timeline: &str, clip: &str) -> Value {
    ok(
        session,
        ToolCall::GetClip(ClipArgs {
            timeline_id: timeline.into(),
            clip_id: clip.into(),
        }),
    )
}

#[test]
fn move_track_and_remove_track_work_for_video_and_audio_with_undo() {
    let mut session = Session::default();
    let tl = with_timeline(&mut session);

    ok(
        &mut session,
        ToolCall::AddTrack(AddTrackArgs {
            timeline_id: tl.clone(),
            if_revision: None,
            kind: TrackKindArg::Video,
        }),
    );
    ok(
        &mut session,
        ToolCall::AddTrack(AddTrackArgs {
            timeline_id: tl.clone(),
            if_revision: None,
            kind: TrackKindArg::Audio,
        }),
    );

    let clip_v1 = solid(&mut session, &tl, 0, 50, Some("V1"));
    let clip_v2 = solid(&mut session, &tl, 0, 50, Some("V2"));

    // Move V1 up -> becomes V2 (on top of former V2, which becomes V1).
    let moved = ok(
        &mut session,
        ToolCall::MoveTrack(MoveTrackArgs {
            timeline_id: tl.clone(),
            if_revision: None,
            track: "V1".into(),
            direction: Some(TrackMoveDirectionArg::Up),
            position: None,
        }),
    );
    assert_eq!(moved["moved"], true);
    assert_eq!(moved["new_track"], "V2");
    assert_eq!(clip_detail(&mut session, &tl, &clip_v1)["track"], "V2");
    assert_eq!(clip_detail(&mut session, &tl, &clip_v2)["track"], "V1");

    // Undo restores V1 / V2.
    ok(&mut session, ToolCall::Undo);
    assert_eq!(clip_detail(&mut session, &tl, &clip_v1)["track"], "V1");
    assert_eq!(clip_detail(&mut session, &tl, &clip_v2)["track"], "V2");

    // Move A2 up to A1.
    let audio_moved = ok(
        &mut session,
        ToolCall::MoveTrack(MoveTrackArgs {
            timeline_id: tl.clone(),
            if_revision: None,
            track: "A2".into(),
            direction: Some(TrackMoveDirectionArg::Up),
            position: None,
        }),
    );
    assert_eq!(audio_moved["moved"], true);
    assert_eq!(audio_moved["new_track"], "A1");

    // Remove V2 succeeds; removing the last remaining video track V1 fails.
    ok(
        &mut session,
        ToolCall::RemoveTrack(RemoveTrackArgs {
            timeline_id: tl.clone(),
            if_revision: None,
            track: "V2".into(),
        }),
    );
    let err = error(
        &mut session,
        ToolCall::RemoveTrack(RemoveTrackArgs {
            timeline_id: tl,
            if_revision: None,
            track: "V1".into(),
        }),
    );
    assert!(err.contains("last track"));
}

#[test]
fn set_and_remove_clip_filters_cover_chroma_key_bg_remove_shadertoy_and_p5() {
    let mut session = Session::default();
    let tl = with_timeline(&mut session);
    let clip = solid(&mut session, &tl, 0, 50, Some("V1"));

    // Chroma Key
    ok(
        &mut session,
        ToolCall::SetClipFilter(SetClipFilterArgs {
            timeline_id: tl.clone(),
            if_revision: None,
            clip_ids: vec![clip.clone()],
            kind: FilterKindArg::ChromaKey,
            enabled: Some(true),
            radius: None,
            blur_direction: None,
            amount: None,
            offset: None,
            grow: None,
            color: None,
            grade_preset: None,
            saturation: None,
            shadows_luma: None,
            midtones_luma: None,
            highlights_luma: None,
            offset_luma: None,
            shadertoy_preset: None,
            code: None,
            speed: None,
            params: None,
            p5_preset: None,
            p5_blend_mode: None,
            threshold: None,
            softness: None,
            choke: Some(0.2),
            feather: None,
            invert: Some(false),
            bg_mode: None,
            bg_color: None,
            hypothesis: None,
            key_color: Some([0.0, 1.0, 0.0, 1.0]),
            similarity: Some(0.4),
            smoothness: Some(0.15),
            spill: Some(0.6),
        }),
    );

    // Background Removal (BEN3)
    ok(
        &mut session,
        ToolCall::SetClipFilter(SetClipFilterArgs {
            timeline_id: tl.clone(),
            if_revision: None,
            clip_ids: vec![clip.clone()],
            kind: FilterKindArg::BackgroundRemoval,
            enabled: Some(true),
            radius: None,
            blur_direction: None,
            amount: None,
            offset: None,
            grow: None,
            color: None,
            grade_preset: None,
            saturation: None,
            shadows_luma: None,
            midtones_luma: None,
            highlights_luma: None,
            offset_luma: None,
            shadertoy_preset: None,
            code: None,
            speed: None,
            params: None,
            p5_preset: None,
            p5_blend_mode: None,
            threshold: Some(0.6),
            softness: Some(0.1),
            choke: None,
            feather: Some(2.0),
            invert: None,
            bg_mode: Some(BgReplaceModeArg::Transparent),
            bg_color: None,
            hypothesis: None,
            key_color: None,
            similarity: None,
            smoothness: None,
            spill: None,
        }),
    );

    // Shadertoy + P5
    ok(
        &mut session,
        ToolCall::SetClipFilter(SetClipFilterArgs {
            timeline_id: tl.clone(),
            if_revision: None,
            clip_ids: vec![clip.clone()],
            kind: FilterKindArg::Shadertoy,
            enabled: Some(true),
            radius: None,
            blur_direction: None,
            amount: None,
            offset: None,
            grow: None,
            color: None,
            grade_preset: None,
            saturation: None,
            shadows_luma: None,
            midtones_luma: None,
            highlights_luma: None,
            offset_luma: None,
            shadertoy_preset: Some(ShadertoyPresetArg::CyberpunkGrid),
            code: None,
            speed: Some(1.5),
            params: Some([0.2, 0.4, 0.6, 0.8]),
            p5_preset: None,
            p5_blend_mode: None,
            threshold: None,
            softness: None,
            choke: None,
            feather: None,
            invert: None,
            bg_mode: None,
            bg_color: None,
            hypothesis: None,
            key_color: None,
            similarity: None,
            smoothness: None,
            spill: None,
        }),
    );

    let filters = clip_detail(&mut session, &tl, &clip)["effects"]["filters"]
        .as_array()
        .unwrap()
        .clone();
    assert_eq!(filters.len(), 3);
    assert_eq!(filters[0]["kind"], "ChromaKey");
    assert_eq!(filters[1]["kind"], "BackgroundRemoval");
    assert_eq!(filters[2]["kind"], "Shadertoy");

    // Keyframe ChromaKey similarity param 0.
    ok(
        &mut session,
        ToolCall::SetKeyframe(SetKeyframeArgs {
            timeline_id: tl.clone(),
            if_revision: None,
            clip_id: clip.clone(),
            param: KeyframeParamArg::FilterParam,
            filter_kind: Some(FilterKindArg::ChromaKey),
            param_index: Some(0),
            timeline_frame: 10,
            value: 0.55,
            interpolation: Some(InterpolationArg::EaseInOut),
        }),
    );
    ok(
        &mut session,
        ToolCall::RemoveKeyframe(RemoveKeyframeArgs {
            timeline_id: tl.clone(),
            if_revision: None,
            clip_id: clip.clone(),
            param: KeyframeParamArg::FilterParam,
            filter_kind: Some(FilterKindArg::ChromaKey),
            param_index: Some(0),
            timeline_frame: 10,
        }),
    );

    // Remove ChromaKey filter only.
    ok(
        &mut session,
        ToolCall::RemoveClipFilter(RemoveClipFilterArgs {
            timeline_id: tl.clone(),
            if_revision: None,
            clip_ids: vec![clip.clone()],
            kind: Some(FilterKindArg::ChromaKey),
        }),
    );
    let remaining = clip_detail(&mut session, &tl, &clip)["effects"]["filters"]
        .as_array()
        .unwrap()
        .len();
    assert_eq!(remaining, 2);
}

#[test]
fn shadertoy_cross_transition_mixer_folders_precision_and_otio_export() {
    let mut session = Session::default();
    let tl = with_timeline(&mut session);
    let c1 = solid(&mut session, &tl, 0, 40, Some("V1"));
    let _c2 = solid(&mut session, &tl, 40, 40, Some("V1"));

    // Cross transition using a Shadertoy preset
    let cross = ok(
        &mut session,
        ToolCall::SetCrossTransition(SetCrossTransitionArgs {
            timeline_id: tl.clone(),
            if_revision: None,
            left_clip_id: c1.clone(),
            kind: Some(TransitionKindArg::Shadertoy),
            shadertoy_preset: Some(ShadertoyTransitionPresetArg::SimplexNoiseBurn),
            duration: Some(20),
            direction: None,
            ease: Some(EaseArg::InOut),
            curve: Some(0.5),
        }),
    );
    assert_eq!(cross["cross_transitions"].as_array().unwrap().len(), 1);

    // Mixer gain/pan + audio effect
    let mix = ok(
        &mut session,
        ToolCall::SetTrackMixer(SetTrackMixerArgs {
            timeline_id: tl.clone(),
            if_revision: None,
            channel: "A1".into(),
            gain_db: Some(-6.0),
            pan: Some(0.25),
        }),
    );
    assert!((mix["mixer"]["gain_db"].as_f64().unwrap() - (-6.0)).abs() < 1e-4);

    let fx = ok(
        &mut session,
        ToolCall::AddAudioEffect(AddAudioEffectArgs {
            timeline_id: tl.clone(),
            if_revision: None,
            channel: "master".into(),
            kind: AudioEffectKindArg::Equalizer,
            target_db: None,
        }),
    );
    assert_eq!(fx["mixer"]["effects"].as_array().unwrap().len(), 1);

    ok(
        &mut session,
        ToolCall::RemoveAudioEffect(RemoveAudioEffectArgs {
            timeline_id: tl.clone(),
            if_revision: None,
            channel: "master".into(),
            index: 0,
        }),
    );

    // Folders & precision & rename/duplicate timeline
    let folder = ok(
        &mut session,
        ToolCall::CreateFolder(CreateFolderArgs {
            name: "B-Roll".into(),
            parent_folder_id: None,
        }),
    );
    let folder_id = folder["id"].as_str().unwrap().to_string();
    ok(
        &mut session,
        ToolCall::RenameFolder(RenameFolderArgs {
            folder_id: folder_id.clone(),
            name: "Footage".into(),
        }),
    );
    ok(
        &mut session,
        ToolCall::DeleteFolder(FolderIdArgs { folder_id }),
    );

    let prec = ok(
        &mut session,
        ToolCall::SetProcessingPrecision(SetProcessingPrecisionArgs {
            precision: PrecisionArg::High,
        }),
    );
    assert_eq!(prec["precision"], "high");

    let dup = ok(
        &mut session,
        ToolCall::DuplicateTimeline(DuplicateTimelineArgs {
            timeline_id: tl.clone(),
            name: Some("Main v2".into()),
        }),
    );
    assert_eq!(dup["name"], "Main v2");

    // Export OTIO to temp file
    let otio_path = std::env::temp_dir().join(format!("vv-mcp-test-{}.otio", std::process::id()));
    ok(
        &mut session,
        ToolCall::ExportOtio(ExportOtioArgs {
            timeline_id: tl,
            path: otio_path.to_string_lossy().into_owned(),
        }),
    );
    assert!(otio_path.exists());
    let _ = std::fs::remove_file(otio_path);
}
