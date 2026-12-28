// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 EnotCoder

// ========================================================================
//  Система UI: создание/уничтожение визуальных элементов (Panel, Button,
//  Checkbox, Slider) и обработка кликов по ним.
// ========================================================================

use super::components::{Button, Checkbox, Panel, Slider};
use crate::core::constants::*;
use crate::input::platform::InputSource;
use crate::ui::text_renderer::TextRenderer;
use crate::EcsAdapter;
use specs::WorldExt;

// ========================================================================
//  Утилиты для проверки кликов (UI: map_size=1.0, cam_x=0, cam_y=0)
// ========================================================================

/// Переводит координаты курсора из NDC в мировые координаты UI.
/// Использует актуальный масштаб UI из `ui_uniforms`, чтобы хит-тесты
/// совпадали с отрисовкой при любом соотношении сторон и зуме интерфейса.
pub fn ndc_to_ui(mx: f32, my: f32, window_size: (f32, f32)) -> (f32, f32) {
    let size = unsafe { crate::core::init::UI_UNIFORMS.size as f32 };
    crate::core::util::ndc_to_world(mx, my, window_size, size, 0.0, 0.0)
}

/// Проверка попадания точки внутрь прямоугольника с центром (cx, cy).
pub fn is_inside(wx: f32, wy: f32, cx: f32, cy: f32, half_w: f32, half_h: f32) -> bool {
    (wx - cx).abs() < half_w && (wy - cy).abs() < half_h
}

/// true, если левая кнопка мыши нажата и клик пришёлся в заданный прямоугольник.
pub fn is_clicked(
    input: &dyn InputSource,
    window_size: (f32, f32),
    cx: f32,
    cy: f32,
    half_w: f32,
    half_h: f32,
) -> bool {
    if !input.mouse_pressed(winit::event::MouseButton::Left) {
        return false;
    }
    let Some((mx, my)) = input.cursor() else {
        return false;
    };
    let (wx, wy) = ndc_to_ui(mx, my, window_size);
    is_inside(wx, wy, cx, cy, half_w, half_h)
}

// ========================================================================
//  Panel
// ========================================================================

fn create_panel_with_z(
    ecs: &mut EcsAdapter,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    panel: &mut Panel,
    z: f32,
) {
    destroy_panel(ecs, panel);
    let tex = panel.texture.unwrap_or("assets/tex/dev_tools/black.png");
    let ent = ecs.add_ui_sized(panel.x, panel.y, panel.w, panel.h, tex, device, queue);
    ecs.update_transform_z(ent, z);
    ecs.update_sprite_alpha(ent, panel.alpha);
    panel.entity = Some(ent);
}

/// Ставит полупрозрачную прямоугольную подложку с заданными размерами.
/// Перед созданием старая подложка уничтожается.
pub fn create_panel(
    ecs: &mut EcsAdapter,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    panel: &mut Panel,
) {
    create_panel_with_z(ecs, device, queue, panel, Z_UI_PANEL);
}

pub fn create_panel_modal(
    ecs: &mut EcsAdapter,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    panel: &mut Panel,
) {
    create_panel_with_z(ecs, device, queue, panel, Z_UI_MODAL_PANEL);
}

/// Удаляет спрайт подложки из ECS.
pub fn destroy_panel(ecs: &mut EcsAdapter, panel: &mut Panel) {
    if let Some(ent) = panel.entity.take() {
        ecs.delete_entity(ent);
    }
}

// ========================================================================
//  Button
// ========================================================================

fn create_button_with_z(
    ecs: &mut EcsAdapter,
    text_renderer: &mut TextRenderer,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    btn: &mut Button,
    z: f32,
    text_z: f32,
) {
    destroy_button(ecs, btn);
    let tex = btn.texture.unwrap_or(TEX_BUTTON);
    let bg = ecs.add_ui_sized(btn.x, btn.y, btn.w, btn.h, tex, device, queue);
    ecs.update_transform_z(bg, z);
    ecs.update_sprite_scale(bg, btn.hover_scale);
    btn.bg = Some(bg);
    if !btn.label.is_empty() {
        let label = text_renderer.add_text_fit_z(
            ecs,
            device,
            queue,
            &btn.label,
            btn.font_size,
            btn.x,
            btn.y,
            btn.w * 0.7,
            btn.h,
            1.0,
            WHITE,
            text_z,
        );
        btn.text = Some(label);
    }
}

