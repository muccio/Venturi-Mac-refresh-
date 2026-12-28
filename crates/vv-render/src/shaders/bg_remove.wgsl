// Applies a compact 8-bit BEN3 alpha matte to a premultiplied source texture
// with real-time GPU threshold, softness, morphological choke, feathering,
// inversion, and optional solid-color background replacement.

struct BgRemoveUniforms {
    // x: threshold (0..1), y: softness (0.001..0.5), z: choke (-1..1), w: feather (0..16 px)
    matte_params: vec4<f32>,
    // x: invert (0/1), y: bg_mode (0=transparent, 1=solid), z: mask_inv_w, w: mask_inv_h
    flags_and_texel: vec4<f32>,
    // Straight RGBA in 0..1 for solid background replacement.
    bg_color: vec4<f32>,
};

@group(0) @binding(0) var src_tex: texture_2d<f32>;
@group(0) @binding(1) var mask_tex: texture_2d<f32>;
@group(0) @binding(2) var linear_sampler: sampler;
@group(0) @binding(3) var<uniform> u: BgRemoveUniforms;

struct VertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) vertex_index: u32) -> VertexOutput {
    let x = f32((vertex_index << 1u) & 2u);
    let y = f32(vertex_index & 2u);
    var out: VertexOutput;
    out.clip_position = vec4<f32>(x * 2.0 - 1.0, 1.0 - y * 2.0, 0.0, 1.0);
    out.uv = vec2<f32>(x, y);
    return out;
}

fn sample_mask_raw(uv: vec2<f32>) -> f32 {
    return textureSample(mask_tex, linear_sampler, clamp(uv, vec2<f32>(0.0), vec2<f32>(1.0))).r;
}

fn sample_mask_choked(uv: vec2<f32>, choke: f32, texel: vec2<f32>) -> f32 {
    let center = sample_mask_raw(uv);
    let mag = abs(choke);
    if (mag < 0.001) {
        return center;
    }
    let r = mag * 4.0;
    let d1 = vec2<f32>(r, 0.0) * texel;
    let d2 = vec2<f32>(0.0, r) * texel;
    let d3 = vec2<f32>(r * 0.7071, r * 0.7071) * texel;
    let d4 = vec2<f32>(r * 0.7071, -r * 0.7071) * texel;

    var acc = center;
    let s0 = sample_mask_raw(uv + d1);
    let s1 = sample_mask_raw(uv - d1);
    let s2 = sample_mask_raw(uv + d2);
    let s3 = sample_mask_raw(uv - d2);
    let s4 = sample_mask_raw(uv + d3);
    let s5 = sample_mask_raw(uv - d3);
    let s6 = sample_mask_raw(uv + d4);
    let s7 = sample_mask_raw(uv - d4);

    if (choke > 0.0) {
        // Positive choke erodes foreground edges to remove halo.
        acc = min(acc, min(min(s0, s1), min(s2, s3)));
        acc = min(acc, min(min(s4, s5), min(s6, s7)));
    } else {
        // Negative choke dilates foreground edges.
        acc = max(acc, max(max(s0, s1), max(s2, s3)));
        acc = max(acc, max(max(s4, s5), max(s6, s7)));
    }
    return mix(center, acc, clamp(mag * 1.5, 0.0, 1.0));
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    let threshold = u.matte_params.x;
    let softness = max(u.matte_params.y, 0.001);
    let choke = u.matte_params.z;
    let feather = u.matte_params.w;
    let invert = u.flags_and_texel.x > 0.5;
    let bg_mode_solid = u.flags_and_texel.y > 0.5;
    let texel = vec2<f32>(u.flags_and_texel.z, u.flags_and_texel.w);

    var alpha = sample_mask_choked(in.uv, choke, texel);
    if (feather > 0.05) {
        let r = feather;
        let dx = vec2<f32>(r, 0.0) * texel;
        let dy = vec2<f32>(0.0, r) * texel;
        let dd1 = vec2<f32>(r * 0.7071, r * 0.7071) * texel;
        let dd2 = vec2<f32>(r * 0.7071, -r * 0.7071) * texel;
        let sum = alpha * 4.0
            + (sample_mask_choked(in.uv + dx, choke, texel)
             + sample_mask_choked(in.uv - dx, choke, texel)
             + sample_mask_choked(in.uv + dy, choke, texel)
             + sample_mask_choked(in.uv - dy, choke, texel)) * 2.0
            + (sample_mask_choked(in.uv + dd1, choke, texel)
             + sample_mask_choked(in.uv - dd1, choke, texel)
             + sample_mask_choked(in.uv + dd2, choke, texel)
             + sample_mask_choked(in.uv - dd2, choke, texel));
        alpha = sum / 16.0;
    }

    let lo = clamp(threshold - softness, 0.0, 1.0);
    let hi = clamp(threshold + softness, 0.0, 1.0);
    if (hi > lo + 0.0001) {
        alpha = smoothstep(lo, hi, alpha);
    } else {
        alpha = select(0.0, 1.0, alpha >= threshold);
    }

    if (invert) {
        alpha = 1.0 - alpha;
    }

    let src = textureSample(src_tex, linear_sampler, in.uv);
    let fg_a = clamp(src.a * alpha, 0.0, 1.0);
    let fg_rgb = select(vec3<f32>(0.0), src.rgb / max(src.a, 0.0001), src.a > 0.0001);

    if (bg_mode_solid) {
        let bg_a = u.bg_color.a;
        let bg_premul = u.bg_color.rgb * bg_a;
        let fg_premul = fg_rgb * fg_a;
        let out_rgb = fg_premul + bg_premul * (1.0 - fg_a);
        let out_a = fg_a + bg_a * (1.0 - fg_a);
        return vec4<f32>(out_rgb, out_a);
    }

    return vec4<f32>(fg_rgb * fg_a, fg_a);
}
