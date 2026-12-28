use crate::model::{ChromaKeyParams, ClipFilter, EffectStack, FilterKind, Interpolation, Rgba};
use crate::{KeyframeTarget, KeyframeValue};

#[test]
fn chroma_key_filter_defaults_and_evaluates() {
    let filter = ClipFilter::new(FilterKind::ChromaKey);
    assert_eq!(filter.kind, FilterKind::ChromaKey);
    assert!(filter.kind.is_chroma_key());
    assert!(filter.chroma_key.is_some());

    let val = filter.value_at(15);
    let ck = val.chroma_key.expect("evaluated chroma_key");
    assert!((ck.key_color.r - 0.0).abs() < 1e-6);
    assert!((ck.key_color.g - 1.0).abs() < 1e-6);
    assert!((ck.key_color.b - 0.0).abs() < 1e-6);
    assert!((ck.similarity - 0.35).abs() < 1e-6);
    assert!((ck.smoothness - 0.10).abs() < 1e-6);
    assert!((ck.spill - 0.50).abs() < 1e-6);
    assert!((ck.choke - 0.0).abs() < 1e-6);
    assert!(!ck.invert);
}

#[test]
fn chroma_key_filter_roundtrips_json() {
    let mut filter = ClipFilter::new(FilterKind::ChromaKey);
    filter.chroma_key = Some(ChromaKeyParams {
        key_color: Rgba {
            r: 0.0,
            g: 0.28,
            b: 0.73,
            a: 1.0,
        },
        invert: true,
        ..ChromaKeyParams::default()
    });
    let json = serde_json::to_string(&filter).unwrap();
    let decoded: ClipFilter = serde_json::from_str(&json).unwrap();
    assert_eq!(decoded, filter);
}

#[test]
fn chroma_key_params_support_keyframes() {
    let mut effects = EffectStack::default();
    effects.filters.push(ClipFilter::new(FilterKind::ChromaKey));
    let target = KeyframeTarget::FilterParam(FilterKind::ChromaKey, 0);
    let value = KeyframeValue::FilterParam(FilterKind::ChromaKey, 0, 0.55);
    assert_eq!(value.target(), target);
    let track = crate::command::target_track_mut(&mut effects, target).unwrap();
    track.upsert(20, 0.55, Interpolation::Linear);
    let evaluated = effects.filters[0].value_at(20).chroma_key.unwrap();
    assert!((evaluated.similarity - 0.55).abs() < 1e-5);
}
