use crate::model::BEN3_INPUT_SIZE;

const IMAGENET_MEAN: [f32; 3] = [0.485, 0.456, 0.406];
const IMAGENET_STD: [f32; 3] = [0.229, 0.224, 0.225];

/// Compact single-channel 8-bit alpha mask (`R8Unorm`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AlphaMask {
    pub width: u32,
    pub height: u32,
    pub data: Vec<u8>,
}

impl AlphaMask {
    pub fn byte_len(&self) -> usize {
        self.data.len()
    }
}

/// Source frame borrowed directly from the decoder or compositor without extra
/// intermediate RGBA allocations.
#[derive(Debug, Clone)]
pub enum SourcePixels {
    Yuv420 {
        width: u32,
        height: u32,
        y: Vec<u8>,
        y_stride: usize,
        u: Vec<u8>,
        u_stride: usize,
        v: Vec<u8>,
        v_stride: usize,
    },
    Nv12 {
        width: u32,
        height: u32,
        y: Vec<u8>,
        y_stride: usize,
        uv: Vec<u8>,
        uv_stride: usize,
    },
    Rgba {
        width: u32,
        height: u32,
        data: Vec<u8>,
    },
}

impl SourcePixels {
    pub fn dimensions(&self) -> (u32, u32) {
        match self {
            Self::Yuv420 { width, height, .. }
            | Self::Nv12 { width, height, .. }
            | Self::Rgba { width, height, .. } => (*width, *height),
        }
    }

    /// Resizes and converts directly into a reused planar NCHW `[3, 1024, 1024]`
    /// float32 buffer, avoiding any intermediate full-res RGB buffer.
    pub fn write_ben3_nchw(&self, imagenet_norm: bool, dst: &mut [f32]) {
        let size = BEN3_INPUT_SIZE as usize;
        assert!(dst.len() >= 3 * size * size);
        match self {
            Self::Yuv420 {
                width,
                height,
                y,
                y_stride,
                u,
                u_stride,
                v,
                v_stride,
            } => yuv420_to_ben3_nchw(
                y,
                *y_stride,
                u,
                *u_stride,
                v,
                *v_stride,
                *width,
                *height,
                imagenet_norm,
                dst,
            ),
            Self::Nv12 {
                width,
                height,
                y,
                y_stride,
                uv,
                uv_stride,
            } => nv12_to_ben3_nchw(
                y,
                *y_stride,
                uv,
                *uv_stride,
                *width,
                *height,
                imagenet_norm,
                dst,
            ),
            Self::Rgba {
                width,
                height,
                data,
            } => rgba_to_ben3_nchw(data, *width, *height, imagenet_norm, dst),
        }
    }
}

