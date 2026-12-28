// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 EnotCoder

// ========================================================================
//  Утилиты: sprite_cache_key (ключ кэша спрайтов), ease_out_back
//  (UI-анимации «попа»), ndc_to_world (NDC → мировые координаты),
//  inventory_index (сетка инвентаря), slot_icon_path (иконки хотбара),
//  rand01 (детерминированный генератор для эффектов).
// ========================================================================

use crate::core::constants::SHADER_SCALE;
use std::hash::{Hash, Hasher};

// Ключ для кэша спрайтов: комбинация слоя, текстуры, кадра/атласа и масштаба
pub fn sprite_cache_key(
    layer: &str,
    path: &str,
    frame: [i32; 2],
    atlas: [i32; 2],
    scale: f32,
) -> u64 {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    layer.hash(&mut hasher);
    path.hash(&mut hasher);
    frame.hash(&mut hasher);
    atlas.hash(&mut hasher);
    // scale.to_bits() — чтобы дробное значение хешировалось воспроизводимо
    scale.to_bits().hash(&mut hasher);
    hasher.finish()
}

// Возвращает коэффициент easeOutBack для «поп»-анимаций (перелёт + отскок).
// t в 0..=1. Используется в UI-анимациях (появление инвентаря, пульсы).
pub fn ease_out_back(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    const C1: f32 = 1.70158;
    const C3: f32 = C1 + 1.0;
    1.0 + C3 * (t - 1.0).powi(3) + C1 * (t - 1.0).powi(2)
}

pub fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

pub fn clamp01(t: f32) -> f32 {
    t.clamp(0.0, 1.0)
}

pub fn approach(current: f32, target: f32, delta: f32) -> f32 {
    if (target - current).abs() <= delta {
        target
    } else if target > current {
        current + delta
    } else {
        current - delta
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub fn from_center(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }

    pub fn contains(&self, px: f32, py: f32) -> bool {
        (px - self.x).abs() <= self.w * 0.5 && (py - self.y).abs() <= self.h * 0.5
    }

    pub fn half_w(&self) -> f32 { self.w * 0.5 }
    pub fn half_h(&self) -> f32 { self.h * 0.5 }
}

// Равномерное число в [0,1): простая замена rand без внешних крейтов.
pub fn rand01(seed: &mut u64) -> f32 {
    *seed = seed
        .wrapping_mul(6364136223846793005)
        .wrapping_add(1442695040888963407);
    ((*seed >> 11) as f32) / (1u64 << 53) as f32
}

// Перевод координат курсора из NDC [-1..1] в мировые координаты игры.
// Используется при отслеживании мыши: масштаб зависит от зума (map_size)
// и положения камеры (cam_x/cam_y); ось Y в NDC направлена вверх
pub fn ndc_to_world(
    mx: f32,
    my: f32,
    window_size: (f32, f32),
    map_size: f32,
    cam_x: f32,
    cam_y: f32,
) -> (f32, f32) {
    let aspect = window_size.0 / window_size.1;
    let scale = SHADER_SCALE * map_size;
    // X нужно скорректировать на соотношение сторон, чтобы не было растяжения
    let wx = ((mx / window_size.0) * 2.0 - 1.0) * aspect / scale + cam_x;
    let wy = (1.0 - (my / window_size.1) * 2.0) / scale + cam_y;
    (wx, wy)
}

/// Перевод мировых координат камеры (спрайты карты/NPC) в координаты
/// UI-слоя (центр экрана = 0,0). Обратная к паре shader-преобразований:
/// мировой спрайт масштабируется `SHADER_SCALE * map_size`, UI-спрайт —
/// `SHADER_SCALE * ui_scale`, поэтому отношение равно `map_size / ui_scale`
/// и соотношение сторон сокращается.
pub fn world_to_ui(
    wx: f32,
    wy: f32,
    map_size: f32,
    ui_scale: f32,
    cam_x: f32,
    cam_y: f32,
) -> (f32, f32) {
    let k = map_size / ui_scale.max(0.01);
    ((wx - cam_x) * k, (wy - cam_y) * k)
}

/// Масштаб UI, при котором интерфейс с габаритами `half_width_world` ×
/// `half_height_world` (в мировых единицах UI-пространства от центра)
/// целиком помещается в экран при заданном соотношении сторон.
/// Учитываются обе оси: раньше подгонялась только ширина, из-за чего на
/// планшетах и узких экранах крайние кнопки (настройки, режимы, HUD)
/// уезжали за границу. Возвращает значение в диапазоне
/// [UI_MIN_SCALE, 1.0] — на узких экранах интерфейс уменьшается, на широких
/// и квадратных остаётся номинальным (1.0).
pub fn ui_fit_scale(aspect: f32, half_width_world: f32, half_height_world: f32) -> f32 {
    let max_ndc = 0.96;
    // Видимая полуширина = aspect / (SHADER_SCALE * scale),
    // видимая полувысота = 1 / (SHADER_SCALE * scale).
    let fit_width = max_ndc * aspect / (half_width_world * SHADER_SCALE);
    let fit_height = max_ndc / (half_height_world * SHADER_SCALE);
    fit_width
        .min(fit_height)
        .clamp(crate::core::constants::UI_MIN_SCALE, 1.0)
}

/// Видимая полувысота UI-пространства при масштабе `ui_scale`
/// (половина экрана в UI-единицах от центра).
pub fn ui_visible_half_h(ui_scale: f32) -> f32 {
    1.0 / (SHADER_SCALE * ui_scale.max(0.01))
}

/// Вертикальный сдвиг нижней группы UI (хотбар, кнопки, инвентарь):
/// прижимает её нижнюю кромку к нижнему краю экрана с полем UI_EDGE_MARGIN.
/// На узких/планшетных экранах сдвиг отрицательный, на широких — почти ноль.
pub fn ui_bottom_offset(ui_scale: f32) -> f32 {
    use crate::core::constants::{HOTBAR_BOTTOM, UI_EDGE_MARGIN};
    -ui_visible_half_h(ui_scale) + UI_EDGE_MARGIN - HOTBAR_BOTTOM
}

/// Вертикальный сдвиг верхней группы UI (HUD-панель со счётчиками):
/// прижимает её верхнюю кромку к верхнему краю экрана с полем UI_EDGE_MARGIN.
pub fn ui_top_offset(ui_scale: f32) -> f32 {
    use crate::core::constants::{HUD_PANEL_TOP, UI_EDGE_MARGIN};
    ui_visible_half_h(ui_scale) - UI_EDGE_MARGIN - HUD_PANEL_TOP
}
