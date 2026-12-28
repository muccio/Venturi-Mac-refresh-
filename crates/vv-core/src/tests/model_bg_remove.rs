use crate::model::{
    BackgroundRemovalParams, BgReplaceMode, ClipFilter, EffectStack, FilterKind, Interpolation,
    Rgba,
};
use crate::{KeyframeTarget, KeyframeValue};

#[test]
fn background_removal_filter_defaults_and_evaluates() {
    let filter = ClipFilter::new(FilterKind::BackgroundRemoval);
    assert_eq!(filter.kind, FilterKind::BackgroundRemoval);
    assert!(filter.kind.is_bg_remove());
    assert!(filter.bg_remove.is_some());

    let val = filter.value_at(42);
    let bg = val.bg_remove.expect("evaluated bg_remove");
    assert!((bg.threshold - 0.5).abs() < 1e-6);
    assert!((bg.softness - 0.12).abs() < 1e-6);
    assert!((bg.choke - 0.0).abs() < 1e-6);
    assert!((bg.feather - 1.0).abs() < 1e-6);
    assert!(!bg.invert);
    assert_eq!(bg.bg_mode, BgReplaceMode::SolidColor);
    assert!((bg.bg_color.g - 1.0).abs() < 1e-6);
    assert_eq!(bg.hypothesis, None);
    assert_eq!(bg.source_frame, 42);
}

#[test]
fn background_removal_filter_roundtrips_json() {
    let mut filter = ClipFilter::new(FilterKind::BackgroundRemoval);
    filter.bg_remove = Some(BackgroundRemovalParams {
        invert: true,
        bg_mode: BgReplaceMode::SolidColor,
        bg_color: Rgba {
            r: 0.1,
            g: 0.4,
            b: 0.8,
            a: 1.0,
        },
        hypothesis: Some(2),
        ..BackgroundRemovalParams::default()
    });
    let json = serde_json::to_string(&filter).unwrap();
    let decoded: ClipFilter = serde_json::from_str(&json).unwrap();
    assert_eq!(decoded, filter);
}

#[test]
fn background_removal_params_support_keyframes() {
    let mut effects = EffectStack::default();
    effects
        .filters
        .push(ClipFilter::new(FilterKind::BackgroundRemoval));
    let target = KeyframeTarget::FilterParam(FilterKind::BackgroundRemoval, 0);
    let value = KeyframeValue::FilterParam(FilterKind::BackgroundRemoval, 0, 0.8);
    assert_eq!(value.target(), target);
    let track = crate::command::target_track_mut(&mut effects, target).unwrap();
    track.upsert(10, 0.8, Interpolation::Linear);
    let evaluated = effects.filters[0].value_at(10).bg_remove.unwrap();
    assert!((evaluated.threshold - 0.8).abs() < 1e-5);
}
