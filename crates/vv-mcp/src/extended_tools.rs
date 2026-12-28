//! Extended MCP tools covering track reordering/removal, all video filters
//! (including Chroma Key, BEN3 Background Removal, Shadertoy, P5.js),
//! cross-transitions, keyframes, audio mixer/effects, FFT/peak audio envelope
//! generation, clip speed/slip/title/compound, folders, precision, and OTIO export.

use std::path::Path;

use serde_json::json;
use vv_audio::envelope::{
    AnalysisMode, BandPreset, EnvelopeSettings, PeakSettings, compute_envelope, detect_peaks,
    simplify_keyframes,
};
use vv_core::{
    AddAudioEffect, AddEntities, ApplyAudioKeyframes, AudioEffect, AudioEffectKind, Axis,
    BgReplaceMode, BlurDirection, ClipFilter, ClipSource, CommandLabel, CrossTransition,
    DeleteFolder, Ease, Equalizer, FilterKind, FrameIdx, GradeParam, GradePreset, GradeTracks,
    Interpolation, KeyframeTarget, KeyframeValue, MediaFolder, MixerChannel, MixerParam,
    MoveFolder, MoveTrack, MultibandCompressor, NormalizeMode, P5BlendMode, P5Preset,
    ProcessingPrecision, PushDirection, Rational, RemoveAudioEffect, RemoveKeyframe, RemoveMedia,
    RemoveTrack, RenameFolder, RenameTimeline, SetClipFreeze, SetClipSpeed, SetCrossTransition,
    SetMediaFolder, SetMixerParam, SetProcessingPrecision, ShadertoyTransitionPreset, SlipClip,
    SpeedFit, TextAlign, TimelineId, TrackKind, TransformParam, Transition, TransitionKind,
    UpsertKeyframe, compound_clip_commands, export_otio as core_export_otio, plan_compound_clip,
    set_clip_filters, set_clip_title,
};
use vv_session::Session;

use crate::edit_tools::{clips_json, ensure_kind, ensure_unlocked, fail, one_step, rgba};
use crate::ids::{self, key_to_string};
use crate::json::{project_json, timeline_detail_json, timeline_json, track_name};
use crate::tools::*;

type Result<T> = std::result::Result<T, ToolError>;

pub(crate) fn remove_track(session: &mut Session, args: RemoveTrackArgs) -> ToolResult {
    let timeline = ids::timeline_id(&session.project, &args.timeline_id)?;
    ids::check_revision(session, timeline, args.if_revision.as_deref())?;
    let idx = ids::track_index(&session.project, timeline, &args.track)?;
    ensure_unlocked(&session.project, timeline, idx)?;
    let kind = session.project.timelines[timeline].tracks[idx].kind;
    if session.project.timelines[timeline]
        .tracks_of_kind(kind)
        .count()
        <= 1
    {
        return fail("cannot remove the last track of this kind");
    }
    one_step(session, timeline, None, |s| {
        s.history
            .do_command(&mut s.project, Box::new(RemoveTrack::new(timeline, idx)));
        Ok(timeline_detail_json(s, timeline))
    })
}

pub(crate) fn move_track(session: &mut Session, args: MoveTrackArgs) -> ToolResult {
    let timeline = ids::timeline_id(&session.project, &args.timeline_id)?;
    ids::check_revision(session, timeline, args.if_revision.as_deref())?;
    let from = ids::track_index(&session.project, timeline, &args.track)?;
    let tl = &session.project.timelines[timeline];
    let target = match (args.direction, args.position) {
        (Some(_), Some(_)) => {
            return fail("pass either `direction` or `position`, not both");
        }
        (None, None) => {
            return fail("pass either `direction` (up/down/top/bottom) or `position` (1-based)");
        }
        (Some(dir), None) => match dir {
            TrackMoveDirectionArg::Up => tl.adjacent_track_of_kind(from, true),
            TrackMoveDirectionArg::Down => tl.adjacent_track_of_kind(from, false),
            TrackMoveDirectionArg::Top => tl.extreme_track_of_kind(from, true),
            TrackMoveDirectionArg::Bottom => tl.extreme_track_of_kind(from, false),
        },
        (None, Some(pos)) => {
            let kind = tl.tracks[from].kind;
            let same_kind: Vec<usize> = tl.tracks_of_kind(kind).map(|(i, _)| i).collect();
            if pos == 0 || pos > same_kind.len() {
                return fail(format!(
                    "`position` must be between 1 and {} for this track kind",
                    same_kind.len()
                ));
            }
            let dst = same_kind[pos - 1];
            (dst != from).then_some(dst)
        }
    };
    let Some(to) = target else {
        return Ok(ToolOutput::json(json!({
            "moved": false,
            "track": track_name(&session.project, timeline, from),
            "timeline": timeline_detail_json(session, timeline),
        })));
    };
    one_step(session, timeline, None, |s| {
        s.history
            .do_command(&mut s.project, Box::new(MoveTrack::new(timeline, from, to)));
        Ok(json!({
            "moved": true,
            "new_track": track_name(&s.project, timeline, to),
            "tracks": s.project.timelines[timeline]
                .tracks
                .iter()
                .enumerate()
                .map(|(i, _)| track_name(&s.project, timeline, i))
                .collect::<Vec<_>>(),
        }))
    })
}

fn parse_mixer_channel(
    session: &Session,
    timeline: TimelineId,
    channel: &str,
) -> Result<MixerChannel> {
    if channel.trim().eq_ignore_ascii_case("master") {
        return Ok(MixerChannel::Master);
    }
    let idx = ids::track_index(&session.project, timeline, channel)?;
    ensure_kind(&session.project, timeline, idx, TrackKind::Audio)?;
    Ok(MixerChannel::Track(idx))
}

