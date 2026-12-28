// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 EnotCoder

// ========================================================================
//  Sprite: готовый к отрисовке wgpu-спрайт (текстура, vertex/index-буферы,
//  bind group). Sprite::new вырезает кадр из атласа, Sprite::from_texture
//  растягивает под заданный размер (текст/UI). shared_texture_layout —
//  единый layout текстуры+сэмплера через OnceLock.
// ========================================================================

use crate::texture::Texture;
use crate::Vertex;
use std::sync::{Arc, OnceLock};
use wgpu::util::DeviceExt;

// Плоские данные спрайта для рендера: не содержат ECS-сущностей и GPU-ресурсов.
#[derive(Clone)]
pub struct SpriteRenderData {
    pub position: [f32; 3],
    pub rotation: [f32; 3],
    pub texture_path: Arc<str>,
    pub texture_frame: [i32; 2],
    pub texture_count: [i32; 2],
    pub scale: f32,
    pub alpha: f32,
}

// Описание расположения спрайтовой текстуры и сэмплера в шейдере.
// Layout один на всё приложение (OnceLock не создаёт повторные bind group layout).
fn shared_texture_layout(device: &wgpu::Device) -> &wgpu::BindGroupLayout {
    static LAYOUT: OnceLock<wgpu::BindGroupLayout> = OnceLock::new();
    LAYOUT.get_or_init(|| {
        device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Texture Bind Group Layout"),
            entries: &[
                // Текстура (как сэмплируемый float), видима только из фрагментного шейдера.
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
                // Сэмплер с фильтрацией (для билинейной интерполяции).
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        })
    })
}

// Готовый к отрисовке спрайт: текстура + quad-буферы. Кэшируется в EcsAdapter
// по ключу sprite_cache_key, поэтому не создаётся на каждый кадр заново.
pub struct Sprite {
    pub texture_bind_group: wgpu::BindGroup,
    pub vertex_buffer: wgpu::Buffer,
    pub index_buffer: wgpu::Buffer,
    pub index_count: u32,
    pub index_format: wgpu::IndexFormat,
}

impl Sprite {
    pub fn sized_path(texture_path: &str, width: f32, height: f32) -> String {
        format!("{}@{:.2}x{:.2}", texture_path, width, height)
    }

    // Разделяет виртуальный путь "текстура@WxH" на (базовый путь, мировой размер).
    // Обычные пути (без '@') дают None — это атласный спрайт, размер из scale.
    pub fn split_sized_path(path: &str) -> (&str, Option<(f32, f32)>) {
        match path.rfind('@') {
            Some(idx) => {
                let base = &path[..idx];
                let size = &path[idx + 1..];
                let mut it = size.split('x');
                match (it.next(), it.next()) {
                    (Some(w), Some(h)) => {
                        match (w.trim().parse::<f32>(), h.trim().parse::<f32>()) {
                            (Ok(w), Ok(h)) if w > 0.0 && h > 0.0 => (base, Some((w, h))),
                            _ => (base, None),
                        }
                    }
                    _ => (base, None),
                }
            }
            None => (path, None),
        }
    }

    // UV-границы кадра атласа: [left, top, right, bottom].
    // Цельные текстуры (texture_count == [1, 1], включая `path@WxH` вроде
    // карты `map.png@53x28`) обязаны занимать ровно UV 0..1: любой отступ
    // в UV сжимает всю картинку, и крупная карта (848×448) уезжает
    // относительно объектов на несколько пикселей. Отступ нужен только
    // между кадрами многоячеистого атласа и считается в долях текселя,
    // а не в долях UV.
    pub fn frame_uvs(
        texture_width: u32,
        texture_height: u32,
        frame: [i32; 2],
        count: [i32; 2],
    ) -> [f32; 4] {
        if count[0] <= 1 && count[1] <= 1 && frame == [0, 0] {
            return [0.0, 0.0, 1.0, 1.0];
        }
        let tex_w = texture_width.max(1) as f32;
        let tex_h = texture_height.max(1) as f32;
        let cols = count[0].max(1) as f32;
        let rows = count[1].max(1) as f32;
        let tile_w = 1.0 / cols;
        let tile_h = 1.0 / rows;
        let eps = crate::core::constants::TEXEL_EPSILON;
        let eps_u = eps / tex_w;
        let eps_v = eps / tex_h;
        let fx = frame[0] as f32;
        let fy = frame[1] as f32;
        [
            fx * tile_w + eps_u,
            fy * tile_h + eps_v,
            (fx + 1.0) * tile_w - eps_u,
            (fy + 1.0) * tile_h - eps_v,
        ]
    }

