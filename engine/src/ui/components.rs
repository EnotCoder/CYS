// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 EnotCoder

// ========================================================================
//  Описания UI-элементов (только данные, сущности создают функции system.rs):
//  Panel (подложка), Button (фон + текст), Checkbox (галочка + подпись),
//  Slider (дорожка, ползунок, флаг dragging).
// ========================================================================

use specs::Entity;

/// Панель-подложка. Позиция и размер задаются в мировых координатах UI
/// (map_size=1.0), entity — спрайт-сущность подложки в ECS.
pub struct Panel {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub alpha: f32,
    /// Текстура подложки; None — стандартная чёрная заливка.
    pub texture: Option<&'static str>,
    pub entity: Option<Entity>,
}

impl Panel {
    pub fn new(x: f32, y: f32, w: f32, h: f32, alpha: f32) -> Self {
        Self {
            x,
            y,
            w,
            h,
            alpha,
            texture: None,
            entity: None,
        }
    }

    pub fn textured(x: f32, y: f32, w: f32, h: f32, alpha: f32, texture: &'static str) -> Self {
        Self {
            x,
            y,
            w,
            h,
            alpha,
            texture: Some(texture),
            entity: None,
        }
    }

    pub fn with_alpha(mut self, alpha: f32) -> Self {
        self.alpha = alpha;
        self
    }

    pub fn with_texture(mut self, texture: &'static str) -> Self {
        self.texture = Some(texture);
        self
    }

    pub fn bounds(&self) -> (f32, f32, f32, f32) {
        (self.x, self.y, self.w * 0.5, self.h * 0.5)
    }
}

/// Кнопка: прямоугольная подложка (bg) + текстовый спрайт (text) по центру.
pub struct Button {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub label: String,
    pub font_size: f32,
    /// Текстура фона; None — стандартная кнопка `TEX_BUTTON`.
    pub texture: Option<&'static str>,
    /// Текущий масштаб для hover-анимации.
    pub hover_scale: f32,
    pub bg: Option<Entity>,
    pub text: Option<Entity>,
}

impl Button {
    pub fn new(x: f32, y: f32, w: f32, h: f32, label: &str) -> Self {
        Self {
            x,
            y,
            w,
            h,
            label: label.to_string(),
            font_size: 48.0,
            texture: None,
            hover_scale: 1.0,
            bg: None,
            text: None,
        }
    }

    pub fn textured(x: f32, y: f32, w: f32, h: f32, label: &str, texture: &'static str) -> Self {
        Self {
            texture: Some(texture),
            ..Self::new(x, y, w, h, label)
        }
    }

    pub fn with_font_size(mut self, font_size: f32) -> Self {
        self.font_size = font_size;
        self
    }

    pub fn with_texture(mut self, texture: &'static str) -> Self {
        self.texture = Some(texture);
        self
    }

    pub fn bounds(&self) -> (f32, f32, f32, f32) {
        (self.x, self.y, self.w * 0.5, self.h * 0.5)
    }
}

/// Чекбокс: галочка (box_entity) и подпись справа от неё (label_entity).
/// sprite_key-и хранятся, чтобы удалять спрайты из кэша при пересоздании.
pub struct Checkbox {
    pub x: f32,
    pub y: f32,
    pub label: String,
    pub font_size: f32,
    pub checked: bool,
    /// Текущий масштаб галочки для hover-анимации.
    pub hover_scale: f32,
    /// Спрайт-галочка (tex/ui/true.png или tex/ui/false.png)
    pub box_entity: Option<Entity>,
    pub box_sprite_key: Option<u64>,
    /// Текст подписи справа от галочки
    pub label_entity: Option<Entity>,
    pub label_sprite_key: Option<u64>,
}

impl Checkbox {
    pub fn new(x: f32, y: f32, label: &str, checked: bool) -> Self {
        Self {
            x,
            y,
            label: label.to_string(),
            font_size: 48.0,
            checked,
            hover_scale: 1.0,
            box_entity: None,
            box_sprite_key: None,
            label_entity: None,
            label_sprite_key: None,
        }
    }

    pub fn with_font_size(mut self, font_size: f32) -> Self {
        self.font_size = font_size;
        self
    }
}

/// Кнопка без текстуры: прямоугольная заливка + обводка + текст по центру.
/// Удобна для прототипов и простых меню, когда не нужна отдельная картинка.
pub struct OutlineButton {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub label: String,
    pub font_size: f32,
    pub fill: [u8; 4],
    pub border: [u8; 4],
    pub border_thickness: f32,
    pub hover_scale: f32,
    pub fill_entity: Option<Entity>,
    pub border_entities: [Option<Entity>; 4],
    pub text: Option<Entity>,
}

impl OutlineButton {
    pub fn new(x: f32, y: f32, w: f32, h: f32, label: &str) -> Self {
        Self {
            x,
            y,
            w,
            h,
            label: label.to_string(),
            font_size: 48.0,
            fill: [20, 20, 20, 220],
            border: [255, 255, 255, 255],
            border_thickness: 0.04,
            hover_scale: 1.0,
            fill_entity: None,
            border_entities: [None; 4],
            text: None,
        }
    }

    pub fn with_fill(mut self, fill: [u8; 4]) -> Self {
        self.fill = fill;
        self
    }

    pub fn with_border(mut self, border: [u8; 4], thickness: f32) -> Self {
        self.border = border;
        self.border_thickness = thickness.max(0.001);
        self
    }

    pub fn with_font_size(mut self, font_size: f32) -> Self {
        self.font_size = font_size;
        self
    }

    pub fn bounds(&self) -> (f32, f32, f32, f32) {
        (self.x, self.y, self.w * 0.5, self.h * 0.5)
    }
}

/// Горизонтальный слайдер: дорожка (track), ползунок (thumb) и подпись.
/// dragging — флаг активного перетаскивания ползунка мышью.
pub struct Slider {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub min: f32,
    pub max: f32,
    pub value: f32,
    pub label: String,
    pub font_size: f32,
    pub dragging: bool,
    /// Текущий масштаб ползунка для hover-анимации.
    pub hover_scale: f32,
    pub track: Option<Entity>,
    pub thumb: Option<Entity>,
    pub label_entity: Option<Entity>,
    pub label_sprite_key: Option<u64>,
}

impl Slider {
    pub fn new(x: f32, y: f32, label: &str, min: f32, max: f32, value: f32) -> Self {
        Self {
            x,
            y,
            width: 3.0,
            min,
            max,
            value,
            label: label.to_string(),
            font_size: 50.0,
            dragging: false,
            hover_scale: 1.0,
            track: None,
            thumb: None,
            label_entity: None,
            label_sprite_key: None,
        }
    }

    pub fn with_width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }

    pub fn with_font_size(mut self, font_size: f32) -> Self {
        self.font_size = font_size;
        self
    }

    pub fn normalized(&self) -> f32 {
        ((self.value - self.min) / (self.max - self.min).max(0.0001)).clamp(0.0, 1.0)
    }

    pub fn thumb_x(&self) -> f32 {
        self.x - self.width * 0.5 + self.normalized() * self.width
    }

    pub fn set_from_world_x(&mut self, wx: f32) {
        let t = ((wx - (self.x - self.width * 0.5)) / self.width.max(0.0001)).clamp(0.0, 1.0);
        self.value = self.min + t * (self.max - self.min);
    }
}
