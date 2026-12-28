//! GPU alpha-matte compositing pass for BEN3 background removal.

use vv_core::{BackgroundRemovalValue, BgReplaceMode};
use wgpu::util::DeviceExt;

/// Compact 8-bit single-channel alpha mask uploaded on demand to `R8Unorm`.
#[derive(Clone, Copy)]
pub struct BgMask<'a> {
    pub width: u32,
    pub height: u32,
    pub data: &'a [u8],
}

#[repr(C)]
#[derive(Copy, Clone, Debug, bytemuck::Pod, bytemuck::Zeroable)]
struct BgRemoveUniforms {
    matte_params: [f32; 4],
    flags_and_texel: [f32; 4],
    bg_color: [f32; 4],
}

pub struct BgRemoveRunner {
    bind_group_layout: wgpu::BindGroupLayout,
    pipeline: wgpu::RenderPipeline,
    sampler: wgpu::Sampler,
}

impl BgRemoveRunner {
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("vv-render bg_remove bind group layout"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
            ],
        });

        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("vv-render bg_remove shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shaders/bg_remove.wgsl").into()),
        });

        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("vv-render bg_remove pipeline layout"),
            bind_group_layouts: &[Some(&bind_group_layout)],
            immediate_size: 0,
        });

        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("vv-render bg_remove pipeline"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                buffers: &[],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });

        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("vv-render bg_remove linear sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });

        Self {
            bind_group_layout,
            pipeline,
            sampler,
        }
    }

    pub fn render(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        src_view: &wgpu::TextureView,
        target_view: &wgpu::TextureView,
        mask: BgMask<'_>,
        params: BackgroundRemovalValue,
    ) {
        let mask_w = mask.width.max(1);
        let mask_h = mask.height.max(1);
        let mask_tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("vv-render bg_remove mask"),
            size: wgpu::Extent3d {
                width: mask_w,
                height: mask_h,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::R8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });

        // wgpu requires bytes_per_row aligned to COPY_BYTES_PER_ROW_ALIGNMENT (256).
        let align = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
        let padded_bpr = mask_w.div_ceil(align) * align;
        if padded_bpr == mask_w && mask.data.len() >= (mask_w * mask_h) as usize {
            queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &mask_tex,
                    mip_level: 0,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                &mask.data[..(mask_w * mask_h) as usize],
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(mask_w),
                    rows_per_image: Some(mask_h),
                },
                wgpu::Extent3d {
                    width: mask_w,
                    height: mask_h,
                    depth_or_array_layers: 1,
                },
            );
        } else {
            let mut padded = vec![0u8; (padded_bpr * mask_h) as usize];
            for row in 0..mask_h as usize {
                let src_start = row * mask_w as usize;
                let src_end = (src_start + mask_w as usize).min(mask.data.len());
                if src_start < src_end {
                    let dst_start = row * padded_bpr as usize;
                    padded[dst_start..dst_start + (src_end - src_start)]
                        .copy_from_slice(&mask.data[src_start..src_end]);
                }
            }
            queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &mask_tex,
                    mip_level: 0,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                &padded,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(padded_bpr),
                    rows_per_image: Some(mask_h),
                },
                wgpu::Extent3d {
                    width: mask_w,
                    height: mask_h,
                    depth_or_array_layers: 1,
                },
            );
        }

        let mask_view = mask_tex.create_view(&wgpu::TextureViewDescriptor::default());

        let uniforms = BgRemoveUniforms {
            matte_params: [
                params.threshold.clamp(0.0, 1.0),
                params.softness.clamp(0.001, 0.5),
                params.choke.clamp(-1.0, 1.0),
                params.feather.clamp(0.0, 16.0),
            ],
            flags_and_texel: [
                if params.invert { 1.0 } else { 0.0 },
                if params.bg_mode == BgReplaceMode::SolidColor {
                    1.0
                } else {
                    0.0
                },
                1.0 / mask_w as f32,
                1.0 / mask_h as f32,
            ],
            bg_color: [
                params.bg_color.r,
                params.bg_color.g,
                params.bg_color.b,
                params.bg_color.a,
            ],
        };

        let uniform_buf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("vv-render bg_remove uniforms"),
            contents: bytemuck::bytes_of(&uniforms),
            usage: wgpu::BufferUsages::UNIFORM,
        });

        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("vv-render bg_remove bind group"),
            layout: &self.bind_group_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(src_view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&mask_view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: uniform_buf.as_entire_binding(),
                },
            ],
        });

        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("vv-render bg_remove pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target_view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &bind_group, &[]);
        pass.draw(0..3, 0..1);
    }
}

#[cfg(test)]
#[path = "tests/bg_remove.rs"]
mod tests;