/// Converts a BT.709 limited-range YUV420p frame directly into a 1024x1024
/// planar NCHW f32 tensor with bilinear resampling.
pub fn yuv420_to_ben3_nchw(
    y_plane: &[u8],
    y_stride: usize,
    u_plane: &[u8],
    u_stride: usize,
    v_plane: &[u8],
    v_stride: usize,
    src_w: u32,
    src_h: u32,
    imagenet_norm: bool,
    dst: &mut [f32],
) {
    let dst_size = BEN3_INPUT_SIZE as usize;
    let plane_len = dst_size * dst_size;
    if src_w == 0 || src_h == 0 {
        dst[..3 * plane_len].fill(0.0);
        return;
    }
    let (r_out, rest) = dst[..3 * plane_len].split_at_mut(plane_len);
    let (g_out, b_out) = rest.split_at_mut(plane_len);

    let sw = src_w as usize;
    let sh = src_h as usize;
    let cw = sw.div_ceil(2);
    let ch = sh.div_ceil(2);
    let scale_x = sw as f32 / dst_size as f32;
    let scale_y = sh as f32 / dst_size as f32;

    let (mean_r, mean_g, mean_b) = if imagenet_norm {
        (IMAGENET_MEAN[0], IMAGENET_MEAN[1], IMAGENET_MEAN[2])
    } else {
        (0.0, 0.0, 0.0)
    };
    let (inv_std_r, inv_std_g, inv_std_b) = if imagenet_norm {
        (
            1.0 / IMAGENET_STD[0],
            1.0 / IMAGENET_STD[1],
            1.0 / IMAGENET_STD[2],
        )
    } else {
        (1.0, 1.0, 1.0)
    };

    for dy in 0..dst_size {
        let sy_f = ((dy as f32 + 0.5) * scale_y - 0.5).clamp(0.0, (sh - 1) as f32);
        let y0 = sy_f as usize;
        let y1 = (y0 + 1).min(sh - 1);
        let fy = sy_f - y0 as f32;
        let cy = (y0 / 2).min(ch.saturating_sub(1));

        let y_row0 = &y_plane[y0 * y_stride..];
        let y_row1 = &y_plane[y1 * y_stride..];
        let u_row = &u_plane[cy * u_stride..];
        let v_row = &v_plane[cy * v_stride..];
        let out_row = dy * dst_size;

        for dx in 0..dst_size {
            let sx_f = ((dx as f32 + 0.5) * scale_x - 0.5).clamp(0.0, (sw - 1) as f32);
            let x0 = sx_f as usize;
            let x1 = (x0 + 1).min(sw - 1);
            let fx = sx_f - x0 as f32;
            let cx = (x0 / 2).min(cw.saturating_sub(1));

            let y00 = y_row0[x0] as f32;
            let y10 = y_row0[x1] as f32;
            let y01 = y_row1[x0] as f32;
            let y11 = y_row1[x1] as f32;
            let y_top = y00 + (y10 - y00) * fx;
            let y_bot = y01 + (y11 - y01) * fx;
            let y_val = (y_top + (y_bot - y_top) * fy - 16.0) * (1.0 / 219.0);

            let cb = (u_row[cx] as f32 - 128.0) * (1.0 / 224.0);
            let cr = (v_row[cx] as f32 - 128.0) * (1.0 / 224.0);

            // BT.709 matrix.
            let r = (y_val + 1.5748 * cr).clamp(0.0, 1.0);
            let g = (y_val - 0.187324 * cb - 0.468124 * cr).clamp(0.0, 1.0);
            let b = (y_val + 1.8556 * cb).clamp(0.0, 1.0);

            let idx = out_row + dx;
            r_out[idx] = (r - mean_r) * inv_std_r;
            g_out[idx] = (g - mean_g) * inv_std_g;
            b_out[idx] = (b - mean_b) * inv_std_b;
        }
    }
}

/// Converts a BT.709 limited-range NV12 (interleaved UV) frame directly into a
/// 1024x1024 planar NCHW f32 tensor with bilinear resampling.
pub fn nv12_to_ben3_nchw(
    y_plane: &[u8],
    y_stride: usize,
    uv_plane: &[u8],
    uv_stride: usize,
    src_w: u32,
    src_h: u32,
    imagenet_norm: bool,
    dst: &mut [f32],
) {
    let dst_size = BEN3_INPUT_SIZE as usize;
    let plane_len = dst_size * dst_size;
    if src_w == 0 || src_h == 0 {
        dst[..3 * plane_len].fill(0.0);
        return;
    }
    let (r_out, rest) = dst[..3 * plane_len].split_at_mut(plane_len);
    let (g_out, b_out) = rest.split_at_mut(plane_len);

    let sw = src_w as usize;
    let sh = src_h as usize;
    let cw = sw.div_ceil(2);
    let ch = sh.div_ceil(2);
    let scale_x = sw as f32 / dst_size as f32;
    let scale_y = sh as f32 / dst_size as f32;

    let (mean_r, mean_g, mean_b) = if imagenet_norm {
        (IMAGENET_MEAN[0], IMAGENET_MEAN[1], IMAGENET_MEAN[2])
    } else {
        (0.0, 0.0, 0.0)
    };
    let (inv_std_r, inv_std_g, inv_std_b) = if imagenet_norm {
        (
            1.0 / IMAGENET_STD[0],
            1.0 / IMAGENET_STD[1],
            1.0 / IMAGENET_STD[2],
        )
    } else {
        (1.0, 1.0, 1.0)
    };

    for dy in 0..dst_size {
        let sy_f = ((dy as f32 + 0.5) * scale_y - 0.5).clamp(0.0, (sh - 1) as f32);
        let y0 = sy_f as usize;
        let y1 = (y0 + 1).min(sh - 1);
        let fy = sy_f - y0 as f32;
        let cy = (y0 / 2).min(ch.saturating_sub(1));

        let y_row0 = &y_plane[y0 * y_stride..];
        let y_row1 = &y_plane[y1 * y_stride..];
        let uv_row = &uv_plane[cy * uv_stride..];
        let out_row = dy * dst_size;

        for dx in 0..dst_size {
            let sx_f = ((dx as f32 + 0.5) * scale_x - 0.5).clamp(0.0, (sw - 1) as f32);
            let x0 = sx_f as usize;
            let x1 = (x0 + 1).min(sw - 1);
            let fx = sx_f - x0 as f32;
            let cx = (x0 / 2).min(cw.saturating_sub(1));

            let y00 = y_row0[x0] as f32;
            let y10 = y_row0[x1] as f32;
            let y01 = y_row1[x0] as f32;
            let y11 = y_row1[x1] as f32;
            let y_top = y00 + (y10 - y00) * fx;
            let y_bot = y01 + (y11 - y01) * fx;
            let y_val = (y_top + (y_bot - y_top) * fy - 16.0) * (1.0 / 219.0);

            let cb = (uv_row[cx * 2] as f32 - 128.0) * (1.0 / 224.0);
            let cr = (uv_row[cx * 2 + 1] as f32 - 128.0) * (1.0 / 224.0);

            let r = (y_val + 1.5748 * cr).clamp(0.0, 1.0);
            let g = (y_val - 0.187324 * cb - 0.468124 * cr).clamp(0.0, 1.0);
            let b = (y_val + 1.8556 * cb).clamp(0.0, 1.0);

            let idx = out_row + dx;
            r_out[idx] = (r - mean_r) * inv_std_r;
            g_out[idx] = (g - mean_g) * inv_std_g;
            b_out[idx] = (b - mean_b) * inv_std_b;
        }
    }
}