/// Создаёт фон кнопки и текст подписи; старые сущности удаляются.
pub fn create_button(
    ecs: &mut EcsAdapter,
    text_renderer: &mut TextRenderer,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    btn: &mut Button,
) {
    create_button_with_z(ecs, text_renderer, device, queue, btn, Z_UI_CONTROL, Z_UI_TEXT);
}

pub fn create_button_modal(
    ecs: &mut EcsAdapter,
    text_renderer: &mut TextRenderer,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    btn: &mut Button,
) {
    create_button_with_z(ecs, text_renderer, device, queue, btn, Z_UI_MODAL_CONTROL, Z_UI_MODAL_TEXT);
}

/// Удаляет фон и текст кнопки из ECS.
pub fn destroy_button(ecs: &mut EcsAdapter, btn: &mut Button) {
    if let Some(ent) = btn.bg.take() {
        ecs.delete_entity(ent);
    }
    if let Some(ent) = btn.text.take() {
        ecs.delete_entity(ent);
    }
    btn.hover_scale = 1.0;
}

/// true, если клик попал в область кнопки.
pub fn button_clicked(btn: &Button, input: &dyn InputSource, window_size: (f32, f32)) -> bool {
    is_clicked(input, window_size, btn.x, btn.y, btn.w / 2.0, btn.h / 2.0)
}

/// true, если курсор наведён на кнопку.
pub fn button_hovered(btn: &Button, input: &dyn InputSource, window_size: (f32, f32)) -> bool {
    let Some((mx, my)) = input.cursor() else {
        return false;
    };
    let (wx, wy) = ndc_to_ui(mx, my, window_size);
    is_inside(wx, wy, btn.x, btn.y, btn.w / 2.0, btn.h / 2.0)
}

/// Плавно увеличивает кнопку при наведении курсора.
pub fn update_button_hover(
    ecs: &mut EcsAdapter,
    btn: &mut Button,
    input: &dyn InputSource,
    window_size: (f32, f32),
    dt: f64,
) {
    let hovered = button_hovered(btn, input, window_size);
    step_hover_scale(&mut btn.hover_scale, hovered, dt);
    if let Some(ent) = btn.bg {
        ecs.update_sprite_scale(ent, btn.hover_scale);
    }
}

// ========================================================================
//  OutlineButton (прямоугольник с обводкой, без текстуры)
// ========================================================================

fn create_outline_button_with_z(
    ecs: &mut EcsAdapter,
    text_renderer: &mut TextRenderer,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    btn: &mut crate::ui::components::OutlineButton,
    z: f32,
    text_z: f32,
) {
    destroy_outline_button(ecs, btn);
    let t = btn.border_thickness.max(0.001);
    let (x, y, w, h) = (btn.x, btn.y, btn.w, btn.h);

    let fill = ecs.add_ui_solid(x, y, (w - t * 2.0).max(0.0), (h - t * 2.0).max(0.0), btn.fill, device, queue);
    ecs.update_transform_z(fill, z);
    ecs.update_sprite_scale(fill, btn.hover_scale);
    btn.fill_entity = Some(fill);

    let top = ecs.add_ui_solid(x, y + h * 0.5 - t * 0.5, w, t, btn.border, device, queue);
    let bottom = ecs.add_ui_solid(x, y - h * 0.5 + t * 0.5, w, t, btn.border, device, queue);
    let left = ecs.add_ui_solid(x - w * 0.5 + t * 0.5, y, t, (h - t * 2.0).max(0.0), btn.border, device, queue);
    let right = ecs.add_ui_solid(x + w * 0.5 - t * 0.5, y, t, (h - t * 2.0).max(0.0), btn.border, device, queue);
    for ent in [top, bottom, left, right] {
        ecs.update_transform_z(ent, z);
        ecs.update_sprite_scale(ent, btn.hover_scale);
    }
    btn.border_entities = [Some(top), Some(bottom), Some(left), Some(right)];

    if !btn.label.is_empty() {
        let label = text_renderer.add_text_fit_z(
            ecs,
            device,
            queue,
            &btn.label,
            btn.font_size,
            btn.x,
            btn.y,
            btn.w * 0.78,
            btn.h * 0.72,
            1.0,
            WHITE,
            text_z,
        );
        btn.text = Some(label);
    }
}

