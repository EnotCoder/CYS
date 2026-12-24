// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 EnotCoder

// ========================================================================
//  blur: fullscreen separable Gaussian blur for modal background blurring.
//
//  scene  — captures everything below the current modal threshold;
//  blur_a — horizontal pass result;
//  blur_b — vertical pass result, composited onto the surface.
//  All targets match the surface format and size and are recreated on resize.
// ========================================================================

use wgpu::util::DeviceExt;

const BLUR_SHADER: &str = include_str!("blur.wgsl");

#[repr(C)]
#[derive(Copy, Clone, Debug, bytemuck::Pod, bytemuck::Zeroable)]
struct BlurUniforms {
    direction: [f32; 2],
    _padding: [f32; 2],
}

struct BlurTarget {
    _texture: wgpu::Texture,
    view: wgpu::TextureView,
    bind_group: wgpu::BindGroup,
}

pub struct BlurResources {
    pipeline: wgpu::RenderPipeline,
    format: wgpu::TextureFormat,
    texture_layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    scene: BlurTarget,
    blur_a: BlurTarget,
    blur_b: BlurTarget,
    horizontal_buffer: wgpu::Buffer,
    vertical_buffer: wgpu::Buffer,
    _zero_buffer: wgpu::Buffer,
    horizontal_bind_group: wgpu::BindGroup,
    vertical_bind_group: wgpu::BindGroup,
    zero_bind_group: wgpu::BindGroup,
    size: (u32, u32),
}