/// Converts an RGBA8 frame directly into a 1024x1024 planar NCHW f32 tensor.
pub fn rgba_to_ben3_nchw(
    rgba: &[u8],
    src_w: u32,
    src_h: u32,
    imagenet_norm: bool,
    dst: &mut [f32],
) {
    let dst_size = BEN3_INPUT_SIZE as usize;
    let plane_len = dst_size * dst_size;
    if src_w == 0 || src_h == 0 || rgba.len() < (src_w as usize * src_h as usize * 4) {
        dst[..3 * plane_len].fill(0.0);
        return;
    }
    let (r_out, rest) = dst[..3 * plane_len].split_at_mut(plane_len);
    let (g_out, b_out) = rest.split_at_mut(plane_len);

    let sw = src_w as usize;
    let sh = src_h as usize;
    let scale_x = sw as f32 / dst_size as f32;
    let scale_y = sh as f32 / dst_size as f32;

    let (mean_r, mean_g, mean_b) = if imagenet_norm {
        (IMAGENET_MEAN[0], IMAGENET_MEAN[1], IMAGENET_MEAN[2])
    } else {
        (0.0, 0.0, 0.0)
    };
    let (inv_std_r, inv_std_g, inv_std_b) = if imagenet_norm {
        (
            1.0 / IMAGENET_STD[0],
            1.0 / IMAGENET_STD[1],
            1.0 / IMAGENET_STD[2],
        )
    } else {
        (1.0, 1.0, 1.0)
    };

    for dy in 0..dst_size {
        let sy_f = ((dy as f32 + 0.5) * scale_y - 0.5).clamp(0.0, (sh - 1) as f32);
        let y0 = sy_f as usize;
        let y1 = (y0 + 1).min(sh - 1);
        let fy = sy_f - y0 as f32;
        let row0 = y0 * sw * 4;
        let row1 = y1 * sw * 4;
        let out_row = dy * dst_size;

        for dx in 0..dst_size {
            let sx_f = ((dx as f32 + 0.5) * scale_x - 0.5).clamp(0.0, (sw - 1) as f32);
            let x0 = sx_f as usize;
            let x1 = (x0 + 1).min(sw - 1);
            let fx = sx_f - x0 as f32;

            let p00 = row0 + x0 * 4;
            let p10 = row0 + x1 * 4;
            let p01 = row1 + x0 * 4;
            let p11 = row1 + x1 * 4;

            let bilerp = |c: usize| -> f32 {
                let top = rgba[p00 + c] as f32 + (rgba[p10 + c] as f32 - rgba[p00 + c] as f32) * fx;
                let bot = rgba[p01 + c] as f32 + (rgba[p11 + c] as f32 - rgba[p01 + c] as f32) * fx;
                (top + (bot - top) * fy) * (1.0 / 255.0)
            };

            let idx = out_row + dx;
            r_out[idx] = (bilerp(0) - mean_r) * inv_std_r;
            g_out[idx] = (bilerp(1) - mean_g) * inv_std_g;
            b_out[idx] = (bilerp(2) - mean_b) * inv_std_b;
        }
    }
}