pub fn create_outline_button(
    ecs: &mut EcsAdapter,
    text_renderer: &mut TextRenderer,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    btn: &mut crate::ui::components::OutlineButton,
) {
    create_outline_button_with_z(ecs, text_renderer, device, queue, btn, Z_UI_CONTROL, Z_UI_TEXT);
}

pub fn create_outline_button_modal(
    ecs: &mut EcsAdapter,
    text_renderer: &mut TextRenderer,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    btn: &mut crate::ui::components::OutlineButton,
) {
    create_outline_button_with_z(ecs, text_renderer, device, queue, btn, Z_UI_MODAL_CONTROL, Z_UI_MODAL_TEXT);
}

pub fn destroy_outline_button(ecs: &mut EcsAdapter, btn: &mut crate::ui::components::OutlineButton) {
    if let Some(ent) = btn.fill_entity.take() { ecs.delete_entity(ent); }
    for slot in &mut btn.border_entities {
        if let Some(ent) = slot.take() { ecs.delete_entity(ent); }
    }
    if let Some(ent) = btn.text.take() { ecs.delete_entity(ent); }
    btn.hover_scale = 1.0;
}

pub fn outline_button_clicked(btn: &crate::ui::components::OutlineButton, input: &dyn InputSource, window_size: (f32, f32)) -> bool {
    is_clicked(input, window_size, btn.x, btn.y, btn.w / 2.0, btn.h / 2.0)
}

pub fn outline_button_hovered(btn: &crate::ui::components::OutlineButton, input: &dyn InputSource, window_size: (f32, f32)) -> bool {
    let Some((mx, my)) = input.cursor() else { return false; };
    let (wx, wy) = ndc_to_ui(mx, my, window_size);
    is_inside(wx, wy, btn.x, btn.y, btn.w / 2.0, btn.h / 2.0)
}

pub fn update_outline_button_hover(
    ecs: &mut EcsAdapter,
    btn: &mut crate::ui::components::OutlineButton,
    input: &dyn InputSource,
    window_size: (f32, f32),
    dt: f64,
) {
    let hovered = outline_button_hovered(btn, input, window_size);
    step_hover_scale(&mut btn.hover_scale, hovered, dt);
    if let Some(ent) = btn.fill_entity { ecs.update_sprite_scale(ent, btn.hover_scale); }
    for ent in btn.border_entities.into_iter().flatten() { ecs.update_sprite_scale(ent, btn.hover_scale); }
}

// ========================================================================
//  Checkbox
// ========================================================================

// Геометрия чекбокса: размер галочки, ширина подписи и зазор между ними.
const CHECKBOX_BOX_SIZE: f32 = 0.4;
const CHECKBOX_TEXT_WIDTH: f32 = 2.5;
const CHECKBOX_TEXT_GAP: f32 = 0.08;

fn create_checkbox_with_z(
    ecs: &mut EcsAdapter,
    text_renderer: &mut TextRenderer,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    checkbox: &mut Checkbox,
    z: f32,
    text_z: f32,
) {
    destroy_checkbox(ecs, checkbox);
    let tex = if checkbox.checked {
        "assets/tex/ui/checkbox/true.png"
    } else {
        "assets/tex/ui/checkbox/false.png"
    };
    let box_ent = ecs.add_ui_sized(
        checkbox.x,
        checkbox.y,
        CHECKBOX_BOX_SIZE,
        CHECKBOX_BOX_SIZE,
        tex,
        device,
        queue,
    );
    ecs.update_transform_z(box_ent, z);
    ecs.update_sprite_scale(box_ent, checkbox.hover_scale);
    let box_key = crate::core::util::sprite_cache_key("ui", tex, [0, 0], [1, 1], 1.0);
    checkbox.box_entity = Some(box_ent);
    checkbox.box_sprite_key = Some(box_key);
    let lx = checkbox.x + CHECKBOX_BOX_SIZE / 2.0 + CHECKBOX_TEXT_GAP + CHECKBOX_TEXT_WIDTH / 2.0;
    let label_ent = text_renderer.add_text_fit_z(
        ecs,
        device,
        queue,
        &checkbox.label,
        checkbox.font_size,
        lx,
        checkbox.y,
        CHECKBOX_TEXT_WIDTH,
        0.9,
        2.0,
        WHITE,
        text_z,
    );
    let label_key = text_renderer.sprite_cache_key_of(ecs, label_ent, text_z);
    checkbox.label_entity = Some(label_ent);
    checkbox.label_sprite_key = label_key;
}