impl BlurResources {
    pub fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
        size: (u32, u32),
    ) -> Self {
        let size = (size.0.max(1), size.1.max(1));

        let uniform_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Blur Uniform Layout"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: wgpu::BufferSize::new(
                        std::mem::size_of::<BlurUniforms>() as u64,
                    ),
                },
                count: None,
            }],
        });
        let texture_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Blur Texture Layout"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        multisampled: false,
                        view_dimension: wgpu::TextureViewDimension::D2,
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Blur Pipeline Layout"),
            bind_group_layouts: &[Some(&uniform_layout), Some(&texture_layout)],
            immediate_size: 0,
        });

        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Blur Shader"),
            source: wgpu::ShaderSource::Wgsl(BLUR_SHADER.into()),
        });
        let compilation_options = wgpu::PipelineCompilationOptions::default();
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Blur Pipeline"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs_main"),
                buffers: &[],
                compilation_options: compilation_options.clone(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options,
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                cull_mode: None,
                ..Default::default()
            },
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });

        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("Blur Sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Nearest,
            ..Default::default()
        });

        let horizontal_buffer = Self::create_uniform_buffer(device, "Blur Horizontal Uniform");
        let vertical_buffer = Self::create_uniform_buffer(device, "Blur Vertical Uniform");
        let zero_buffer = Self::create_uniform_buffer(device, "Blur Composite Uniform");
        Self::write_directions(queue, size, &horizontal_buffer, &vertical_buffer);
        let zero = BlurUniforms {
            direction: [0.0, 0.0],
            _padding: [0.0; 2],
        };
        queue.write_buffer(&zero_buffer, 0, bytemuck::bytes_of(&zero));

        let horizontal_bind_group = Self::create_uniform_bind_group(
            device,
            &uniform_layout,
            &horizontal_buffer,
            "Blur Horizontal BG",
        );
        let vertical_bind_group = Self::create_uniform_bind_group(
            device,
            &uniform_layout,
            &vertical_buffer,
            "Blur Vertical BG",
        );
        let zero_bind_group = Self::create_uniform_bind_group(
            device,
            &uniform_layout,
            &zero_buffer,
            "Blur Composite BG",
        );

        let scene = Self::create_target(device, format, size, &texture_layout, &sampler, "Blur Scene Target");
        let blur_a = Self::create_target(device, format, size, &texture_layout, &sampler, "Blur Horizontal Target");
        let blur_b = Self::create_target(device, format, size, &texture_layout, &sampler, "Blur Vertical Target");

        Self {
            pipeline,
            format,
            texture_layout,
            sampler,
            scene,
            blur_a,
            blur_b,
            horizontal_buffer,
            vertical_buffer,
            _zero_buffer: zero_buffer,
            horizontal_bind_group,
            vertical_bind_group,
            zero_bind_group,
            size,
        }
    }

    pub fn scene_view(&self) -> &wgpu::TextureView {
        &self.scene.view
    }

    pub fn resize(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, size: (u32, u32)) {
        let size = (size.0.max(1), size.1.max(1));
        if self.size == size {
            return;
        }
        self.scene = Self::create_target(
            device,
            self.format,
            size,
            &self.texture_layout,
            &self.sampler,
            "Blur Scene Target",
        );
        self.blur_a = Self::create_target(
            device,
            self.format,
            size,
            &self.texture_layout,
            &self.sampler,
            "Blur Horizontal Target",
        );
        self.blur_b = Self::create_target(
            device,
            self.format,
            size,
            &self.texture_layout,
            &self.sampler,
            "Blur Vertical Target",
        );
        self.size = size;
        Self::write_directions(queue, size, &self.horizontal_buffer, &self.vertical_buffer);
    }

    /// Encodes horizontal blur, vertical blur and the final composite to the
    /// surface view. The scene target must already contain the frame.
    pub fn encode_blur_and_composite(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        surface_view: &wgpu::TextureView,
    ) {
        self.encode_pass(
            encoder,
            &self.blur_a.view,
            &self.horizontal_bind_group,
            &self.scene.bind_group,
            "Blur Horizontal Pass",
        );
        self.encode_pass(
            encoder,
            &self.blur_b.view,
            &self.vertical_bind_group,
            &self.blur_a.bind_group,
            "Blur Vertical Pass",
        );
        self.encode_pass(
            encoder,
            surface_view,
            &self.zero_bind_group,
            &self.blur_b.bind_group,
            "Blur Composite Pass",
        );
    }

    fn encode_pass(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        uniform_bg: &wgpu::BindGroup,
        texture_bg: &wgpu::BindGroup,
        label: &str,
    ) {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some(label),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            occlusion_query_set: None,
            timestamp_writes: None,
            multiview_mask: None,
        });
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, uniform_bg, &[]);
        pass.set_bind_group(1, texture_bg, &[]);
        pass.draw(0..3, 0..1);
    }

    fn create_uniform_buffer(device: &wgpu::Device, label: &str) -> wgpu::Buffer {
        device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some(label),
            contents: bytemuck::bytes_of(&BlurUniforms {
                direction: [0.0, 0.0],
                _padding: [0.0; 2],
            }),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        })
    }

    fn create_uniform_bind_group(
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
        buffer: &wgpu::Buffer,
        label: &str,
    ) -> wgpu::BindGroup {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some(label),
            layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: buffer.as_entire_binding(),
            }],
        })
    }

    fn create_target(
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
        size: (u32, u32),
        layout: &wgpu::BindGroupLayout,
        sampler: &wgpu::Sampler,
        label: &str,
    ) -> BlurTarget {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some(label),
            size: wgpu::Extent3d {
                width: size.0,
                height: size.1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some(label),
            layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(sampler),
                },
            ],
        });
        BlurTarget {
            _texture: texture,
            view,
            bind_group,
        }
    }

    fn write_directions(
        queue: &wgpu::Queue,
        size: (u32, u32),
        horizontal: &wgpu::Buffer,
        vertical: &wgpu::Buffer,
    ) {
        let width = size.0.max(1) as f32;
        let height = size.1.max(1) as f32;
        // Keep the blur radius proportional to the screen height: at 1080p
        // the outer tap sits ~17 px from the center, enough to read as frosted
        // glass without erasing the map or HUD behind the modal.
        let step = (height * 0.004).max(1.0);
        let h_data = BlurUniforms {
            direction: [step / width, 0.0],
            _padding: [0.0; 2],
        };
        let v_data = BlurUniforms {
            direction: [0.0, step / height],
            _padding: [0.0; 2],
        };
        queue.write_buffer(horizontal, 0, bytemuck::bytes_of(&h_data));
        queue.write_buffer(vertical, 0, bytemuck::bytes_of(&v_data));
    }
}
