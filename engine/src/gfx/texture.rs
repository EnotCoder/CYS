// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 EnotCoder

use image::GenericImageView;

// ========================================================================
//  texture: загрузка и создание спрайтовых текстур (Rgba8UnormSrgb).
//
//  Одна текстура = wgpu::Texture + view (для семплирования в шейдере)
//  + sampler (настройки фильтрации). Всё создаётся из пикселей RGBA.
// ========================================================================

pub struct Texture {
    pub _texture: wgpu::Texture,
    pub view: wgpu::TextureView,
    pub sampler: wgpu::Sampler,
    pub width: u32,
    pub height: u32,
}

impl Texture {
    /// Чистое декодирование PNG/JPEG в RGBA8 — используется и GPU-загрузчиком,
    /// и фоновыми воркерами.
    pub fn decode_rgba(bytes: &[u8]) -> Result<(Vec<u8>, u32, u32), Box<dyn std::error::Error>> {
        let img = image::load_from_memory(bytes)?;
        let dimensions = img.dimensions();
        Ok((img.to_rgba8().into_raw(), dimensions.0, dimensions.1))
    }

    // Создаёт текстуру из сырых байтов PNG/JPEG (декодирование image-крейтом)
    // и загружает пиксели в GPU через queue.write_texture.
    pub fn from_bytes(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        bytes: &[u8],
        label: &str,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        let (rgba, width, height) = Self::decode_rgba(bytes)?;
        let dimensions = (width, height);

        let size = wgpu::Extent3d {
            width: dimensions.0,
            height: dimensions.1,
            depth_or_array_layers: 1,
        };

        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some(label),
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            // Srgb: цветовые значения конвертируются в линейное пространство.
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            // TEXTURE_BINDING — семплируется в шейдере, COPY_DST — пишем с CPU.
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });

        // Копирование пикселей из CPU-памяти в GPU-текстуру.
        // bytes_per_row = 4 (RGBA) * ширину — обязательное выравнивание строк.
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &rgba,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(4 * dimensions.0),
                rows_per_image: Some(dimensions.1),
            },
            size,
        );

        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        // Пиксель-арт фильтруется Nearest (резкие квадраты, без размытия).
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Nearest,
            min_filter: wgpu::FilterMode::Nearest,
            mipmap_filter: wgpu::MipmapFilterMode::Nearest,
            ..Default::default()
        });

        Ok(Self {
            _texture: texture,
            view,
            sampler,
            width: dimensions.0,
            height: dimensions.1,
        })
    }

    // Удобный способ загрузить текстуру с диска по пути. Файл активного пака
    // имеет приоритет; если он сломан, пробуем ванильный путь и только потом
    // подставляем заглушку null.png.
    pub fn from_path(device: &wgpu::Device, queue: &wgpu::Queue, path: &str, label: &str) -> Self {
        let resolved = crate::core::texture_pack::resolve(path);
        if let Some(image) = crate::core::jobs::take_decoded(&crate::core::jobs::decode_key(&resolved))
        {
            return Self::from_rgba(
                device,
                queue,
                &image.pixels,
                image.width,
                image.height,
                label,
                wgpu::FilterMode::Nearest,
            );
        }
        if let Ok(texture) = Self::try_load(device, queue, &resolved, label) {
            return texture;
        }
        if resolved != path {
            if let Some(image) =
                crate::core::jobs::take_decoded(&crate::core::jobs::decode_key(path))
            {
                return Self::from_rgba(
                    device,
                    queue,
                    &image.pixels,
                    image.width,
                    image.height,
                    label,
                    wgpu::FilterMode::Nearest,
                );
            }
            if let Ok(texture) = Self::try_load(device, queue, path, label) {
                return texture;
            }
        }
        Self::load_null(device, queue, label)
    }

    fn try_load(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        path: &str,
        label: &str,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        let bytes = crate::core::asset::load_bytes(path)?;
        match Self::from_bytes(device, queue, &bytes, label) {
            Ok(texture) => Ok(texture),
            Err(e) => {
                eprintln!("Failed to decode texture '{path}': {e}");
                Err(e)
            }
        }
    }

    // Создаёт текстуру из готовых пикселей RGBA (например, для курсора/UI),
    // в отличие от from_bytes не декодирует файлы — данные уже в памяти.
    // Фильтрация задаётся явно: Linear — для масштабируемых, Nearest — для пиксельных.
    pub fn from_rgba_nearest(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        rgba: &[u8],
        width: u32,
        height: u32,
        label: &str,
    ) -> Self {
        Self::from_rgba(device, queue, rgba, width, height, label, wgpu::FilterMode::Nearest)
    }

    pub fn from_rgba_linear(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        rgba: &[u8],
        width: u32,
        height: u32,
        label: &str,
    ) -> Self {
        Self::from_rgba(device, queue, rgba, width, height, label, wgpu::FilterMode::Linear)
    }

    pub fn solid_color(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        rgba: [u8; 4],
        label: &str,
    ) -> Self {
        Self::from_rgba(device, queue, &rgba, 1, 1, label, wgpu::FilterMode::Nearest)
    }

    pub fn from_rgba(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        rgba: &[u8],
        width: u32,
        height: u32,
        label: &str,
        filter: wgpu::FilterMode,
    ) -> Self {
        let size = wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        };

        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some(label),
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });

        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            rgba,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(4 * width),
                rows_per_image: Some(height),
            },
            size,
        );

        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: filter,
            min_filter: filter,
            mipmap_filter: wgpu::MipmapFilterMode::Nearest,
            ..Default::default()
        });

        Self {
            _texture: texture,
            view,
            sampler,
            width,
            height,
        }
    }

    // Текстура-заглушка (fallback) для случаев сбоя загрузки обычной текстуры.
    // Полный сбой здесь считается критической ошибкой — паникуем с сообщением.
    fn load_null(device: &wgpu::Device, queue: &wgpu::Queue, original_label: &str) -> Self {
        match crate::core::asset::load_bytes(crate::core::constants::TEX_FALLBACK) {
            Ok(bytes) => {
                match Self::from_bytes(
                    device,
                    queue,
                    &bytes,
                    &format!("{}_fallback", original_label),
                ) {
                    Ok(texture) => texture,
                    Err(e) => {
                        panic!(
                            "Critical error: {} exists but failed to decode: {}",
                            crate::core::constants::TEX_FALLBACK,
                            e
                        );
                    }
                }
            }
            Err(e) => {
                panic!(
                    "Critical error: {} not found: {}",
                    crate::core::constants::TEX_FALLBACK,
                    e
                );
            }
        }
    }
}