    // Создаёт quad, вырезающий один кадр из текстурного атласа.
    // Для обычных путей размер вершин = scale (половина стороны); для
    // «path@WxH» — прямоугольник W×H, домноженный на scale. UV-координаты
    // считаются как tile_w/tile_h от левого верхнего угла выбранного кадра.
    // Текстура передаётся извне (кэшируется в EcsAdapter), чтобы анимации
    // масштаба не перечитывали файл и не пересоздавали GPU-текстуру.
    pub fn new(
        device: &wgpu::Device,
        texture: &Texture,
        texture_path: &str,
        texture_frame: [i32; 2],
        texture_count: [i32; 2],
        scale: f32,
    ) -> Self {
        let [left, top, right, bottom] = Self::frame_uvs(
            texture.width,
            texture.height,
            texture_frame,
            texture_count,
        );

        // Полу-ширина/высота: прямоугольные «@WxH» спрайты масштабируются
        // вокруг заданного размера, атласные — строятся от scale.
        let (hx, hy) = match Self::split_sized_path(texture_path).1 {
            Some((w, h)) => (w * scale * 0.5, h * scale * 0.5),
            None => (scale * 0.5, scale * 0.5),
        };
        let vertices: Vec<Vertex> = vec![
            Vertex {
                position: [-hx, hy, 0.0],
                tex_coord: [left, top],
            },
            Vertex {
                position: [-hx, -hy, 0.0],
                tex_coord: [left, bottom],
            },
            Vertex {
                position: [hx, -hy, 0.0],
                tex_coord: [right, bottom],
            },
            Vertex {
                position: [hx, hy, 0.0],
                tex_coord: [right, top],
            },
        ];
        let indices: Vec<u16> = crate::core::constants::QUAD_INDICES.to_vec();
        let index_count = indices.len() as u32;

        // Привязываем загруженную текстуру и её сэмплер к общему layout.
        let texture_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Texture Bind Group"),
            layout: shared_texture_layout(device),
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&texture.view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&texture.sampler),
                },
            ],
        });

        let vertex_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some(&format!("Vertex Buffer: {}", texture_path)),
            contents: bytemuck::cast_slice(&vertices),
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        });

        let index_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some(&format!("Index Buffer: {}", texture_path)),
            contents: bytemuck::cast_slice(&indices),
            usage: wgpu::BufferUsages::INDEX | wgpu::BufferUsages::COPY_DST,
        });

        Self {
            texture_bind_group,
            vertex_buffer,
            index_buffer,
            index_count,
            index_format: wgpu::IndexFormat::Uint16,
        }
    }

    // Создаёт спрайт из готовой текстуры (например, отрендеренного текста):
    // quad растягивается под явный размер world_w × world_h, а не под кадр атласа.
    pub fn from_texture(
        device: &wgpu::Device,
        texture: &Texture,
        label: &str,
        world_w: f32,
        world_h: f32,
    ) -> Self {
        let hw = world_w / 2.0;
        let hh = world_h / 2.0;
        // UV растягиваются на всю текстуру; отступ — доля текселя,
        // чтобы при линейной фильтрации не захватить край за пределами кадра.
        let eps_u = crate::core::constants::TEXEL_EPSILON / texture.width.max(1) as f32;
        let eps_v = crate::core::constants::TEXEL_EPSILON / texture.height.max(1) as f32;
        let (left, right) = (eps_u, 1.0 - eps_u);
        let (top, bottom) = (eps_v, 1.0 - eps_v);
        let vertices: Vec<Vertex> = vec![
            Vertex {
                position: [-hw, hh, 0.0],
                tex_coord: [left, top],
            },
            Vertex {
                position: [-hw, -hh, 0.0],
                tex_coord: [left, bottom],
            },
            Vertex {
                position: [hw, -hh, 0.0],
                tex_coord: [right, bottom],
            },
            Vertex {
                position: [hw, hh, 0.0],
                tex_coord: [right, top],
            },
        ];
        let indices: Vec<u16> = crate::core::constants::QUAD_INDICES.to_vec();
        let index_count = indices.len() as u32;

        let vertex_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some(&format!("Vertex Buffer: {}", label)),
            contents: bytemuck::cast_slice(&vertices),
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        });

        let index_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some(&format!("Index Buffer: {}", label)),
            contents: bytemuck::cast_slice(&indices),
            usage: wgpu::BufferUsages::INDEX | wgpu::BufferUsages::COPY_DST,
        });

        let texture_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Texture Bind Group"),
            layout: shared_texture_layout(device),
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&texture.view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&texture.sampler),
                },
            ],
        });

        Self {
            texture_bind_group,
            vertex_buffer,
            index_buffer,
            index_count,
            index_format: wgpu::IndexFormat::Uint16,
        }
    }
}
