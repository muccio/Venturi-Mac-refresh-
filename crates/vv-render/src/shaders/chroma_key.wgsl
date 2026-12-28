// GPU YCbCr chroma key pass with adaptive luma weighting, key-axis spill
// suppression, morphological edge choke, and matte inversion.
// Input and output are premultiplied display-referred RGBA.

struct ChromaKeyUniforms {
    // Straight RGB of the key color in 0..1 (w unused).
    key_color: vec4<f32>,
    // x: similarity (0..1), y: smoothness (0.001..0.5), z: spill (0..1), w: choke (-1..1)
    params: vec4<f32>,
    // x: invert (0/1), y: unused, z: inv_width, w: inv_height
    flags_and_texel: vec4<f32>,
};

@group(0) @binding(0) var src_tex: texture_2d<f32>;
@group(0) @binding(1) var linear_sampler: sampler;
@group(0) @binding(2) var<uniform> u: ChromaKeyUniforms;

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

// BT.709 RGB -> (Y, Cb, Cr) with Y in [0, 1] and Cb, Cr in [-0.5, 0.5].
fn rgb_to_ycbcr(rgb: vec3<f32>) -> vec3<f32> {
    let y = dot(rgb, vec3<f32>(0.2126, 0.7152, 0.0722));
    let cb = (rgb.b - y) / 1.8556;
    let cr = (rgb.r - y) / 1.5748;
    return vec3<f32>(y, cb, cr);
}

// BT.709 (Y, Cb, Cr) -> RGB.
fn ycbcr_to_rgb(ycc: vec3<f32>) -> vec3<f32> {
    let y = ycc.x;
    let cb = ycc.y;
    let cr = ycc.z;
    let r = y + 1.5748 * cr;
    let b = y + 1.8556 * cb;
    let g = (y - 0.2126 * r - 0.0722 * b) / 0.7152;
    return clamp(vec3<f32>(r, g, b), vec3<f32>(0.0), vec3<f32>(1.0));
}

fn unpremul(c: vec4<f32>) -> vec3<f32> {
    return select(vec3<f32>(0.0), c.rgb / max(c.a, 0.0001), c.a > 0.0001);
}

fn eval_alpha_at(uv: vec2<f32>, key_ycc: vec3<f32>, luma_w: f32, sim: f32, smooth_w: f32) -> f32 {
    let s = textureSample(src_tex, linear_sampler, clamp(uv, vec2<f32>(0.0), vec2<f32>(1.0)));
    if (s.a <= 0.0001) {
        return 0.0;
    }
    let ycc = rgb_to_ycbcr(unpremul(s));
    let d_chroma = length(ycc.yz - key_ycc.yz);
    let d_luma = abs(ycc.x - key_ycc.x);
    let dist = d_chroma + luma_w * d_luma;
    return smoothstep(sim, sim + smooth_w, dist);
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    let sim = clamp(u.params.x, 0.0, 1.0);
    let smooth_w = max(u.params.y, 0.001);
    let spill = clamp(u.params.z, 0.0, 1.0);
    let choke = clamp(u.params.w, -1.0, 1.0);
    let invert = u.flags_and_texel.x > 0.5;
    let texel = vec2<f32>(u.flags_and_texel.z, u.flags_and_texel.w);

    let key_ycc = rgb_to_ycbcr(clamp(u.key_color.rgb, vec3<f32>(0.0), vec3<f32>(1.0)));
    let key_sat = length(key_ycc.yz);
    // Chromatic keys (green/blue) tolerate uneven lighting; achromatic keys
    // (black/white/grey) rely primarily on luminance.
    let luma_w = mix(1.0, 0.15, clamp(key_sat * 4.0, 0.0, 1.0));

    let src = textureSample(src_tex, linear_sampler, in.uv);
    let src_rgb = unpremul(src);

    let center_ycc = rgb_to_ycbcr(src_rgb);
    let center_dist = length(center_ycc.yz - key_ycc.yz) + luma_w * abs(center_ycc.x - key_ycc.x);
    var alpha = smoothstep(sim, sim + smooth_w, center_dist);

    let choke_mag = abs(choke);
    if (choke_mag >= 0.001) {
        let r = choke_mag * 3.0;
        let d1 = vec2<f32>(r, 0.0) * texel;
        let d2 = vec2<f32>(0.0, r) * texel;
        let d3 = vec2<f32>(r * 0.7071, r * 0.7071) * texel;
        let d4 = vec2<f32>(r * 0.7071, -r * 0.7071) * texel;

        let s0 = eval_alpha_at(in.uv + d1, key_ycc, luma_w, sim, smooth_w);
        let s1 = eval_alpha_at(in.uv - d1, key_ycc, luma_w, sim, smooth_w);
        let s2 = eval_alpha_at(in.uv + d2, key_ycc, luma_w, sim, smooth_w);
        let s3 = eval_alpha_at(in.uv - d2, key_ycc, luma_w, sim, smooth_w);
        let s4 = eval_alpha_at(in.uv + d3, key_ycc, luma_w, sim, smooth_w);
        let s5 = eval_alpha_at(in.uv - d3, key_ycc, luma_w, sim, smooth_w);
        let s6 = eval_alpha_at(in.uv + d4, key_ycc, luma_w, sim, smooth_w);
        let s7 = eval_alpha_at(in.uv - d4, key_ycc, luma_w, sim, smooth_w);

        var acc = alpha;
        if (choke > 0.0) {
            acc = min(acc, min(min(s0, s1), min(s2, s3)));
            acc = min(acc, min(min(s4, s5), min(s6, s7)));
        } else {
            acc = max(acc, max(max(s0, s1), max(s2, s3)));
            acc = max(acc, max(max(s4, s5), max(s6, s7)));
        }
        alpha = mix(alpha, acc, clamp(choke_mag * 1.5, 0.0, 1.0));
    }

    if (invert) {
        alpha = 1.0 - alpha;
    }

    // Key-axis chroma spill suppression preserving luminance Y.
    var out_rgb = src_rgb;
    if (!invert && spill > 0.001 && key_sat > 0.02) {
        let k_dir = key_ycc.yz / key_sat;
        let proj = max(dot(center_ycc.yz, k_dir), 0.0);
        let despilled_chroma = center_ycc.yz - k_dir * (proj * spill);
        out_rgb = ycbcr_to_rgb(vec3<f32>(center_ycc.x, despilled_chroma.x, despilled_chroma.y));
    }

    let out_a = clamp(src.a * alpha, 0.0, 1.0);
    return vec4<f32>(out_rgb * out_a, out_a);
}