pub(crate) fn set_track_mixer(session: &mut Session, args: SetTrackMixerArgs) -> ToolResult {
    let timeline = ids::timeline_id(&session.project, &args.timeline_id)?;
    ids::check_revision(session, timeline, args.if_revision.as_deref())?;
    let channel = parse_mixer_channel(session, timeline, &args.channel)?;
    if args.gain_db.is_none() && args.pan.is_none() {
        return fail("pass at least one of `gain_db` or `pan`");
    }
    one_step(session, timeline, None, |s| {
        if let Some(gain) = args.gain_db {
            s.history.do_command(
                &mut s.project,
                Box::new(SetMixerParam::new(
                    timeline,
                    channel,
                    MixerParam::GainDb,
                    gain,
                )),
            );
        }
        if let Some(pan) = args.pan {
            s.history.do_command(
                &mut s.project,
                Box::new(SetMixerParam::new(timeline, channel, MixerParam::Pan, pan)),
            );
        }
        let strip = match channel {
            MixerChannel::Master => &s.project.timelines[timeline].master,
            MixerChannel::Track(i) => &s.project.timelines[timeline].tracks[i].mix,
        };
        Ok(json!({
            "channel": args.channel,
            "mixer": serde_json::to_value(strip).unwrap_or_default(),
        }))
    })
}

pub(crate) fn add_audio_effect(session: &mut Session, args: AddAudioEffectArgs) -> ToolResult {
    let timeline = ids::timeline_id(&session.project, &args.timeline_id)?;
    ids::check_revision(session, timeline, args.if_revision.as_deref())?;
    let channel = parse_mixer_channel(session, timeline, &args.channel)?;
    let kind = match args.kind {
        AudioEffectKindArg::Normalize => AudioEffectKind::Normalize {
            target_db: args.target_db.unwrap_or(-1.0).clamp(-60.0, 0.0),
            mode: NormalizeMode::SamplePeak,
            set_level: vv_core::SetLevel::Relative,
        },
        AudioEffectKindArg::Equalizer => AudioEffectKind::Equalizer(Equalizer::DEFAULT),
        AudioEffectKindArg::MultibandCompressor => {
            AudioEffectKind::MultibandCompressor(MultibandCompressor::DEFAULT)
        }
        AudioEffectKindArg::Mono => AudioEffectKind::Mono,
    };
    let effect = AudioEffect::new(kind);
    one_step(session, timeline, None, |s| {
        s.history.do_command(
            &mut s.project,
            Box::new(AddAudioEffect::new(timeline, channel, effect)),
        );
        let strip = match channel {
            MixerChannel::Master => &s.project.timelines[timeline].master,
            MixerChannel::Track(i) => &s.project.timelines[timeline].tracks[i].mix,
        };
        Ok(json!({
            "channel": args.channel,
            "mixer": serde_json::to_value(strip).unwrap_or_default(),
        }))
    })
}

pub(crate) fn remove_audio_effect(
    session: &mut Session,
    args: RemoveAudioEffectArgs,
) -> ToolResult {
    let timeline = ids::timeline_id(&session.project, &args.timeline_id)?;
    ids::check_revision(session, timeline, args.if_revision.as_deref())?;
    let channel = parse_mixer_channel(session, timeline, &args.channel)?;
    let count = match channel {
        MixerChannel::Master => session.project.timelines[timeline].master.effects.len(),
        MixerChannel::Track(i) => session.project.timelines[timeline].tracks[i]
            .mix
            .effects
            .len(),
    };
    if args.index >= count {
        return fail(format!(
            "effect index {} out of range (channel has {} effects)",
            args.index, count
        ));
    }
    one_step(session, timeline, None, |s| {
        s.history.do_command(
            &mut s.project,
            Box::new(RemoveAudioEffect::new(timeline, channel, args.index)),
        );
        let strip = match channel {
            MixerChannel::Master => &s.project.timelines[timeline].master,
            MixerChannel::Track(i) => &s.project.timelines[timeline].tracks[i].mix,
        };
        Ok(json!({
            "channel": args.channel,
            "mixer": serde_json::to_value(strip).unwrap_or_default(),
        }))
    })
}

pub(crate) fn slip_clip(session: &mut Session, args: SlipClipArgs) -> ToolResult {
    let timeline = ids::timeline_id(&session.project, &args.timeline_id)?;
    ids::check_revision(session, timeline, args.if_revision.as_deref())?;
    let refs = ids::clip_refs(&session.project, timeline, &args.clip_ids)?;
    for &(track, _) in &refs {
        ensure_unlocked(&session.project, timeline, track)?;
    }
    one_step(session, timeline, Some(CommandLabel::SlipClips), |s| {
        for &(track, id) in &refs {
            s.history.do_command(
                &mut s.project,
                Box::new(SlipClip::new(timeline, track, id, args.delta)),
            );
        }
        Ok(json!({ "clips": clips_json(&s.project, timeline, &refs) }))
    })
}

pub(crate) fn set_clip_speed(session: &mut Session, args: SetClipSpeedArgs) -> ToolResult {
    let timeline = ids::timeline_id(&session.project, &args.timeline_id)?;
    ids::check_revision(session, timeline, args.if_revision.as_deref())?;
    let refs = ids::clip_refs(&session.project, timeline, &args.clip_ids)?;
    for &(track, _) in &refs {
        ensure_unlocked(&session.project, timeline, track)?;
    }
    if args.speed.is_none() && args.freeze_at.is_none() && !args.unfreeze {
        return fail("pass `speed`, `freeze_at`, or `unfreeze: true`");
    }
    if let Some(speed) = args.speed
        && (!speed.is_finite() || speed <= 0.0)
    {
        return fail("`speed` must be a positive finite number");
    }
    let fit = match args.fit.unwrap_or(SpeedFitArg::Resize) {
        SpeedFitArg::Ripple => SpeedFit::Ripple,
        SpeedFitArg::KeepLength => SpeedFit::KeepLength,
        SpeedFitArg::Resize => SpeedFit::Resize,
    };
    one_step(session, timeline, None, |s| {
        if let Some(speed) = args.speed {
            let num = (speed * 1000.0).round().max(1.0) as i32;
            let rational = Rational::new(num, 1000);
            s.history.do_command(
                &mut s.project,
                Box::new(SetClipSpeed::new(
                    timeline,
                    refs.clone(),
                    rational,
                    args.pitch_correction,
                    fit,
                )),
            );
        }
        if args.unfreeze {
            s.history.do_command(
                &mut s.project,
                Box::new(SetClipFreeze::new(timeline, refs.clone(), None)),
            );
        } else if let Some(at) = args.freeze_at {
            s.history.do_command(
                &mut s.project,
                Box::new(SetClipFreeze::new(timeline, refs.clone(), Some(at))),
            );
        }
        Ok(json!({ "clips": clips_json(&s.project, timeline, &refs) }))
    })
}