/// Создаёт галочку и подпись; текстура галочки зависит от состояния checked.
/// Ключи спрайтов сохраняются, чтобы корректно очищать кэш.
pub fn create_checkbox(
    ecs: &mut EcsAdapter,
    text_renderer: &mut TextRenderer,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    checkbox: &mut Checkbox,
) {
    create_checkbox_with_z(ecs, text_renderer, device, queue, checkbox, Z_UI_CONTROL, Z_UI_TEXT);
}

pub fn create_checkbox_modal(
    ecs: &mut EcsAdapter,
    text_renderer: &mut TextRenderer,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    checkbox: &mut Checkbox,
) {
    create_checkbox_with_z(ecs, text_renderer, device, queue, checkbox, Z_UI_MODAL_CONTROL, Z_UI_MODAL_TEXT);
}

/// Удаляет сущности и ключи из кэша спрайтов.
pub fn destroy_checkbox(ecs: &mut EcsAdapter, checkbox: &mut Checkbox) {
    if let Some(ent) = checkbox.box_entity.take() {
        ecs.delete_entity(ent);
    }
    if let Some(key) = checkbox.box_sprite_key.take() {
        ecs.sprite_cache.remove(&key);
    }
    let label_path = checkbox.label_entity.and_then(|ent| {
        ecs.world
            .read_storage::<crate::SpriteComponent>()
            .get(ent)
            .map(|sprite| sprite.texture_path.to_string())
    });
    if let Some(ent) = checkbox.label_entity.take() {
        ecs.delete_entity(ent);
    }
    if let Some(key) = checkbox.label_sprite_key.take() {
        match label_path {
            Some(path) => {
                ecs.remove_sprite_if_unused(key, &path, None);
            }
            None => {
                ecs.sprite_cache.remove(&key);
            }
        }
    }
}

/// Пересоздаёт оба спрайта при изменении состояния
pub fn refresh_checkbox(
    ecs: &mut EcsAdapter,
    text_renderer: &mut TextRenderer,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    checkbox: &mut Checkbox,
) {
    create_checkbox(ecs, text_renderer, device, queue, checkbox);
}

/// То же для модальных окон (Settings/Mods): галочка и подпись остаются
/// на верхнем modal-слое после перерисовки.
pub fn refresh_checkbox_modal(
    ecs: &mut EcsAdapter,
    text_renderer: &mut TextRenderer,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    checkbox: &mut Checkbox,
) {
    create_checkbox_with_z(
        ecs,
        text_renderer,
        device,
        queue,
        checkbox,
        Z_UI_MODAL_CONTROL,
        Z_UI_MODAL_TEXT,
    );
}

/// true, если клик пришёлся по галочке (небольшой запас вокруг неё).
pub fn checkbox_clicked(
    checkbox: &Checkbox,
    input: &dyn InputSource,
    window_size: (f32, f32),
) -> bool {
    let half = CHECKBOX_BOX_SIZE / 2.0 + 0.1;
    is_clicked(input, window_size, checkbox.x, checkbox.y, half, half)
}

/// true, если курсор наведён на галочку чекбокса.
pub fn checkbox_hovered(
    checkbox: &Checkbox,
    input: &dyn InputSource,
    window_size: (f32, f32),
) -> bool {
    let Some((mx, my)) = input.cursor() else {
        return false;
    };
    let (wx, wy) = ndc_to_ui(mx, my, window_size);
    is_inside(
        wx,
        wy,
        checkbox.x,
        checkbox.y,
        CHECKBOX_BOX_SIZE / 2.0 + 0.1,
        CHECKBOX_BOX_SIZE / 2.0 + 0.1,
    )
}

