// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 EnotCoder

use crate::{Sprite, Texture};
use cys_engine::text::{FitRequest, RasterizedText, TextFont, TextLayout, TextSize, TextStyle};
use specs::{Builder, WorldExt};
use std::collections::HashMap;
use std::sync::Arc;

pub use cys_engine::text::{FitResult, Outline, PX_TO_WORLD};

pub fn nl(text: &str) -> String {
    text.replace("\\n", "\n")
}

/// A label already shrunk and wrapped to its box.
#[derive(Debug, Clone)]
pub struct FittedLabel {
    pub text: String,
    pub font_px: f32,
    pub world_w: f32,
    pub world_h: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TextHandle {
    pub entity: Option<specs::Entity>,
    pub key: Option<u64>,
}

impl TextHandle {
    pub fn new(entity: Option<specs::Entity>, key: Option<u64>) -> Self {
        Self { entity, key }
    }

    pub fn empty() -> Self {
        Self {
            entity: None,
            key: None,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct TextRequest<'a> {
    pub text: &'a str,
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub style: TextStyle,
    pub size: TextSize,
}

impl<'a> TextRequest<'a> {
    pub fn new(text: &'a str, x: f32, y: f32, style: TextStyle) -> Self {
        Self {
            text,
            x,
            y,
            z: crate::core::constants::Z_UI_TEXT,
            style,
            size: TextSize::Natural,
        }
    }

    pub fn z(mut self, z: f32) -> Self {
        self.z = z;
        self
    }

    pub fn size(mut self, size: TextSize) -> Self {
        self.size = size;
        self
    }
}

pub struct TextRenderer {
    font: TextFont,
    raster_cache: HashMap<String, RasterizedText>,
}

impl TextRenderer {
    pub fn new(font_path: &str) -> Self {
        Self {
            font: TextFont::from_asset(font_path),
            raster_cache: HashMap::new(),
        }
    }

    fn style_key(text: &str, style: &TextStyle) -> String {
        let (outline_px, outline_rgba) = match style.outline {
            Some(o) => (o.px, o.color),
            None => (0.0, [0, 0, 0, 0]),
        };
        format!(
            "__text__{}@{}_ol{}_oc{:02x}{:02x}{:02x}{:02x}_c{:02x}{:02x}{:02x}",
            text,
            style.font_px,
            outline_px,
            outline_rgba[0],
            outline_rgba[1],
            outline_rgba[2],
            outline_rgba[3],
            style.color[0],
            style.color[1],
            style.color[2]
        )
    }

    fn size_tag(size: TextSize) -> String {
        match size {
            TextSize::Natural => "n".to_string(),
            TextSize::WorldHeight(h) => format!("h{h:.4}"),
            TextSize::WorldWidth(w) => format!("w{w:.4}"),
            TextSize::MaxWidth(w) => format!("mw{w:.4}"),
            TextSize::FitBox { w, h } => format!("fb{w:.4}x{h:.4}"),
        }
    }

    /// Texture/sprite identity key. Must be used as SpriteComponent.texture_path
    /// so the render pass cache lookup matches the sprite we insert.
    fn texture_key(text: &str, style: &TextStyle, size: TextSize) -> String {
        format!("{}|{}", Self::style_key(text, style), Self::size_tag(size))
    }

    fn layer_prefix_for_z(z: f32) -> &'static str {
        // Must match engine render passes. UI pass draws sprites with z >= Z_UI_BACKDROP.
        if z >= crate::core::constants::Z_UI_BACKDROP {
            "ui"
        } else {
            "transparent"
        }
    }

    pub fn sprite_cache_key_for(text: &str, style: &TextStyle, size: TextSize, z: f32) -> u64 {
        let tk = Self::texture_key(text, style, size);
        crate::core::util::sprite_cache_key(Self::layer_prefix_for_z(z), &tk, [0, 0], [1, 1], 1.0)
    }

    pub fn sprite_cache_key(text: &str, px_size: f32, outline: f32, color: [u8; 3]) -> u64 {
        let style = TextStyle::new(px_size, color).with_outline_px(outline);
        Self::sprite_cache_key_for(text, &style, TextSize::Natural, crate::core::constants::Z_UI_TEXT)
    }

    /// Cache key of an already spawned text sprite. Use this when the final
    /// text or font size was chosen by the fitter.
    pub fn sprite_cache_key_of(
        &self,
        ecs: &crate::EcsAdapter,
        entity: specs::Entity,
        z: f32,
    ) -> Option<u64> {
        let path = ecs
            .world
            .read_storage::<crate::SpriteComponent>()
            .get(entity)
            .map(|sprite| sprite.texture_path.to_string())?;
        Some(crate::core::util::sprite_cache_key(
            Self::layer_prefix_for_z(z),
            &path,
            [0, 0],
            [1, 1],
            1.0,
        ))
    }

    fn rasterize(&mut self, text: &str, style: &TextStyle) -> &RasterizedText {
        let key = Self::style_key(text, style);
        if !self.raster_cache.contains_key(&key) {
            let raster = self.font.rasterize(text, style);
            self.raster_cache.insert(key.clone(), raster);
        }
        self.raster_cache.get(&key).expect("raster cache entry")
    }

    pub fn measure(&mut self, text: &str, style: &TextStyle, size: TextSize) -> TextLayout {
        let r = self.rasterize(text, style);
        TextLayout::from_bitmap(r.width, r.height, size)
    }

    pub fn text_world_size(
        &mut self,
        text: &str,
        font_size: f32,
        world_width: f32,
        outline: f32,
        color: [u8; 3],
    ) -> (f32, f32) {
        let style = TextStyle::new(font_size, color).with_outline_px(outline);
        let size = if world_width > 0.0 {
            TextSize::MaxWidth(world_width)
        } else {
            TextSize::Natural
        };
        let layout = self.measure(text, &style, size);
        (layout.world_w, layout.world_h)
    }

    pub fn raster_rgba(
        &mut self,
        text: &str,
        px_size: f32,
        outline: f32,
        color: [u8; 3],
    ) -> (Vec<u8>, u32, u32) {
        let style = TextStyle::new(px_size, color).with_outline_px(outline);
        let r = self.rasterize(text, &style);
        (r.pixels.clone(), r.width, r.height)
    }

    pub fn spawn_text(
        &mut self,
        ecs: &mut crate::EcsAdapter,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        request: &TextRequest,
    ) -> specs::Entity {
        let (pixels, width, height, world_w, world_h, text_key) = self.prepare(request);
        let sprite = self.build_sprite(device, queue, request.text, &pixels, width, height, world_w, world_h);
        let skey = Self::sprite_cache_key_for(request.text, &request.style, request.size, request.z);
        ecs.sprite_cache.insert(skey, sprite);

        ecs.world
            .create_entity()
            .with(crate::Transform {
                position: [request.x, request.y, request.z],
            })
            .with(crate::SpriteComponent {
                texture_path: Arc::from(text_key.as_str()),
                texture_frame: [0, 0],
                texture_count: [1, 1],
                scale: 1.0,
                alpha: 1.0,
                animated: false,
                frame_paths: Vec::new(),
                current_frame: 0,
                anim_fps: 1.0,
                anim_loop: true,
                anim_timer: 0.0,
            })
            .build()
    }

    pub fn upsert_text(
        &mut self,
        ecs: &mut crate::EcsAdapter,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        handle: TextHandle,
        request: &TextRequest,
    ) -> TextHandle {
        let new_key = Self::sprite_cache_key_for(request.text, &request.style, request.size, request.z);

        if let Some(e) = handle.entity {
            ecs.update_transform_position(e, request.x, request.y);
            ecs.update_transform_z(e, request.z);
        }

        if handle.key == Some(new_key) && handle.entity.is_some() {
            return handle;
        }

        if let Some(old) = handle.key {
            let old_path = handle.entity.and_then(|e| {
                ecs.world
                    .read_storage::<crate::SpriteComponent>()
                    .get(e)
                    .map(|sprite| sprite.texture_path.to_string())
            });
            match old_path {
                Some(path) => {
                    ecs.remove_sprite_if_unused(old, &path, handle.entity);
                }
                None => {
                    ecs.sprite_cache.remove(&old);
                }
            }
        }

        let (pixels, width, height, world_w, world_h, text_key) = self.prepare(request);
        let sprite = self.build_sprite(device, queue, request.text, &pixels, width, height, world_w, world_h);
        ecs.sprite_cache.insert(new_key, sprite);

        match handle.entity {
            Some(e) => {
                ecs.update_sprite_texture(e, &text_key);
                TextHandle::new(Some(e), Some(new_key))
            }
            None => {
                let e = ecs
                    .world
                    .create_entity()
                    .with(crate::Transform {
                        position: [request.x, request.y, request.z],
                    })
                    .with(crate::SpriteComponent {
                        texture_path: Arc::from(text_key.as_str()),
                        texture_frame: [0, 0],
                        texture_count: [1, 1],
                        scale: 1.0,
                        alpha: 1.0,
                        animated: false,
                        frame_paths: Vec::new(),
                        current_frame: 0,
                        anim_fps: 1.0,
                        anim_loop: true,
                        anim_timer: 0.0,
                    })
                    .build();
                TextHandle::new(Some(e), Some(new_key))
            }
        }
    }

    fn prepare(&mut self, request: &TextRequest) -> (Vec<u8>, u32, u32, f32, f32, String) {
        let text_key = Self::texture_key(request.text, &request.style, request.size);
        let r = self.rasterize(request.text, &request.style);
        let layout = TextLayout::from_bitmap(r.width, r.height, request.size);
        (r.pixels.clone(), r.width, r.height, layout.world_w, layout.world_h, text_key)
    }

    fn build_sprite(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        label: &str,
        pixels: &[u8],
        width: u32,
        height: u32,
        world_w: f32,
        world_h: f32,
    ) -> Sprite {
        let tex = Texture::from_rgba(device, queue, pixels, width, height, label, wgpu::FilterMode::Nearest);
        Sprite::from_texture(device, &tex, label, world_w, world_h)
    }

    // Explicit API -------------------------------------------------------

    pub fn add_text_styled(
        &mut self,
        ecs: &mut crate::EcsAdapter,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        text: &str,
        x: f32,
        y: f32,
        z: f32,
        style: TextStyle,
        size: TextSize,
    ) -> specs::Entity {
        let req = TextRequest::new(text, x, y, style).z(z).size(size);
        self.spawn_text(ecs, device, queue, &req)
    }

    pub fn set_text_styled(
        &mut self,
        ecs: &mut crate::EcsAdapter,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        handle: TextHandle,
        text: &str,
        x: f32,
        y: f32,
        z: f32,
        style: TextStyle,
        size: TextSize,
    ) -> TextHandle {
        let req = TextRequest::new(text, x, y, style).z(z).size(size);
        self.upsert_text(ecs, device, queue, handle, &req)
    }

    pub fn measure_styled(&mut self, text: &str, style: &TextStyle, size: TextSize) -> TextLayout {
        self.measure(text, style, size)
    }

    pub fn add_text_fit_width(
        &mut self,
        ecs: &mut crate::EcsAdapter,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        text: &str,
        font_size: f32,
        x: f32,
        y: f32,
        max_world_width: f32,
        outline: f32,
        color: [u8; 3],
    ) -> specs::Entity {
        self.add_text_fit_width_z(ecs, device, queue, text, font_size, x, y, max_world_width, outline, color, crate::core::constants::Z_UI_TEXT)
    }

    pub fn add_text_fit_width_z(
        &mut self,
        ecs: &mut crate::EcsAdapter,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        text: &str,
        font_size: f32,
        x: f32,
        y: f32,
        max_world_width: f32,
        outline: f32,
        color: [u8; 3],
        z: f32,
    ) -> specs::Entity {
        let style = TextStyle::new(font_size, color).with_outline_px(outline);
        let size = if max_world_width > 0.0 { TextSize::MaxWidth(max_world_width) } else { TextSize::Natural };
        self.spawn_text(ecs, device, queue, &TextRequest::new(text, x, y, style).z(z).size(size))
    }

    pub fn set_text_fit_width(
        &mut self,
        ecs: &mut crate::EcsAdapter,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        handle: TextHandle,
        text: &str,
        font_size: f32,
        x: f32,
        y: f32,
        max_world_width: f32,
        outline: f32,
        color: [u8; 3],
    ) -> TextHandle {
        let style = TextStyle::new(font_size, color).with_outline_px(outline);
        let size = if max_world_width > 0.0 { TextSize::MaxWidth(max_world_width) } else { TextSize::Natural };
        self.upsert_text(ecs, device, queue, handle, &TextRequest::new(text, x, y, style).size(size))
    }

    /// Shrinks an integer font size and wraps by words so the label fits the
    /// given world-space box. Used for localized UI text.
    pub fn fit_label(
        &mut self,
        text: &str,
        font_size: f32,
        box_w: f32,
        box_h: f32,
        outline: f32,
        color: [u8; 3],
    ) -> FittedLabel {
        const MIN_FIT_PX: u32 = 12;
        let outline = outline.max(0.0);
        let base_px = font_size.max(1.0).floor() as u32;
        let max_width_px = if box_w > 0.0 {
            (box_w / PX_TO_WORLD - outline * 2.0).max(1.0)
        } else {
            f32::INFINITY
        };
        let max_height_px = if box_h > 0.0 {
            box_h / PX_TO_WORLD - outline * 2.0
        } else {
            0.0
        };
        let fitted = self.font.fit(
            FitRequest {
                text,
                base_px,
                min_px: MIN_FIT_PX.min(base_px),
                max_width_px,
                max_height_px,
            },
            outline,
        );
        let fitted_text = fitted.lines.join("\n");
        let style = TextStyle::new(fitted.font_px as f32, color).with_outline_px(outline);
        let layout = self.measure(&fitted_text, &style, TextSize::Natural);
        FittedLabel {
            text: fitted_text,
            font_px: fitted.font_px as f32,
            world_w: layout.world_w,
            world_h: layout.world_h,
        }
    }

    pub fn add_text_fit(
        &mut self,
        ecs: &mut crate::EcsAdapter,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        text: &str,
        font_size: f32,
        x: f32,
        y: f32,
        box_w: f32,
        box_h: f32,
        outline: f32,
        color: [u8; 3],
    ) -> specs::Entity {
        self.add_text_fit_z(ecs, device, queue, text, font_size, x, y, box_w, box_h, outline, color, crate::core::constants::Z_UI_TEXT)
    }

    pub fn add_text_fit_z(
        &mut self,
        ecs: &mut crate::EcsAdapter,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        text: &str,
        font_size: f32,
        x: f32,
        y: f32,
        box_w: f32,
        box_h: f32,
        outline: f32,
        color: [u8; 3],
        z: f32,
    ) -> specs::Entity {
        let fitted = self.fit_label(text, font_size, box_w, box_h, outline, color);
        let style = TextStyle::new(fitted.font_px, color).with_outline_px(outline);
        self.spawn_text(ecs, device, queue, &TextRequest::new(&fitted.text, x, y, style).z(z))
    }

    pub fn set_text_fit_z(
        &mut self,
        ecs: &mut crate::EcsAdapter,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        handle: TextHandle,
        text: &str,
        font_size: f32,
        x: f32,
        y: f32,
        box_w: f32,
        box_h: f32,
        outline: f32,
        color: [u8; 3],
        z: f32,
    ) -> TextHandle {
        let fitted = self.fit_label(text, font_size, box_w, box_h, outline, color);
        let style = TextStyle::new(fitted.font_px, color).with_outline_px(outline);
        self.upsert_text(ecs, device, queue, handle, &TextRequest::new(&fitted.text, x, y, style).z(z))
    }

    pub fn set_text_fit(
        &mut self,
        ecs: &mut crate::EcsAdapter,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        handle: TextHandle,
        text: &str,
        font_size: f32,
        x: f32,
        y: f32,
        box_w: f32,
        box_h: f32,
        outline: f32,
        color: [u8; 3],
    ) -> TextHandle {
        self.set_text_fit_z(ecs, device, queue, handle, text, font_size, x, y, box_w, box_h, outline, color, crate::core::constants::Z_UI_TEXT)
    }

    // Compatibility wrappers. Default is NATURAL size (stable, independent of text length).
    // Use *_fit* methods when text must be constrained to a box.
    pub fn add_text(
        &mut self,
        ecs: &mut crate::EcsAdapter,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        text: &str,
        font_size: f32,
        x: f32,
        y: f32,
        _world_width: f32,
        outline: f32,
        color: [u8; 3],
    ) -> specs::Entity {
        let style = TextStyle::new(font_size, color).with_outline_px(outline);
        self.spawn_text(ecs, device, queue, &TextRequest::new(text, x, y, style))
    }

    pub fn add_text_z(
        &mut self,
        ecs: &mut crate::EcsAdapter,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        text: &str,
        font_size: f32,
        x: f32,
        y: f32,
        _world_width: f32,
        outline: f32,
        color: [u8; 3],
        z: f32,
    ) -> specs::Entity {
        let style = TextStyle::new(font_size, color).with_outline_px(outline);
        self.spawn_text(ecs, device, queue, &TextRequest::new(text, x, y, style).z(z))
    }

    pub fn set_text(
        &mut self,
        ecs: &mut crate::EcsAdapter,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        entity: Option<specs::Entity>,
        key: Option<u64>,
        text: &str,
        font_size: f32,
        x: f32,
        y: f32,
        _world_width: f32,
        outline: f32,
        color: [u8; 3],
    ) -> (Option<specs::Entity>, Option<u64>) {
        self.set_text_z(
            ecs,
            device,
            queue,
            entity,
            key,
            text,
            font_size,
            x,
            y,
            _world_width,
            outline,
            color,
            crate::core::constants::Z_UI_TEXT,
        )
    }

    pub fn set_text_z(
        &mut self,
        ecs: &mut crate::EcsAdapter,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        entity: Option<specs::Entity>,
        key: Option<u64>,
        text: &str,
        font_size: f32,
        x: f32,
        y: f32,
        _world_width: f32,
        outline: f32,
        color: [u8; 3],
        z: f32,
    ) -> (Option<specs::Entity>, Option<u64>) {
        let style = TextStyle::new(font_size, color).with_outline_px(outline);
        let h = self.upsert_text(
            ecs,
            device,
            queue,
            TextHandle::new(entity, key),
            &TextRequest::new(text, x, y, style).z(z),
        );
        (h.entity, h.key)
    }
}