fn shadertoy_preset_code(preset: ShadertoyPresetArg) -> &'static str {
    use vv_core::shadertoy_presets as sp;
    match preset {
        ShadertoyPresetArg::Plasma => sp::PLASMA,
        ShadertoyPresetArg::CyberpunkGrid => sp::CYBERPUNK_GRID,
        ShadertoyPresetArg::Raymarching => sp::RAYMARCHING,
        ShadertoyPresetArg::RippleWarp => sp::RIPPLE_WARP,
        ShadertoyPresetArg::CrtScanlines => sp::CRT_SCANLINES,
        ShadertoyPresetArg::VhsGlitch => sp::VHS_GLITCH,
        ShadertoyPresetArg::AudioVisualizer => sp::AUDIO_VISUALIZER,
    }
}

fn p5_preset_to_core(preset: P5PresetArg) -> P5Preset {
    match preset {
        P5PresetArg::AsciiColor => P5Preset::AsciiColor,
        P5PresetArg::AsciiMono => P5Preset::AsciiMono,
        P5PresetArg::ParticleSampler => P5Preset::ParticleSampler,
        P5PresetArg::WaveMatrix => P5Preset::WaveMatrix,
        P5PresetArg::SpectrumRings => P5Preset::SpectrumRings,
        P5PresetArg::GlitchPixelSort => P5Preset::GlitchPixelSort,
        P5PresetArg::Custom => P5Preset::Custom,
    }
}

fn p5_blend_to_core(blend: P5BlendModeArg) -> P5BlendMode {
    match blend {
        P5BlendModeArg::Normal => P5BlendMode::Normal,
        P5BlendModeArg::Add => P5BlendMode::Add,
        P5BlendModeArg::Screen => P5BlendMode::Screen,
        P5BlendModeArg::Multiply => P5BlendMode::Multiply,
        P5BlendModeArg::Overlay => P5BlendMode::Overlay,
    }
}