// Геометрия hover-анимации: целевой масштаб и скорость сглаживания.
const HOVER_SCALE: f32 = 1.15;
const HOVER_SPEED: f32 = 12.0;

/// Сглаживает масштаб к цели (1.15 при наведении, 1.0 иначе).
fn step_hover_scale(scale: &mut f32, hovered: bool, dt: f64) {
    let target = if hovered { HOVER_SCALE } else { 1.0 };
    let k = (HOVER_SPEED * dt as f32).min(1.0);
    *scale += (target - *scale) * k;
    if (target - *scale).abs() < 0.0001 {
        *scale = target;
    }
}

/// Плавно увеличивает только ту галочку, на которую наведён курсор.
pub fn update_checkbox_hover(
    ecs: &mut EcsAdapter,
    checkbox: &mut Checkbox,
    input: &dyn InputSource,
    window_size: (f32, f32),
    dt: f64,
) {
    let hovered = checkbox_hovered(checkbox, input, window_size);
    step_hover_scale(&mut checkbox.hover_scale, hovered, dt);
    if let Some(ent) = checkbox.box_entity {
        ecs.update_sprite_scale(ent, checkbox.hover_scale);
    }
}

// ========================================================================
//  Slider (горизонтальный)
// ========================================================================

// Геометрия слайдера: толщина дорожки и размер ползунка.
const SLIDER_TRACK_THICKNESS: f32 = 0.12;
const SLIDER_THUMB_SIZE: f32 = 0.35;
const SLIDER_LABEL_Y_OFFSET: f32 = 0.3;

/// X-координата центра ползунка по текущему значению (линейная интерполяция).
pub(crate) fn slider_thumb_x(slider: &Slider) -> f32 {
    let t = (slider.value - slider.min) / (slider.max - slider.min);
    let start = slider.x - slider.width / 2.0 + SLIDER_THUMB_SIZE / 2.0;
    let end = slider.x + slider.width / 2.0 - SLIDER_THUMB_SIZE / 2.0;
    start + (end - start) * t
}

fn create_slider_with_z(
    ecs: &mut EcsAdapter,
    text_renderer: &mut TextRenderer,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    slider: &mut Slider,
    track_z: f32,
    thumb_z: f32,
    text_z: f32,
) {
    destroy_slider(ecs, slider);

    let track = ecs.add_ui_sized(
        slider.x,
        slider.y,
        slider.width,
        SLIDER_TRACK_THICKNESS,
        "assets/tex/ui/slide/main.png",
        device,
        queue,
    );
    ecs.update_transform_z(track, track_z);
    slider.track = Some(track);

    let thumb_x = slider_thumb_x(slider);
    let thumb = ecs.add_ui_sized(
        thumb_x,
        slider.y,
        SLIDER_THUMB_SIZE,
        SLIDER_THUMB_SIZE,
        "assets/tex/ui/slide/point.png",
        device,
        queue,
    );
    ecs.update_transform_z(thumb, thumb_z);
    ecs.update_sprite_scale(thumb, slider.hover_scale);
    slider.thumb = Some(thumb);

    let ly = slider.y + SLIDER_LABEL_Y_OFFSET;
    let label = text_renderer.add_text_fit_z(
        ecs,
        device,
        queue,
        &slider.label,
        slider.font_size,
        slider.x,
        ly,
        1.8,
        0.8,
        2.0,
        WHITE,
        text_z,
    );
    let label_key = text_renderer.sprite_cache_key_of(ecs, label, text_z);
    slider.label_entity = Some(label);
    slider.label_sprite_key = label_key;
}

/// Создаёт дорожку, ползунок и подпись слайдера.
pub fn create_slider(
    ecs: &mut EcsAdapter,
    text_renderer: &mut TextRenderer,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    slider: &mut Slider,
) {
    create_slider_with_z(ecs, text_renderer, device, queue, slider, Z_UI_CONTROL, Z_UI_SCROLL_THUMB, Z_UI_TEXT);
}

