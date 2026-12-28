use vv_core::{
    BackgroundRemovalValue, BgReplaceMode, FilterKind, FilterValue, Rgba, Transform,
};

use crate::bg_remove::BgMask;
use crate::{Compositor, Layer, LayerContent, OutputFrame};

#[test]
fn bg_remove_cuts_out_background_and_reveals_lower_track() {
    let compositor = Compositor::new_headless();

    // Left half of the 16x16 mask is foreground (255), right half is background (0).
    let mut mask_data = vec![0u8; 16 * 16];
    for y in 0..16 {
        for x in 0..8 {
            mask_data[y * 16 + x] = 255;
        }
    }

    let mut filter = FilterValue::new(FilterKind::BackgroundRemoval);
    filter.bg_remove = Some(BackgroundRemovalValue {
        threshold: 0.5,
        softness: 0.05,
        choke: 0.0,
        feather: 0.0,
        invert: false,
        bg_mode: BgReplaceMode::Transparent,
        bg_color: Rgba::BLACK,
        hypothesis: None,
        source_frame: 0,
    });

    // Bottom layer: solid blue. Top layer: solid red cut by left-half mask.
    let bottom = Layer::new(
        LayerContent::Solid(Rgba {
            r: 0.0,
            g: 0.0,
            b: 1.0,
            a: 1.0,
        }),
        Transform::default(),
    );
    let filters = [filter];
    let mut top = Layer::new(
        LayerContent::Solid(Rgba {
            r: 1.0,
            g: 0.0,
            b: 0.0,
            a: 1.0,
        }),
        Transform::default(),
    );
    top.filters = &filters;
    top.bg_mask = Some(BgMask {
        width: 16,
        height: 16,
        data: &mask_data,
    });

    let pixels = compositor.render_layers(&[bottom, top], OutputFrame::exact(32, 32));
    // Left side (x=4, y=16): foreground red.
    let left_idx = (16 * 32 + 4) * 4;
    assert!(pixels[left_idx] > 230, "expected red foreground, got {:?}", &pixels[left_idx..left_idx + 4]);
    assert!(pixels[left_idx + 2] < 25);

    // Right side (x=28, y=16): transparent cut-out reveals blue lower layer.
    let right_idx = (16 * 32 + 28) * 4;
    assert!(pixels[right_idx] < 25, "expected blue background, got {:?}", &pixels[right_idx..right_idx + 4]);
    assert!(pixels[right_idx + 2] > 230);
}

#[test]
fn bg_remove_solid_color_replacement_and_invert() {
    let compositor = Compositor::new_headless();

    let mut mask_data = vec![0u8; 16 * 16];
    for y in 0..16 {
        for x in 0..8 {
            mask_data[y * 16 + x] = 255;
        }
    }

    let mut filter = FilterValue::new(FilterKind::BackgroundRemoval);
    filter.bg_remove = Some(BackgroundRemovalValue {
        threshold: 0.5,
        softness: 0.05,
        choke: 0.0,
        feather: 0.0,
        invert: true,
        bg_mode: BgReplaceMode::SolidColor,
        bg_color: Rgba {
            r: 0.0,
            g: 1.0,
            b: 0.0,
            a: 1.0,
        },
        hypothesis: None,
        source_frame: 0,
    });

    let filters = [filter];
    let mut layer = Layer::new(
        LayerContent::Solid(Rgba {
            r: 1.0,
            g: 0.0,
            b: 0.0,
            a: 1.0,
        }),
        Transform::default(),
    );
    layer.filters = &filters;
    layer.bg_mask = Some(BgMask {
        width: 16,
        height: 16,
        data: &mask_data,
    });

    let pixels = compositor.render_layers(&[layer], OutputFrame::exact(32, 32));
    // Inverted: left side (mask=255 -> inverted=0) gets solid green replacement.
    let left_idx = (16 * 32 + 4) * 4;
    assert!(pixels[left_idx + 1] > 230, "expected green replacement on left, got {:?}", &pixels[left_idx..left_idx + 4]);
    // Right side (mask=0 -> inverted=1) keeps red source.
    let right_idx = (16 * 32 + 28) * 4;
    assert!(pixels[right_idx] > 230, "expected red source on right, got {:?}", &pixels[right_idx..right_idx + 4]);
}