pub(crate) fn set_clip_filter(session: &mut Session, args: SetClipFilterArgs) -> ToolResult {
    let timeline = ids::timeline_id(&session.project, &args.timeline_id)?;
    ids::check_revision(session, timeline, args.if_revision.as_deref())?;
    let refs = ids::clip_refs(&session.project, timeline, &args.clip_ids)?;
    for &(track, _) in &refs {
        ensure_kind(&session.project, timeline, track, TrackKind::Video)?;
        ensure_unlocked(&session.project, timeline, track)?;
    }
    let shadow_color = args.color.map(rgba).transpose()?;
    let bg_color = args.bg_color.map(rgba).transpose()?;
    let key_color = args.key_color.map(rgba).transpose()?;
    let kind = args.kind.to_core();

    one_step(session, timeline, Some(CommandLabel::Filters), |s| {
        for &(track, id) in &refs {
            let mut filters = s.project.timelines[timeline]
                .clip(track, id)
                .expect("resolved")
                .effects
                .filters
                .clone();
            let pos = if let Some(p) = filters.iter().position(|f| f.kind == kind) {
                p
            } else {
                filters.push(ClipFilter::new(kind));
                filters.len() - 1
            };
            let f = &mut filters[pos];
            if let Some(enabled) = args.enabled {
                f.enabled = enabled;
            }
            if let Some(radius) = args.radius {
                f.radius.default = radius.clamp(0.0, vv_core::BLUR_RADIUS_MAX);
            }
            if let Some(dir) = args.blur_direction {
                f.direction.default = match dir {
                    BlurDirectionArg::Both => BlurDirection::Both,
                    BlurDirectionArg::Horizontal => BlurDirection::Horizontal,
                    BlurDirectionArg::Vertical => BlurDirection::Vertical,
                };
            }
            if let Some(amount) = args.amount {
                f.amount.default = amount;
            }
            if let Some([ox, oy]) = args.offset {
                f.offset[0].default = ox;
                f.offset[1].default = oy;
            }
            if let Some(grow) = args.grow {
                f.grow.default = grow.clamp(0.0, vv_core::SHADOW_GROW_MAX);
            }
            if let Some(color) = shadow_color {
                f.color = color;
            }
            if kind == FilterKind::ColorCorrection {
                if let Some(preset) = args.grade_preset {
                    f.grade = match preset {
                        GradePresetArg::Neutral => GradeTracks::default(),
                        GradePresetArg::BlackAndWhite => {
                            GradeTracks::constant(GradePreset::BlackAndWhite.value())
                        }
                    };
                }
                if let Some(v) = args.saturation {
                    f.grade.track_mut(GradeParam::Saturation).default = v.clamp(0.0, 2.0);
                }
                if let Some(v) = args.shadows_luma {
                    f.grade.track_mut(GradeParam::ShadowsLuma).default = v.clamp(-1.0, 1.0);
                }
                if let Some(v) = args.midtones_luma {
                    f.grade.track_mut(GradeParam::MidtonesLuma).default = v.clamp(-1.0, 1.0);
                }
                if let Some(v) = args.highlights_luma {
                    f.grade.track_mut(GradeParam::HighlightsLuma).default = v.clamp(-1.0, 1.0);
                }
                if let Some(v) = args.offset_luma {
                    f.grade.track_mut(GradeParam::OffsetLuma).default = v.clamp(-1.0, 1.0);
                }
            }
            if kind == FilterKind::Shadertoy {
                let st = f.shadertoy.get_or_insert_with(Default::default);
                if let Some(preset) = args.shadertoy_preset {
                    st.code = shadertoy_preset_code(preset).to_string();
                }
                if let Some(code) = &args.code {
                    st.code = code.clone();
                }
                if let Some(speed) = args.speed {
                    st.speed = speed;
                }
                if let Some(params) = args.params {
                    for i in 0..4 {
                        st.params[i].default = params[i];
                    }
                }
            }
            if kind == FilterKind::P5Canvas {
                let p5 = f.p5.get_or_insert_with(Default::default);
                if let Some(preset) = args.p5_preset {
                    let core_preset = p5_preset_to_core(preset);
                    p5.preset = core_preset;
                    if core_preset != P5Preset::Custom {
                        p5.code = core_preset.code().to_string();
                    }
                }
                if let Some(code) = &args.code {
                    p5.code = code.clone();
                    p5.preset = P5Preset::Custom;
                }
                if let Some(blend) = args.p5_blend_mode {
                    p5.blend_mode = p5_blend_to_core(blend);
                }
                if let Some(params) = args.params {
                    for i in 0..4 {
                        p5.params[i].default = params[i];
                    }
                }
            }
            if kind == FilterKind::BackgroundRemoval {
                let bg = f.bg_remove.get_or_insert_with(Default::default);
                if let Some(v) = args.threshold {
                    bg.threshold.default = v.clamp(0.0, 1.0);
                }
                if let Some(v) = args.softness {
                    bg.softness.default = v.clamp(0.001, 0.5);
                }
                if let Some(v) = args.choke {
                    bg.choke.default = v.clamp(-1.0, 1.0);
                }
                if let Some(v) = args.feather {
                    bg.feather.default = v.clamp(0.0, 16.0);
                }
                if let Some(v) = args.invert {
                    bg.invert = v;
                }
                if let Some(mode) = args.bg_mode {
                    bg.bg_mode = match mode {
                        BgReplaceModeArg::Transparent => BgReplaceMode::Transparent,
                        BgReplaceModeArg::SolidColor => BgReplaceMode::SolidColor,
                    };
                }
                if let Some(c) = bg_color {
                    bg.bg_color = c;
                }
                if let Some(h) = args.hypothesis {
                    bg.hypothesis = Some(h.min(2));
                }
            }
            if kind == FilterKind::ChromaKey {
                let ck = f.chroma_key.get_or_insert_with(Default::default);
                if let Some(c) = key_color {
                    ck.key_color = c;
                }
                if let Some(v) = args.similarity {
                    ck.similarity.default = v.clamp(0.0, 1.0);
                }
                if let Some(v) = args.smoothness {
                    ck.smoothness.default = v.clamp(0.001, 0.5);
                }
                if let Some(v) = args.spill {
                    ck.spill.default = v.clamp(0.0, 1.0);
                }
                if let Some(v) = args.choke {
                    ck.choke.default = v.clamp(-1.0, 1.0);
                }
                if let Some(v) = args.invert {
                    ck.invert = v;
                }
            }
            s.history.do_command(
                &mut s.project,
                Box::new(set_clip_filters(timeline, track, id, filters)),
            );
        }
        Ok(json!({ "clips": clips_json(&s.project, timeline, &refs) }))
    })
}

pub(crate) fn remove_clip_filter(
    session: &mut Session,
    args: RemoveClipFilterArgs,
) -> ToolResult {
    let timeline = ids::timeline_id(&session.project, &args.timeline_id)?;
    ids::check_revision(session, timeline, args.if_revision.as_deref())?;
    let refs = ids::clip_refs(&session.project, timeline, &args.clip_ids)?;
    for &(track, _) in &refs {
        ensure_kind(&session.project, timeline, track, TrackKind::Video)?;
        ensure_unlocked(&session.project, timeline, track)?;
    }
    let kind = args.kind.map(FilterKindArg::to_core);
    one_step(session, timeline, Some(CommandLabel::Filters), |s| {
        for &(track, id) in &refs {
            let mut filters = s.project.timelines[timeline]
                .clip(track, id)
                .expect("resolved")
                .effects
                .filters
                .clone();
            match kind {
                Some(k) => filters.retain(|f| f.kind != k),
                None => filters.clear(),
            }
            s.history.do_command(
                &mut s.project,
                Box::new(set_clip_filters(timeline, track, id, filters)),
            );
        }
        Ok(json!({ "clips": clips_json(&s.project, timeline, &refs) }))
    })
}

