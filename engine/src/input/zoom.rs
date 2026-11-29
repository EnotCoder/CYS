// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 EnotCoder

// ========================================================================
//  handle_zoom — зум камеры колёсиком мыши или клавишами K/L
//  в диапазоне [ZOOM_MIN, ZOOM_MAX] с шагом из настроек.
// ========================================================================

use crate::core::constants::*;
use crate::input::platform::InputSource;
use winit::keyboard::KeyCode;

// Приближение/отдаление камеры: колесо мыши или клавиши K/L
// Зум ограничен диапазоном [ZOOM_MIN, ZOOM_MAX], шаг задаётся извне
pub fn handle_zoom(input: &dyn InputSource, current: f32, zoom_step: f32) -> f32 {
    handle_zoom_with_max(input, current, zoom_step, ZOOM_MAX)
}

/// Как `handle_zoom`, но с собственным потолком приближения.
/// Используется маленькими уровнями, которые нельзя приближать дальше
/// заданного масштаба; отдаление до `ZOOM_MIN` остаётся доступным.
pub fn handle_zoom_with_max(
    input: &dyn InputSource,
    current: f32,
    zoom_step: f32,
    max: f32,
) -> f32 {
    let max = max.clamp(ZOOM_MIN, ZOOM_MAX);
    let scroll = input.scroll_diff();
    // Колесо вверх — приближение (не выше максимума уровня)
    if scroll.1 > 0.0 && current < max {
        return (current + zoom_step).min(max);
    }
    // Колесо вниз — отдаление (не ниже минимума)
    if scroll.1 < 0.0 && current > ZOOM_MIN {
        return (current - zoom_step).max(ZOOM_MIN);
    }
    // Клавишная альтернатива колесу
    if input.key_pressed(KeyCode::KeyK) && current < max {
        return (current + zoom_step).min(max);
    }
    if input.key_pressed(KeyCode::KeyL) && current > ZOOM_MIN {
        return (current - zoom_step).max(ZOOM_MIN);
    }
    // Никакого изменения — возвращаем текущее значение
    current
}