pub fn create_slider_modal(
    ecs: &mut EcsAdapter,
    text_renderer: &mut TextRenderer,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    slider: &mut Slider,
) {
    create_slider_with_z(ecs, text_renderer, device, queue, slider, Z_UI_MODAL_CONTROL, Z_UI_MODAL_SCROLL_THUMB, Z_UI_MODAL_TEXT);
}

/// Удаляет дорожку, ползунок, подпись и кэш-ключ слайдера.
pub fn destroy_slider(ecs: &mut EcsAdapter, slider: &mut Slider) {
    if let Some(ent) = slider.track.take() {
        ecs.delete_entity(ent);
    }
    if let Some(ent) = slider.thumb.take() {
        ecs.delete_entity(ent);
    }
    let label_path = slider.label_entity.and_then(|ent| {
        ecs.world
            .read_storage::<crate::SpriteComponent>()
            .get(ent)
            .map(|sprite| sprite.texture_path.to_string())
    });
    if let Some(ent) = slider.label_entity.take() {
        ecs.delete_entity(ent);
    }
    if let Some(key) = slider.label_sprite_key.take() {
        match label_path {
            Some(path) => {
                ecs.remove_sprite_if_unused(key, &path, None);
            }
            None => {
                ecs.sprite_cache.remove(&key);
            }
        }
    }
}

/// Возвращает true, если значение должно обновиться (drag активен)
/// Захват начинается по клику в области дорожки/ползунка.
pub fn slider_drag(slider: &mut Slider, input: &dyn InputSource, window_size: (f32, f32)) -> bool {
    let held = input.mouse_held(winit::event::MouseButton::Left);
    if !held {
        slider.dragging = false;
        return false;
    }
    if !slider.dragging {
        let Some((mx, my)) = input.cursor() else {
            return false;
        };
        let (wx, wy) = ndc_to_ui(mx, my, window_size);
        let half_w = slider.width / 2.0 + 0.2;
        let half_h = SLIDER_THUMB_SIZE / 2.0 + 0.2;
        if (wx - slider.x).abs() > half_w || (wy - slider.y).abs() > half_h {
            return false;
        }
        slider.dragging = true;
    }
    true
}

/// Обновляет позицию thumb по текущему значению; пересоздаёт сущность
pub fn update_slider_thumb(
    ecs: &mut EcsAdapter,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    slider: &mut Slider,
) {
    if let Some(ent) = slider.thumb.take() {
        ecs.delete_entity(ent);
    }
    let thumb_x = slider_thumb_x(slider);
    let thumb = ecs.add_ui_sized(
        thumb_x,
        slider.y,
        SLIDER_THUMB_SIZE,
        SLIDER_THUMB_SIZE,
        "assets/tex/ui/slide/point.png",
        device,
        queue,
    );
    ecs.update_transform_z(thumb, Z_UI_SCROLL_THUMB);
    ecs.update_sprite_scale(thumb, slider.hover_scale);
    slider.thumb = Some(thumb);
}

/// true, если курсор наведён на область дорожки/ползунка слайдера.
pub fn slider_hovered(slider: &Slider, input: &dyn InputSource, window_size: (f32, f32)) -> bool {
    let Some((mx, my)) = input.cursor() else {
        return false;
    };
    let (wx, wy) = ndc_to_ui(mx, my, window_size);
    let half_w = slider.width / 2.0 + 0.2;
    let half_h = SLIDER_THUMB_SIZE / 2.0 + 0.2;
    (wx - slider.x).abs() <= half_w && (wy - slider.y).abs() <= half_h
}

/// Плавно увеличивает только ползунок наведённого слайдера.
pub fn update_slider_hover(
    ecs: &mut EcsAdapter,
    slider: &mut Slider,
    input: &dyn InputSource,
    window_size: (f32, f32),
    dt: f64,
) {
    let hovered = slider_hovered(slider, input, window_size);
    step_hover_scale(&mut slider.hover_scale, hovered, dt);
    if let Some(ent) = slider.thumb {
        ecs.update_sprite_scale(ent, slider.hover_scale);
    }
}