pub(crate) fn set_cross_transition(
    session: &mut Session,
    args: SetCrossTransitionArgs,
) -> ToolResult {
    let timeline = ids::timeline_id(&session.project, &args.timeline_id)?;
    ids::check_revision(session, timeline, args.if_revision.as_deref())?;
    let (track, left_id) = ids::clip_ref(&session.project, timeline, &args.left_clip_id)?;
    ensure_kind(&session.project, timeline, track, TrackKind::Video)?;
    ensure_unlocked(&session.project, timeline, track)?;
    if args.duration.is_some_and(|d| d <= 0) {
        return fail("`duration` must be at least 1 frame");
    }
    if args.curve.is_some_and(|c| !(0.0..=1.0).contains(&c)) {
        return fail("`curve` must be between 0 and 1");
    }
    let tl = &session.project.timelines[timeline];
    let left_clip = tl.clip(track, left_id).expect("resolved");
    let right_clip = tl.tracks[track]
        .clips
        .iter()
        .find(|c| c.timeline_start == left_clip.timeline_end());

    let value = if args.kind == Some(TransitionKindArg::None) {
        None
    } else {
        let Some(right) = right_clip else {
            return fail("no immediately touching clip to the right of `left_clip_id`");
        };
        let existing = tl.tracks[track]
            .crossings
            .iter()
            .find(|ct| ct.left_clip == left_id)
            .map(|ct| ct.transition.clone());
        let mut tr = existing.unwrap_or_else(|| Transition {
            kind: TransitionKind::CrossDissolve,
            duration: ((tl.fps.as_f64() * 0.6).round() as FrameIdx).max(2),
            direction: PushDirection::Right,
            ease: Ease::InOut,
            curve: 0.5,
        });
        let kind = match args.kind {
            Some(TransitionKindArg::Push) => Some(TransitionKind::Push),
            Some(TransitionKindArg::CrossDissolve) => Some(TransitionKind::CrossDissolve),
            Some(TransitionKindArg::SmoothCut) => Some(TransitionKind::SmoothCut),
            Some(TransitionKindArg::Shadertoy) => {
                let preset = args
                    .shadertoy_preset
                    .map(ShadertoyTransitionPresetArg::to_core)
                    .unwrap_or(ShadertoyTransitionPreset::LinearCrossfade);
                Some(TransitionKind::Shadertoy(preset))
            }
            _ => args
                .shadertoy_preset
                .map(|p| TransitionKind::Shadertoy(p.to_core())),
        };
        if let Some(k) = kind {
            tr.kind = k;
        }
        if let Some(d) = args.duration {
            tr.duration = d;
        }
        if let Some(dir) = args.direction {
            tr.direction = match dir {
                DirectionArg::Left => PushDirection::Left,
                DirectionArg::Right => PushDirection::Right,
                DirectionArg::Up => PushDirection::Up,
                DirectionArg::Down => PushDirection::Down,
            };
        }
        if let Some(ease) = args.ease {
            tr.ease = match ease {
                EaseArg::None => Ease::None,
                EaseArg::In => Ease::In,
                EaseArg::Out => Ease::Out,
                EaseArg::InOut => Ease::InOut,
            };
        }
        if let Some(curve) = args.curve {
            tr.curve = curve;
        }
        let max_dur = (left_clip.timeline_len.min(right.timeline_len) * 2).max(1);
        tr.duration = tr.duration.min(max_dur);
        Some(CrossTransition {
            left_clip: left_id,
            right_clip: right.id,
            transition: tr,
        })
    };

    one_step(session, timeline, Some(CommandLabel::Transition), |s| {
        s.history.do_command(
            &mut s.project,
            Box::new(SetCrossTransition::new(timeline, track, left_id, value)),
        );
        let list = &s.project.timelines[timeline].tracks[track].crossings;
        Ok(json!({
            "track": track_name(&s.project, timeline, track),
            "cross_transitions": serde_json::to_value(list).unwrap_or_default(),
        }))
    })
}

pub(crate) fn edit_title(session: &mut Session, args: EditTitleArgs) -> ToolResult {
    let timeline = ids::timeline_id(&session.project, &args.timeline_id)?;
    ids::check_revision(session, timeline, args.if_revision.as_deref())?;
    let (track, id) = ids::clip_ref(&session.project, timeline, &args.clip_id)?;
    ensure_unlocked(&session.project, timeline, track)?;
    let clip = session.project.timelines[timeline]
        .clip(track, id)
        .expect("resolved");
    if !matches!(clip.source, ClipSource::Text) {
        return fail("the clip is not a title clip");
    }
    let color = args.color.map(rgba).transpose()?;
    if args.size.is_some_and(|s| s <= 0.0) {
        return fail("`size` must be positive");
    }
    let mut title = clip.effects.title.clone().unwrap_or_default();
    if let Some(text) = args.text {
        title.content.default = text;
    }
    if let Some(size) = args.size {
        title.size = size;
    }
    if let Some(color) = color {
        title.color = color;
    }
    if let Some(family) = args.font_family {
        title.font_family = family;
    }
    if let Some(weight) = args.font_weight {
        title.font_weight = weight.clamp(100, 900);
    }
    if let Some(italic) = args.italic {
        title.italic = italic;
    }
    if let Some(align) = args.align {
        title.align = match align {
            TextAlignArg::Left => TextAlign::Left,
            TextAlignArg::Center => TextAlign::Center,
            TextAlignArg::Right => TextAlign::Right,
        };
    }
    one_step(session, timeline, Some(CommandLabel::Title), |s| {
        s.history.do_command(
            &mut s.project,
            Box::new(set_clip_title(timeline, track, id, title)),
        );
        if let Some([x, y]) = args.position {
            s.history.do_command(
                &mut s.project,
                Box::new(vv_core::set_clip_transform_param(
                    timeline,
                    track,
                    id,
                    TransformParam::PositionX,
                    x,
                )),
            );
            s.history.do_command(
                &mut s.project,
                Box::new(vv_core::set_clip_transform_param(
                    timeline,
                    track,
                    id,
                    TransformParam::PositionY,
                    y,
                )),
            );
        }
        Ok(json!({ "clips": clips_json(&s.project, timeline, &[(track, id)]) }))
    })
}

pub(crate) fn make_compound_clip(session: &mut Session, args: ClipsArgs) -> ToolResult {
    let timeline = ids::timeline_id(&session.project, &args.timeline_id)?;
    ids::check_revision(session, timeline, args.if_revision.as_deref())?;
    let refs = ids::clip_refs(&session.project, timeline, &args.clip_ids)?;
    for &(track, _) in &refs {
        ensure_unlocked(&session.project, timeline, track)?;
    }
    let Some(plan) = plan_compound_clip(&session.project, timeline, &refs) else {
        return fail("cannot create a compound clip from these clips");
    };
    one_step(session, timeline, Some(CommandLabel::MakeCompoundClip), |s| {
        let (media_id, cmds) = compound_clip_commands(&mut s.project, timeline, &refs, &plan);
        for cmd in cmds {
            s.history.do_command(&mut s.project, cmd);
        }
        let nested_timeline = s.project.media_pool[media_id].compound;
        Ok(json!({
            "compound_media_id": key_to_string(media_id),
            "nested_timeline_id": nested_timeline.map(key_to_string),
            "timeline": timeline_detail_json(s, timeline),
        }))
    })
}