/// Selects the winning hypothesis index from BEN3's 3-element ranking logits.
pub fn select_hypothesis_index(scores: &[f32], override_idx: Option<u8>, num_masks: usize) -> usize {
    if num_masks <= 1 {
        return 0;
    }
    if let Some(idx) = override_idx
        && (idx as usize) < num_masks
    {
        return idx as usize;
    }
    scores
        .iter()
        .take(num_masks)
        .enumerate()
        .max_by(|(_, a), (_, b)| a.total_cmp(b))
        .map(|(i, _)| i)
        .unwrap_or(0)
}

/// Quantizes a `[src_size, src_size]` float32 alpha matte in `[0, 1]` to a
/// compact `R8Unorm` `AlphaMask`, optionally downsampling to `target_size`
/// (e.g. 512x512 = 256 KiB vs 1024x1024 = 1 MiB) to keep RAM usage minimal.
pub fn quantize_alpha_mask(mask_f32: &[f32], src_size: u32, target_size: u32) -> AlphaMask {
    let s = src_size as usize;
    let t = target_size.clamp(64, src_size) as usize;
    if t == s {
        let data = mask_f32[..s * s]
            .iter()
            .map(|&v| (v.clamp(0.0, 1.0) * 255.0).round() as u8)
            .collect();
        return AlphaMask {
            width: src_size,
            height: src_size,
            data,
        };
    }

    let mut data = Vec::with_capacity(t * t);
    let scale = s as f32 / t as f32;
    for dy in 0..t {
        let sy = ((dy as f32 + 0.5) * scale - 0.5).clamp(0.0, (s - 1) as f32);
        let y0 = sy as usize;
        let y1 = (y0 + 1).min(s - 1);
        let fy = sy - y0 as f32;
        for dx in 0..t {
            let sx = ((dx as f32 + 0.5) * scale - 0.5).clamp(0.0, (s - 1) as f32);
            let x0 = sx as usize;
            let x1 = (x0 + 1).min(s - 1);
            let fx = sx - x0 as f32;
            let m00 = mask_f32[y0 * s + x0];
            let m10 = mask_f32[y0 * s + x1];
            let m01 = mask_f32[y1 * s + x0];
            let m11 = mask_f32[y1 * s + x1];
            let top = m00 + (m10 - m00) * fx;
            let bot = m01 + (m11 - m01) * fx;
            let val = (top + (bot - top) * fy).clamp(0.0, 1.0);
            data.push((val * 255.0).round() as u8);
        }
    }

    AlphaMask {
        width: t as u32,
        height: t as u32,
        data,
    }
}

/// Bilinearly resizes an 8-bit square alpha mask down to `target_size` so
/// full-resolution (1024px) masks loaded from disk can fit cheaply in the
/// bounded preview RAM cache (e.g. 512px = 256 KiB).
pub fn resize_u8_mask(mask: &AlphaMask, target_size: u32) -> AlphaMask {
    let target = target_size.clamp(64, mask.width.max(64));
    if mask.width == target && mask.height == target {
        return mask.clone();
    }
    let sw = mask.width as usize;
    let sh = mask.height as usize;
    let t = target as usize;
    let mut data = Vec::with_capacity(t * t);
    let scale_x = sw as f32 / t as f32;
    let scale_y = sh as f32 / t as f32;
    for dy in 0..t {
        let sy = ((dy as f32 + 0.5) * scale_y - 0.5).clamp(0.0, (sh - 1) as f32);
        let y0 = sy as usize;
        let y1 = (y0 + 1).min(sh - 1);
        let fy = sy - y0 as f32;
        for dx in 0..t {
            let sx = ((dx as f32 + 0.5) * scale_x - 0.5).clamp(0.0, (sw - 1) as f32);
            let x0 = sx as usize;
            let x1 = (x0 + 1).min(sw - 1);
            let fx = sx - x0 as f32;
            let m00 = mask.data[y0 * sw + x0] as f32;
            let m10 = mask.data[y0 * sw + x1] as f32;
            let m01 = mask.data[y1 * sw + x0] as f32;
            let m11 = mask.data[y1 * sw + x1] as f32;
            let top = m00 + (m10 - m00) * fx;
            let bot = m01 + (m11 - m01) * fx;
            data.push((top + (bot - top) * fy).round().clamp(0.0, 255.0) as u8);
        }
    }
    AlphaMask {
        width: target,
        height: target,
        data,
    }
}
