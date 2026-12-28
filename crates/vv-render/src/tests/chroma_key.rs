use vv_core::{
    BackgroundRemovalValue, BgReplaceMode, ChromaKeyValue, FilterKind, FilterValue, Rgba,
    Transform,
};

use crate::bg_remove::BgMask;
use crate::{Compositor, Layer, LayerContent, OutputFrame};

fn upload_rgba_texture(
    compositor: &Compositor,
    width: u32,
    height: u32,
    rgba: &[u8],
) -> wgpu::Texture {
    let texture = compositor.device().create_texture(&wgpu::TextureDescriptor {
        label: Some("chroma_key test src"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    // Row stride must be 256-byte aligned for wgpu write_texture.
    let align = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT as usize;
    let raw_bpr = width as usize * 4;
    let padded_bpr = raw_bpr.div_ceil(align) * align;
    let mut padded = vec![0u8; padded_bpr * height as usize];
    for y in 0..height as usize {
        let src = &rgba[y * raw_bpr..(y + 1) * raw_bpr];
        padded[y * padded_bpr..y * padded_bpr + raw_bpr].copy_from_slice(src);
    }
    compositor.queue().write_texture(
        wgpu::TexelCopyTextureInfo {
            texture: &texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        &padded,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(padded_bpr as u32),
            rows_per_image: Some(height),
        },
        wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
    );
    texture
}

#[test]
fn chroma_key_makes_green_transparent_and_reveals_lower_track() {
    let compositor = Compositor::new_headless();

    // Top texture: left half solid red foreground, right half pure green screen.
    let mut src = vec![0u8; 32 * 32 * 4];
    for y in 0..32 {
        for x in 0..32 {
            let idx = (y * 32 + x) * 4;
            if x < 16 {
                src[idx..idx + 4].copy_from_slice(&[255, 0, 0, 255]);
            } else {
                src[idx..idx + 4].copy_from_slice(&[0, 255, 0, 255]);
            }
        }
    }
    let src_tex = upload_rgba_texture(&compositor, 32, 32, &src);

    let mut filter = FilterValue::new(FilterKind::ChromaKey);
    filter.chroma_key = Some(ChromaKeyValue {
        key_color: Rgba {
            r: 0.0,
            g: 1.0,
            b: 0.0,
            a: 1.0,
        },
        similarity: 0.35,
        smoothness: 0.10,
        spill: 0.50,
        choke: 0.0,
        invert: false,
    });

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
        LayerContent::Texture {
            texture: &src_tex,
            source_size: (32, 32),
        },
        Transform::default(),
    );
    top.filters = &filters;

    let pixels = compositor.render_layers(&[bottom, top], OutputFrame::exact(32, 32));
    // Left half stays red foreground.
    let left = (16 * 32 + 6) * 4;
    assert!(pixels[left] > 230, "expected red foreground, got {:?}", &pixels[left..left + 4]);
    assert!(pixels[left + 2] < 25);

    // Right half green screen becomes transparent, revealing blue lower layer.
    let right = (16 * 32 + 26) * 4;
    assert!(pixels[right] < 25, "expected blue lower layer, got {:?}", &pixels[right..right + 4]);
    assert!(pixels[right + 1] < 25);
    assert!(pixels[right + 2] > 230);
}

#[test]
fn chroma_key_invert_keeps_only_keyed_color() {
    let compositor = Compositor::new_headless();

    let mut src = vec![0u8; 32 * 32 * 4];
    for y in 0..32 {
        for x in 0..32 {
            let idx = (y * 32 + x) * 4;
            if x < 16 {
                src[idx..idx + 4].copy_from_slice(&[255, 0, 0, 255]);
            } else {
                src[idx..idx + 4].copy_from_slice(&[0, 255, 0, 255]);
            }
        }
    }
    let src_tex = upload_rgba_texture(&compositor, 32, 32, &src);

    let mut filter = FilterValue::new(FilterKind::ChromaKey);
    filter.chroma_key = Some(ChromaKeyValue {
        key_color: Rgba {
            r: 0.0,
            g: 1.0,
            b: 0.0,
            a: 1.0,
        },
        similarity: 0.35,
        smoothness: 0.10,
        spill: 0.50,
        choke: 0.0,
        invert: true,
    });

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
        LayerContent::Texture {
            texture: &src_tex,
            source_size: (32, 32),
        },
        Transform::default(),
    );
    top.filters = &filters;

    let pixels = compositor.render_layers(&[bottom, top], OutputFrame::exact(32, 32));
    // Inverted: left red area becomes transparent -> reveals blue bottom.
    let left = (16 * 32 + 6) * 4;
    assert!(pixels[left + 2] > 230, "expected blue on left, got {:?}", &pixels[left..left + 4]);
    // Inverted: right green area remains opaque green.
    let right = (16 * 32 + 26) * 4;
    assert!(pixels[right + 1] > 230, "expected green on right, got {:?}", &pixels[right..right + 4]);
}

#[test]
fn chroma_key_spill_suppression_reduces_green_cast() {
    let compositor = Compositor::new_headless();

    // Mild green-tinted grey pixel (opaque foreground with green bounce light).
    let tint = [130u8, 175u8, 130u8, 255u8];
    let mut src = vec![0u8; 16 * 16 * 4];
    for px in src.chunks_exact_mut(4) {
        px.copy_from_slice(&tint);
    }
    let src_tex = upload_rgba_texture(&compositor, 16, 16, &src);

    let mut filter = FilterValue::new(FilterKind::ChromaKey);
    filter.chroma_key = Some(ChromaKeyValue {
        key_color: Rgba {
            r: 0.0,
            g: 1.0,
            b: 0.0,
            a: 1.0,
        },
        similarity: 0.10,
        smoothness: 0.05,
        spill: 1.0,
        choke: 0.0,
        invert: false,
    });
    let filters = [filter];
    let mut top = Layer::new(
        LayerContent::Texture {
            texture: &src_tex,
            source_size: (16, 16),
        },
        Transform::default(),
    );
    top.filters = &filters;

    let pixels = compositor.render_layers(&[top], OutputFrame::exact(16, 16));
    let p = (8 * 16 + 8) * 4;
    let green_excess = pixels[p + 1] as i32 - pixels[p] as i32;
    assert!(
        green_excess.abs() < 12,
        "expected green spill neutralized, got {:?}",
        &pixels[p..p + 4]
    );
}

#[test]
fn chroma_key_chains_after_background_removal_green_fill() {
    let compositor = Compositor::new_headless();

    let mut mask_data = vec![0u8; 16 * 16];
    for y in 0..16 {
        for x in 0..8 {
            mask_data[y * 16 + x] = 255;
        }
    }

    let mut bg = FilterValue::new(FilterKind::BackgroundRemoval);
    bg.bg_remove = Some(BackgroundRemovalValue {
        threshold: 0.5,
        softness: 0.05,
        choke: 0.0,
        feather: 0.0,
        invert: false,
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

    let mut ck = FilterValue::new(FilterKind::ChromaKey);
    ck.chroma_key = Some(ChromaKeyValue {
        key_color: Rgba {
            r: 0.0,
            g: 1.0,
            b: 0.0,
            a: 1.0,
        },
        similarity: 0.35,
        smoothness: 0.10,
        spill: 0.5,
        choke: 0.0,
        invert: false,
    });

    let bottom = Layer::new(
        LayerContent::Solid(Rgba {
            r: 0.0,
            g: 0.0,
            b: 1.0,
            a: 1.0,
        }),
        Transform::default(),
    );
    let filters = [bg, ck];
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
    let left = (16 * 32 + 4) * 4;
    assert!(pixels[left] > 230, "expected red foreground, got {:?}", &pixels[left..left + 4]);
    let right = (16 * 32 + 28) * 4;
    assert!(pixels[right + 2] > 230, "expected blue lower layer through keyed green, got {:?}", &pixels[right..right + 4]);
}