fn resolve_keyframe_target(
    param: KeyframeParamArg,
    filter_kind: Option<FilterKindArg>,
    param_index: Option<usize>,
) -> Result<KeyframeTarget> {
    let need_filter = || -> Result<FilterKind> {
        filter_kind
            .map(FilterKindArg::to_core)
            .ok_or_else(|| ToolError("`filter_kind` is required for filter keyframes".into()))
    };
    Ok(match param {
        KeyframeParamArg::PositionX => KeyframeTarget::TransformParam(TransformParam::PositionX),
        KeyframeParamArg::PositionY => KeyframeTarget::TransformParam(TransformParam::PositionY),
        KeyframeParamArg::ScaleX => KeyframeTarget::TransformParam(TransformParam::ZoomX),
        KeyframeParamArg::ScaleY => KeyframeTarget::TransformParam(TransformParam::ZoomY),
        KeyframeParamArg::Rotation => KeyframeTarget::TransformParam(TransformParam::Rotation),
        KeyframeParamArg::Opacity => KeyframeTarget::TransformParam(TransformParam::Opacity),
        KeyframeParamArg::AnchorX => KeyframeTarget::TransformParam(TransformParam::AnchorX),
        KeyframeParamArg::AnchorY => KeyframeTarget::TransformParam(TransformParam::AnchorY),
        KeyframeParamArg::CropLeft => KeyframeTarget::TransformParam(TransformParam::CropLeft),
        KeyframeParamArg::CropRight => KeyframeTarget::TransformParam(TransformParam::CropRight),
        KeyframeParamArg::CropTop => KeyframeTarget::TransformParam(TransformParam::CropTop),
        KeyframeParamArg::CropBottom => KeyframeTarget::TransformParam(TransformParam::CropBottom),
        KeyframeParamArg::GainDb => KeyframeTarget::Gain,
        KeyframeParamArg::FilterRadius => KeyframeTarget::FilterRadius(need_filter()?),
        KeyframeParamArg::FilterAmount => KeyframeTarget::FilterAmount(need_filter()?),
        KeyframeParamArg::FilterGrow => KeyframeTarget::FilterGrow(need_filter()?),
        KeyframeParamArg::FilterOffsetX => KeyframeTarget::FilterOffset(need_filter()?, Axis::X),
        KeyframeParamArg::FilterOffsetY => KeyframeTarget::FilterOffset(need_filter()?, Axis::Y),
        KeyframeParamArg::FilterParam => {
            let k = need_filter()?;
            let idx = param_index.unwrap_or(0);
            if idx >= 4 {
                return fail("`param_index` must be 0..=3");
            }
            KeyframeTarget::FilterParam(k, idx)
        }
    })
}

fn target_to_value(target: KeyframeTarget, value: f32) -> Result<KeyframeValue> {
    Ok(match target {
        KeyframeTarget::TransformParam(p) => KeyframeValue::TransformParam(p, value),
        KeyframeTarget::Gain => KeyframeValue::Gain(value),
        KeyframeTarget::FilterRadius(k) => KeyframeValue::FilterRadius(k, value),
        KeyframeTarget::FilterAmount(k) => KeyframeValue::FilterAmount(k, value),
        KeyframeTarget::FilterGrow(k) => KeyframeValue::FilterGrow(k, value),
        KeyframeTarget::FilterOffset(k, a) => KeyframeValue::FilterOffset(k, a, value),
        KeyframeTarget::FilterParam(k, idx) => KeyframeValue::FilterParam(k, idx, value),
        _ => return fail("unsupported keyframe target"),
    })
}

pub(crate) fn set_keyframe(session: &mut Session, args: SetKeyframeArgs) -> ToolResult {
    let timeline = ids::timeline_id(&session.project, &args.timeline_id)?;
    ids::check_revision(session, timeline, args.if_revision.as_deref())?;
    let (track, id) = ids::clip_ref(&session.project, timeline, &args.clip_id)?;
    ensure_unlocked(&session.project, timeline, track)?;
    let target = resolve_keyframe_target(args.param, args.filter_kind, args.param_index)?;
    let kv = target_to_value(target, args.value)?;
    let interp = args
        .interpolation
        .map(InterpolationArg::to_core)
        .unwrap_or(Interpolation::Linear);
    let source_frame = session.project.timelines[timeline]
        .clip(track, id)
        .expect("resolved")
        .source_frame_at(args.timeline_frame);
    one_step(session, timeline, Some(CommandLabel::SetKeyframe), |s| {
        s.history.do_command(
            &mut s.project,
            Box::new(UpsertKeyframe::new(timeline, track, id, source_frame, kv, interp)),
        );
        Ok(json!({
            "clip_id": args.clip_id,
            "timeline_frame": args.timeline_frame,
            "source_frame": source_frame,
            "value": args.value,
        }))
    })
}

pub(crate) fn remove_keyframe(session: &mut Session, args: RemoveKeyframeArgs) -> ToolResult {
    let timeline = ids::timeline_id(&session.project, &args.timeline_id)?;
    ids::check_revision(session, timeline, args.if_revision.as_deref())?;
    let (track, id) = ids::clip_ref(&session.project, timeline, &args.clip_id)?;
    ensure_unlocked(&session.project, timeline, track)?;
    let target = resolve_keyframe_target(args.param, args.filter_kind, args.param_index)?;
    let source_frame = session.project.timelines[timeline]
        .clip(track, id)
        .expect("resolved")
        .source_frame_at(args.timeline_frame);
    one_step(session, timeline, Some(CommandLabel::RemoveKeyframe), |s| {
        s.history.do_command(
            &mut s.project,
            Box::new(RemoveKeyframe::new(timeline, track, id, target, source_frame)),
        );
        Ok(json!({
            "clip_id": args.clip_id,
            "timeline_frame": args.timeline_frame,
            "source_frame": source_frame,
        }))
    })
}

pub(crate) fn generate_audio_envelope(
    session: &mut Session,
    args: GenerateAudioEnvelopeArgs,
) -> ToolResult {
    let timeline = ids::timeline_id(&session.project, &args.timeline_id)?;
    ids::check_revision(session, timeline, args.if_revision.as_deref())?;
    let (track, id) = ids::clip_ref(&session.project, timeline, &args.clip_id)?;
    ensure_unlocked(&session.project, timeline, track)?;
    let target = resolve_keyframe_target(args.param, args.filter_kind, args.param_index)?;

    let (tl_start, tl_end, fps, source_origin) = {
        let tl = &session.project.timelines[timeline];
        let clip = tl.clip(track, id).expect("resolved");
        (
            clip.timeline_start,
            clip.timeline_end(),
            tl.fps,
            clip.source_frame_at(clip.timeline_start),
        )
    };
    let num_frames = (tl_end - tl_start).max(1) as usize;

    let (samples, sample_rate) = if let Some(media_str) = &args.media_id {
        let media_id = ids::media_id(&session.project, media_str)?;
        let item = &session.project.media_pool[media_id];
        let stream = args.stream.unwrap_or(0);
        let media_end = (num_frames as i64).min(item.meta.duration_frames.max(1));
        vv_session::analysis::media_mono_samples(&item.path, stream, item.meta.fps, 0..media_end)
            .map_err(ToolError)?
    } else {
        vv_session::analysis::timeline_mono_samples(&session.project, timeline, tl_start..tl_end)
            .map_err(|e| ToolError(e.to_string()))?
    };

    let mode = if let Some([lo, hi]) = args.custom_band_hz {
        if lo <= 0.0 || hi <= lo {
            return fail("`custom_band_hz` must satisfy 0 < low_hz < high_hz");
        }
        AnalysisMode::Band(lo, hi)
    } else {
        match args.band_preset.unwrap_or(EnvelopeBandPresetArg::Rms) {
            EnvelopeBandPresetArg::Rms => AnalysisMode::Rms,
            EnvelopeBandPresetArg::SubBass => {
                let (lo, hi) = BandPreset::SubBass.frequency_range();
                AnalysisMode::Band(lo, hi)
            }
            EnvelopeBandPresetArg::Bass => {
                let (lo, hi) = BandPreset::Bass.frequency_range();
                AnalysisMode::Band(lo, hi)
            }
            EnvelopeBandPresetArg::LowMids => {
                let (lo, hi) = BandPreset::LowMids.frequency_range();
                AnalysisMode::Band(lo, hi)
            }
            EnvelopeBandPresetArg::HighMids => {
                let (lo, hi) = BandPreset::HighMids.frequency_range();
                AnalysisMode::Band(lo, hi)
            }
            EnvelopeBandPresetArg::Highs => {
                let (lo, hi) = BandPreset::Highs.frequency_range();
                AnalysisMode::Band(lo, hi)
            }
        }
    };

    let min_out = args.min_out.unwrap_or(0.0);
    let max_out = args.max_out.unwrap_or(1.0);
    let env_settings = EnvelopeSettings {
        mode,
        attack_ms: args.attack_ms.unwrap_or(10.0).max(0.0),
        release_ms: args.release_ms.unwrap_or(50.0).max(0.0),
        threshold: args.threshold.unwrap_or(0.0).clamp(0.0, 1.0),
        sensitivity: args.sensitivity.unwrap_or(1.0).max(0.01),
        invert: args.invert,
        min_out,
        max_out,
    };

    let curve = if args.peak_detector {
        let mut norm_settings = env_settings.clone();
        norm_settings.min_out = 0.0;
        norm_settings.max_out = 1.0;
        let base = compute_envelope(&samples, sample_rate, fps, num_frames, &norm_settings);
        let peak_cfg = PeakSettings {
            enabled: true,
            threshold: args.peak_threshold.unwrap_or(0.5).clamp(0.0, 1.0),
            min_distance_frames: args.peak_min_distance.unwrap_or(4).max(1),
            decay_frames: args.peak_decay_frames.unwrap_or(3).max(1),
        };
        detect_peaks(&base, &peak_cfg)
            .into_iter()
            .map(|v| min_out + v * (max_out - min_out))
            .collect()
    } else {
        compute_envelope(&samples, sample_rate, fps, num_frames, &env_settings)
    };

    let tol = args.simplify_tolerance.unwrap_or(0.01).max(0.0);
    let simplified: Vec<(usize, f32)> = if tol > 0.0 {
        simplify_keyframes(&curve, tol)
    } else {
        curve.into_iter().enumerate().collect()
    };
    let keyframes: Vec<(FrameIdx, f32, Interpolation)> = simplified
        .into_iter()
        .map(|(i, v)| (source_origin + i as FrameIdx, v, Interpolation::Linear))
        .collect();
    let count = keyframes.len();

    one_step(session, timeline, Some(CommandLabel::SetKeyframe), |s| {
        s.history.do_command(
            &mut s.project,
            Box::new(ApplyAudioKeyframes::new(
                timeline, track, id, target, keyframes,
            )),
        );
        Ok(json!({
            "clip_id": args.clip_id,
            "keyframes_written": count,
            "frames_analyzed": num_frames,
        }))
    })
}

pub(crate) fn rename_timeline(session: &mut Session, args: RenameTimelineArgs) -> ToolResult {
    let timeline = ids::timeline_id(&session.project, &args.timeline_id)?;
    let name = args.name.trim().to_string();
    if name.is_empty() {
        return fail("timeline name cannot be empty");
    }
    let pool_item = session
        .project
        .media_pool
        .iter()
        .find(|(_, item)| item.compound == Some(timeline))
        .map(|(id, _)| id);
    if let Some(media_id) = pool_item {
        session.history.do_command(
            &mut session.project,
            Box::new(RenameTimeline::new(media_id, name)),
        );
    } else {
        session.project.timelines[timeline].name = name;
    }
    Ok(ToolOutput::json(timeline_json(session, timeline)))
}

pub(crate) fn duplicate_timeline(
    session: &mut Session,
    args: DuplicateTimelineArgs,
) -> ToolResult {
    let timeline = ids::timeline_id(&session.project, &args.timeline_id)?;
    let mut copy = session.project.timelines[timeline].clone();
    copy.name = args
        .name
        .filter(|n| !n.trim().is_empty())
        .unwrap_or_else(|| format!("{} copy", copy.name));
    let mut add = AddEntities::new(CommandLabel::DuplicateTimeline);
    let (new_id, _) = add.timeline(&mut session.project, copy, None);
    session
        .history
        .do_command(&mut session.project, Box::new(add));
    Ok(ToolOutput::json(timeline_json(session, new_id)))
}

pub(crate) fn remove_media(session: &mut Session, args: RemoveMediaArgs) -> ToolResult {
    let media = ids::media_id(&session.project, &args.media_id)?;
    session
        .history
        .do_command(&mut session.project, Box::new(RemoveMedia::new(media)));
    Ok(ToolOutput::json(json!({
        "removed": args.media_id,
        "project": project_json(session),
    })))
}

pub(crate) fn create_folder(session: &mut Session, args: CreateFolderArgs) -> ToolResult {
    let name = args.name.trim().to_string();
    if name.is_empty() {
        return fail("folder name cannot be empty");
    }
    let parent = args
        .parent_folder_id
        .as_deref()
        .map(|id| ids::folder_id(&session.project, id))
        .transpose()?;
    let mut add = AddEntities::new(CommandLabel::NewFolder);
    let id = add.folder(&mut session.project, MediaFolder { name: name.clone(), parent });
    session
        .history
        .do_command(&mut session.project, Box::new(add));
    Ok(ToolOutput::json(json!({
        "id": key_to_string(id),
        "name": name,
        "parent": parent.map(key_to_string),
    })))
}

pub(crate) fn rename_folder(session: &mut Session, args: RenameFolderArgs) -> ToolResult {
    let folder = ids::folder_id(&session.project, &args.folder_id)?;
    let name = args.name.trim().to_string();
    if name.is_empty() {
        return fail("folder name cannot be empty");
    }
    session.history.do_command(
        &mut session.project,
        Box::new(RenameFolder::new(folder, name.clone())),
    );
    Ok(ToolOutput::json(json!({
        "id": args.folder_id,
        "name": name,
    })))
}

pub(crate) fn delete_folder(session: &mut Session, args: FolderIdArgs) -> ToolResult {
    let folder = ids::folder_id(&session.project, &args.folder_id)?;
    session
        .history
        .do_command(&mut session.project, Box::new(DeleteFolder::new(folder)));
    Ok(ToolOutput::json(json!({ "deleted": args.folder_id })))
}

pub(crate) fn move_to_folder(session: &mut Session, args: MoveToFolderArgs) -> ToolResult {
    let dest = args
        .folder_id
        .as_deref()
        .map(|id| ids::folder_id(&session.project, id))
        .transpose()?;
    let media: Vec<_> = args
        .media_ids
        .iter()
        .map(|id| ids::media_id(&session.project, id))
        .collect::<Result<_>>()?;
    let folders: Vec<_> = args
        .subfolder_ids
        .iter()
        .map(|id| ids::folder_id(&session.project, id))
        .collect::<Result<_>>()?;
    if media.is_empty() && folders.is_empty() {
        return fail("pass at least one media_id or subfolder_id");
    }
    let mark = session.history.begin_group();
    if !media.is_empty() {
        session.history.do_command(
            &mut session.project,
            Box::new(SetMediaFolder::new(media, dest)),
        );
    }
    for f in folders {
        session.history.do_command(
            &mut session.project,
            Box::new(MoveFolder::new(f, dest)),
        );
    }
    session.history.end_group_as(mark, CommandLabel::MoveToFolder);
    Ok(ToolOutput::json(json!({
        "folder_id": dest.map(key_to_string),
        "moved_media": args.media_ids.len(),
        "moved_folders": args.subfolder_ids.len(),
    })))
}

pub(crate) fn set_processing_precision(
    session: &mut Session,
    args: SetProcessingPrecisionArgs,
) -> ToolResult {
    let precision = match args.precision {
        PrecisionArg::Standard => ProcessingPrecision::Standard,
        PrecisionArg::High => ProcessingPrecision::High,
    };
    session.history.do_command(
        &mut session.project,
        Box::new(SetProcessingPrecision::new(precision)),
    );
    Ok(ToolOutput::json(json!({
        "precision": match precision {
            ProcessingPrecision::Standard => "standard",
            ProcessingPrecision::High => "high",
        },
    })))
}

pub(crate) fn export_otio(session: &Session, args: ExportOtioArgs) -> ToolResult {
    let timeline = ids::timeline_id(&session.project, &args.timeline_id)?;
    let path = Path::new(&args.path);
    core_export_otio(&session.project, timeline, path, None)
        .map_err(|e| ToolError(format!("OTIO export failed: {e}")))?;
    Ok(ToolOutput::json(json!({
        "timeline_id": args.timeline_id,
        "path": args.path,
    })))
}

#[cfg(test)]
#[path = "tests/extended_tools.rs"]
mod tests;
