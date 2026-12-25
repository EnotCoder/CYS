// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 EnotCoder

use crate::core::constants::*;
use crate::ui::text_renderer::{TextHandle, TextRenderer};
use crate::EcsAdapter;

// ========================================================================
//  GameHud — игровой интерфейс (надписи поверх карты)
// ========================================================================
//  Управляет текстовыми сущностями HUD: "Loading...", подсказка над
//  объектом, запасы еды, деньги, часы, тултип предмета в инвентаре и
//  инфо-панель. Тексты пересоздаются через set_text только когда их
//  содержимое реально изменилось — так кэш спрайтов не засоряется.

/// Запрос на показ облачка мысли над покупателем под курсором.
pub struct ThoughtBubble {
    pub label: String,
    pub icon: &'static str,
    pub world_pos: (f32, f32),
    pub map_size: f32,
    pub ui_scale: f32,
    pub camera: (f32, f32),
    pub window_size: (f32, f32),
}

pub struct GameHud {
    loading_text: Option<specs::Entity>,
    loading_key: Option<u64>,
    // Подпись "имя: food/max" над наведённым объектом
    object_hover_text: Option<specs::Entity>,
    object_hover_key: Option<u64>,
    // Счётчик еды в углу экрана
    total_food_text: Option<specs::Entity>,
    total_food_key: Option<u64>,
    current_total_food: i32,
    // Кол-во денег в углу экрана
    money_text: Option<specs::Entity>,
    money_key: Option<u64>,
    current_money: i32,
    // Текущее игровое время (день/ночь)
    time_text: Option<specs::Entity>,
    time_key: Option<u64>,
    current_time_string: String,
    time_update_timer: f64,
    last_lang: crate::i18n::Lang,
    // Тултип над ячейкой инвентаря (имя предмета + подложка)
    slot_tooltip_text: Option<specs::Entity>,
    slot_tooltip_text_key: Option<u64>,
    slot_tooltip_bg: Option<specs::Entity>,
    slot_tooltip_bg_key: Option<u64>,
    info_panel: Option<specs::Entity>,
    // Сдвиг верхней группы (HUD-панель и счётчики) для прижатия к верху экрана
    top_dy: f32,
    // Пульс счётчиков денег/еды при изменении значения: таймер пульса
    money_pulse: f64,
    food_pulse: f64,
    // Фейд подсказок: текущая и целевая альфа (1 — показать, 0 — скрыть)
    hover_alpha: f32,
    hover_target: f32,
    tooltip_alpha: f32,
    tooltip_target: f32,
    // Облачко мысли над наведённым покупателем: подложка, иконка и текст
    thought_bg: Option<specs::Entity>,
    thought_bg_key: Option<u64>,
    thought_icon: Option<specs::Entity>,
    thought_icon_key: Option<u64>,
    thought_text: Option<specs::Entity>,
    thought_text_key: Option<u64>,
    thought_alpha: f32,
    thought_target: f32,
}

// Пульс счётчиков денег/еды и фейд подсказок используют общие константы
// Пульс счётчиков денег/еды и фейд подсказок используют общие константы
// UI_PULSE_SECS / UI_FADE_SPEED из src/core/constants.rs.

impl GameHud {
    pub fn new() -> Self {
        GameHud {
            loading_text: None,
            loading_key: None,
            object_hover_text: None,
            object_hover_key: None,
            total_food_text: None,
            total_food_key: None,
            current_total_food: -1,
            money_text: None,
            money_key: None,
            current_money: -1,
            time_text: None,
            time_key: None,
            current_time_string: String::new(),
            time_update_timer: 1.0,
            last_lang: crate::i18n::current(),
            slot_tooltip_text: None,
            slot_tooltip_text_key: None,
            slot_tooltip_bg: None,
            slot_tooltip_bg_key: None,
            info_panel: None,
            top_dy: 0.0,
            money_pulse: 0.0,
            food_pulse: 0.0,
            hover_alpha: 0.0,
            hover_target: 0.0,
            tooltip_alpha: 0.0,
            tooltip_target: 0.0,
            thought_bg: None,
            thought_bg_key: None,
            thought_icon: None,
            thought_icon_key: None,
            thought_text: None,
            thought_text_key: None,
            thought_alpha: 0.0,
            thought_target: 0.0,
        }
    }

    /// Сбрасывает все ссылки на сущности/кэш (вызывается при загрузке уровня).
    /// Сами сущности очищаются миром, здесь мы только забываем ссылки.
    pub fn reset(&mut self, ecs: &mut EcsAdapter) {
        self.clear_thought(ecs);
        self.thought_alpha = 0.0;
        self.thought_target = 0.0;
        self.loading_text = None;
        self.loading_key = None;
        self.object_hover_text = None;
        self.object_hover_key = None;
        self.total_food_text = None;
        self.total_food_key = None;
        self.current_total_food = -1;
        self.money_text = None;
        self.money_key = None;
        self.current_money = -1;
        self.time_text = None;
        self.time_key = None;
        self.current_time_string.clear();
        self.time_update_timer = 1.0;
        self.last_lang = crate::i18n::current();
        self.slot_tooltip_text = None;
        self.slot_tooltip_text_key = None;
        self.slot_tooltip_bg = None;
        self.slot_tooltip_bg_key = None;
        self.info_panel = None;
        self.money_pulse = 0.0;
        self.food_pulse = 0.0;
        self.hover_alpha = 0.0;
        self.hover_target = 0.0;
        self.tooltip_alpha = 0.0;
        self.tooltip_target = 0.0;
    }

    // ====================================================================
    //  Загрузка
    // ====================================================================

    /// Показывает надпись "Loading..." в центре экрана
    pub fn show_loading(
        &mut self,
        ecs: &mut EcsAdapter,
        text_renderer: &mut TextRenderer,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
    ) {
        let (entity, key) = text_renderer.set_text(
            ecs,
            device,
            queue,
            self.loading_text,
            self.loading_key,
            crate::i18n::tr("loading"),
            64.0,
            0.0,
            0.0,
            4.0,
            2.0,
            GRAY,
        );
        self.loading_text = entity;
        self.loading_key = key;
    }

    /// Убирает надпись "Loading..." по завершении загрузки
    pub fn hide_loading(&mut self, ecs: &mut EcsAdapter) {
        if let Some(entity) = self.loading_text.take() {
            ecs.delete_entity(entity);
        }
        if let Some(key) = self.loading_key.take() {
            ecs.sprite_cache.remove(&key);
        }
    }

    /// Создаёт полупрозрачную тёмную панель-подложку (угол экрана)
    pub fn create_info_panel(
        &mut self,
        ecs: &mut EcsAdapter,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
    ) {
        let panel = ecs.add_ui_sized(
            HUD_PANEL_X,
            HUD_PANEL_Y + self.top_dy,
            HUD_PANEL_W,
            HUD_PANEL_H,
            "assets/tex/dev_tools/black.png",
            device,
            queue,
        );
        ecs.update_transform_z(panel, Z_UI_PANEL);
        ecs.update_sprite_alpha(panel, 0.5);
        self.info_panel = Some(panel);
    }

    /// Задаёт сдвиг верхней группы HUD (прижатие к верхнему краю экрана).
    pub fn set_top_offset(&mut self, dy: f32) {
        self.top_dy = dy;
    }

    /// Переставляет уже созданные элементы HUD по актуальному сдвигу.
    pub fn apply_layout(&mut self, ecs: &mut EcsAdapter) {
        let dy = self.top_dy;
        if let Some(e) = self.info_panel {
            ecs.update_transform_position(e, HUD_PANEL_X, HUD_PANEL_Y + dy);
        }
        if let Some(e) = self.total_food_text {
            ecs.update_transform_position(e, HUD_FOOD_X, HUD_FOOD_Y + dy);
        }
        if let Some(e) = self.money_text {
            ecs.update_transform_position(e, HUD_MONEY_X, HUD_MONEY_Y + dy);
        }
        if let Some(e) = self.time_text {
            ecs.update_transform_position(e, HUD_TIME_X, HUD_TIME_Y + dy);
        }
    }

    // ====================================================================
    //  Обновление текста по кадрам
    // ====================================================================

    /// Показывает/скрывает подсказку над наведённым объектом.
    /// Появление/скрытие плавное: альфа меняется в tick().
    pub fn update_hover(
        &mut self,
        ecs: &mut EcsAdapter,
        text_renderer: &mut TextRenderer,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        hovered: Option<(i32, i32, String)>,
    ) {
        match hovered {
            Some((food, max, name)) => {
                let name = crate::i18n::item_name(&name);
                let text = format!("{}: {}/{}", name, food, max);
                let handle = text_renderer.set_text_fit_z(
                    ecs,
                    device,
                    queue,
                    crate::ui::text_renderer::TextHandle::new(self.object_hover_text, self.object_hover_key),
                    &text,
                    48.0,
                    0.0,
                    -3.0,
                    2.0,
                    1.0,
                    1.0,
                    WHITE,
                    crate::core::constants::Z_UI_TOOLTIP_TEXT,
                );
                self.object_hover_text = handle.entity;
                self.object_hover_key = handle.key;
                // Только начали показывать — стартуем с нулевой прозрачности.
                if let Some(e) = handle.entity {
                    ecs.update_sprite_alpha(e, self.hover_alpha);
                }
                self.hover_target = 1.0;
            }
            None => {
                // Не удаляем сразу: tick() плавно гасит альфу и удаляет у цели.
                self.hover_target = 0.0;
            }
        }
    }

    /// Плавное появление/скрытие подсказки над объектом (вызывается каждый кадр).
    fn tick_hover(&mut self, ecs: &mut EcsAdapter, dt: f64) {
        let step = UI_FADE_SPEED * dt as f32;
        if self.hover_target > self.hover_alpha {
            self.hover_alpha = (self.hover_alpha + step).min(self.hover_target);
        } else if self.hover_alpha > self.hover_target {
            self.hover_alpha = (self.hover_alpha - step * 0.7).max(self.hover_target);
        }
        if let Some(entity) = self.object_hover_text {
            ecs.update_sprite_alpha(entity, self.hover_alpha);
            // Достигли нуля — полностью скрываем и чистим спрайт из кэша.
            if self.hover_target == 0.0 && self.hover_alpha <= 0.01 {
                self.object_hover_text = None;
                ecs.delete_entity(entity);
                if let Some(key) = self.object_hover_key.take() {
                    ecs.sprite_cache.remove(&key);
                }
            }
        }
    }

    /// Обновляет счётчики еды и денег, только если они изменились.
    /// При изменении значения запускается пульс (кнопка «подпрыгивает»).
    pub fn update_stats(
        &mut self,
        ecs: &mut EcsAdapter,
        text_renderer: &mut TextRenderer,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        total_food: i32,
        money: i32,
    ) {
        let lang = crate::i18n::current();
        let lang_changed = lang != self.last_lang;
        if total_food != self.current_total_food || lang_changed {
            self.current_total_food = total_food;
            self.food_pulse = UI_PULSE_SECS;
            let text = format!("{}: {}", crate::i18n::tr("food"), total_food);
            let (entity, key) = text_renderer.set_text(
                ecs,
                device,
                queue,
                self.total_food_text,
                self.total_food_key,
                &text,
                HUD_TEXT_FONT_SIZE,
                HUD_FOOD_X,
                HUD_FOOD_Y + self.top_dy,
                HUD_TEXT_WIDTH,
                HUD_TEXT_OUTLINE,
                WHITE,
            );
            self.total_food_text = entity;
            self.total_food_key = key;
        }
        if money != self.current_money || lang_changed {
            self.current_money = money;
            self.money_pulse = UI_PULSE_SECS;
            let text = format!("{}: {}", crate::i18n::tr("money"), money);
            let (entity, key) = text_renderer.set_text(
                ecs,
                device,
                queue,
                self.money_text,
                self.money_key,
                &text,
                HUD_TEXT_FONT_SIZE,
                HUD_MONEY_X,
                HUD_MONEY_Y + self.top_dy,
                HUD_TEXT_WIDTH,
                HUD_TEXT_OUTLINE,
                WHITE,
            );
            self.money_text = entity;
            self.money_key = key;
        }
    }

    /// Пульс счётчиков: прозрачность плавно 1.0 → 0.55 → 1.0 (вызывается каждый кадр).
    /// Используем альфу, а не масштаб: текст-спрайты нельзя пересоздать из пути,
    /// а альфа не участвует в ключе кэша спрайтов.
    fn tick_stats_pulse(&mut self, ecs: &mut EcsAdapter, dt: f64) {
        if self.money_pulse > 0.0 {
            self.money_pulse -= dt;
            let p = 1.0 - (self.money_pulse / UI_PULSE_SECS).clamp(0.0, 1.0);
            let alpha = 1.0 - 0.45 * (std::f32::consts::PI * p as f32).sin();
            if let Some(e) = self.money_text {
                ecs.update_sprite_alpha(e, alpha);
            }
        } else if let Some(e) = self.money_text {
            ecs.update_sprite_alpha(e, 1.0);
        }
        if self.food_pulse > 0.0 {
            self.food_pulse -= dt;
            let p = 1.0 - (self.food_pulse / UI_PULSE_SECS).clamp(0.0, 1.0);
            let alpha = 1.0 - 0.45 * (std::f32::consts::PI * p as f32).sin();
            if let Some(e) = self.total_food_text {
                ecs.update_sprite_alpha(e, alpha);
            }
        } else if let Some(e) = self.total_food_text {
            ecs.update_sprite_alpha(e, 1.0);
        }
    }

    /// Обновляет часы. Перерисовка выполняется не чаще раза в секунду,
    /// чтобы строка времени не мигала и не спамила кэш.
    pub fn update_time(
        &mut self,
        ecs: &mut EcsAdapter,
        text_renderer: &mut TextRenderer,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        time_str: &str,
        dt: f64,
    ) {
        self.time_update_timer += dt;
        let lang = crate::i18n::current();
        let lang_changed = lang != self.last_lang;
        if (time_str != self.current_time_string || lang_changed) && (self.time_update_timer >= 1.0 || lang_changed) {
            self.time_update_timer = 0.0;
            self.current_time_string = time_str.to_string();
            let text = format!("{}: {}", crate::i18n::tr("time"), time_str);
            let (entity, key) = text_renderer.set_text(
                ecs,
                device,
                queue,
                self.time_text,
                self.time_key,
                &text,
                HUD_TEXT_FONT_SIZE,
                HUD_TIME_X,
                HUD_TIME_Y + self.top_dy,
                HUD_TEXT_WIDTH,
                HUD_TEXT_OUTLINE,
                WHITE,
            );
            self.time_text = entity;
            self.time_key = key;
            self.last_lang = lang;
        }
    }

    /// Показывает/скрывает тултип с названием предмета над ячейкой инвентаря.
    /// Подложка создаётся один раз под размер текста, далее только двигается.
    /// Появление/скрытие плавное через альфу в tick_tooltip().
    pub fn update_slot_tooltip(
        &mut self,
        ecs: &mut EcsAdapter,
        text_renderer: &mut TextRenderer,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        tooltip: Option<(String, i32, f32, f32)>,
    ) {
        match tooltip {
            Some((name, price, tx, ty)) => {
                let display_name = crate::i18n::item_name(&name);
                // Имя объекта + его цена в одной строке (многострочность не поддерживается).
                let label = format!("{} — {}", display_name, price);
                let char_w = 0.14;
                let text_w = (label.len() as f32).max(1.0) * char_w;
                let (_, text_h) =
                    text_renderer.text_world_size(&label, FONT_SIZE_TOOLTIP, text_w, 1.0, WHITE);
                // Подложка чуть больше текста по обеим осям
                let pad_x = 0.10;
                let pad_y = 0.04;
                let bg_w = text_w + pad_x * 2.0;
                let bg_h = text_h + pad_y * 2.0;

                // Ключ кэша уникален для каждого размера подложки
                let bg_unique = format!("assets/tex/dev_tools/black.png@{bg_w:.2}x{bg_h:.2}");
                let bg_key =
                    crate::core::util::sprite_cache_key("ui", &bg_unique, [0, 0], [1, 1], 1.0);
                if self.slot_tooltip_bg_key != Some(bg_key) {
                    // Размер изменился — пересоздаём подложку
                    if let Some(old) = self.slot_tooltip_bg.take() {
                        ecs.delete_entity(old);
                    }
                    if let Some(old_key) = self.slot_tooltip_bg_key.take() {
                        ecs.sprite_cache.remove(&old_key);
                    }
                    let bg_ent = ecs.add_ui_sized(
                        tx,
                        ty,
                        bg_w,
                        bg_h,
                        "assets/tex/dev_tools/black.png",
                        device,
                        queue,
                    );
                    // Подложка выше инвентаря и хотбара, но ниже панелей/окон
                    // и самого текста тултипа — см. Z_UI_TOOLTIP_*.
                    ecs.update_transform_z(bg_ent, crate::core::constants::Z_UI_TOOLTIP_BG);
                    ecs.update_sprite_alpha(bg_ent, self.tooltip_alpha * 0.5);
                    self.slot_tooltip_bg = Some(bg_ent);
                    self.slot_tooltip_bg_key = Some(bg_key);
                } else if let Some(entity) = self.slot_tooltip_bg {
                    // Размер тот же — просто переносим подложку к курсору
                    ecs.update_transform_position(entity, tx, ty);
                }

                let (entity, key) = text_renderer.set_text(
                    ecs,
                    device,
                    queue,
                    self.slot_tooltip_text,
                    self.slot_tooltip_text_key,
                    &label,
                    FONT_SIZE_TOOLTIP,
                    tx,
                    ty,
                    text_w,
                    1.0,
                    WHITE,
                );
                if let Some(e) = entity {
                    // Текст тултипа — поверх подложки и всех прочих UI-элементов.
                    ecs.update_transform_z(e, crate::core::constants::Z_UI_TOOLTIP_TEXT);
                    ecs.update_sprite_alpha(e, self.tooltip_alpha);
                }
                self.slot_tooltip_text = entity;
                self.slot_tooltip_text_key = key;
                self.tooltip_target = 1.0;
            }
            None => {
                // Не удаляем сразу: tick_tooltip() плавно гасит альфу и удаляет.
                self.tooltip_target = 0.0;
            }
        }
    }

    /// Плавное появление/скрытие тултипа инвентаря (вызывается каждый кадр).
    fn tick_tooltip(&mut self, ecs: &mut EcsAdapter, dt: f64) {
        let step = UI_FADE_SPEED * dt as f32;
        if self.tooltip_target > self.tooltip_alpha {
            self.tooltip_alpha = (self.tooltip_alpha + step).min(self.tooltip_target);
        } else if self.tooltip_alpha > self.tooltip_target {
            self.tooltip_alpha = (self.tooltip_alpha - step * 0.7).max(self.tooltip_target);
        }
        if let Some(entity) = self.slot_tooltip_text {
            ecs.update_sprite_alpha(entity, self.tooltip_alpha);
        }
        if let Some(entity) = self.slot_tooltip_bg {
            ecs.update_sprite_alpha(entity, self.tooltip_alpha * 0.5);
        }
        // Полностью скрыт — удаляем текст, подложку и ключи из кэша.
        if self.tooltip_target == 0.0 && self.tooltip_alpha <= 0.01 {
            if let Some(entity) = self.slot_tooltip_text.take() {
                ecs.delete_entity(entity);
            }
            if let Some(key) = self.slot_tooltip_text_key.take() {
                ecs.sprite_cache.remove(&key);
            }
            if let Some(entity) = self.slot_tooltip_bg.take() {
                ecs.delete_entity(entity);
            }
            if let Some(key) = self.slot_tooltip_bg_key.take() {
                ecs.sprite_cache.remove(&key);
            }
        }
    }

    fn ui_sized_key(texture_path: &str, width: f32, height: f32) -> u64 {
        let unique = format!("{}@{:.2}x{:.2}", texture_path, width, height);
        crate::core::util::sprite_cache_key("ui", &unique, [0, 0], [1, 1], 1.0)
    }

    fn clear_thought(&mut self, ecs: &mut EcsAdapter) {
        if let Some(entity) = self.thought_bg.take() {
            ecs.delete_entity(entity);
        }
        if let Some(key) = self.thought_bg_key.take() {
            ecs.sprite_cache.remove(&key);
        }
        if let Some(entity) = self.thought_icon.take() {
            ecs.delete_entity(entity);
        }
        if let Some(key) = self.thought_icon_key.take() {
            ecs.sprite_cache.remove(&key);
        }
        if let Some(entity) = self.thought_text.take() {
            ecs.delete_entity(entity);
        }
        if let Some(key) = self.thought_text_key.take() {
            ecs.sprite_cache.remove(&key);
        }
    }

    /// Показывает/скрывает облачко мысли над наведённым покупателем.
    /// Появление и исчезновение плавные (альфа в tick_thought).
    pub fn update_npc_thought(
        &mut self,
        ecs: &mut EcsAdapter,
        text_renderer: &mut TextRenderer,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        bubble: Option<ThoughtBubble>,
    ) {
        let Some(b) = bubble else {
            self.thought_target = 0.0;
            return;
        };

        let (ux, uy) = crate::core::util::world_to_ui(
            b.world_pos.0,
            b.world_pos.1 + NPC_HIT_HALF,
            b.map_size,
            b.ui_scale,
            b.camera.0,
            b.camera.1,
        );
        let aspect = if b.window_size.1 > 0.0 {
            b.window_size.0 / b.window_size.1
        } else {
            1.0
        };
        let half_h = 1.0 / (SHADER_SCALE * b.ui_scale.max(0.01));
        let half_w = aspect * half_h;

        let font_size = 30.0;
        let max_text_w = 4.4;
        let (text_w, text_h) =
            text_renderer.text_world_size(&b.label, font_size, max_text_w, 1.0, WHITE);
        let icon_size = 1.25;
        let gap = 0.12;
        let total_w = icon_size * 0.95 + gap + text_w;
        let margin = 0.12;

        let mut center_x = ux;
        let min_x = -half_w + total_w * 0.5 + margin;
        let max_x = half_w - total_w * 0.5 - margin;
        if min_x <= max_x {
            center_x = center_x.clamp(min_x, max_x);
        }
        let center_y = (uy + 0.85).clamp(-half_h + 0.95, half_h - 0.95);

        let icon_x = center_x - total_w * 0.5 + icon_size * 0.475;
        let text_x = center_x + total_w * 0.5 - text_w * 0.5;
        let bg_w = text_w + 0.26;
        let bg_h = (text_h + 0.16).max(0.5);

        let bg_key = Self::ui_sized_key("assets/tex/dev_tools/black.png", bg_w, bg_h);
        if self.thought_bg_key != Some(bg_key) {
            if let Some(old) = self.thought_bg.take() {
                ecs.delete_entity(old);
            }
            if let Some(old_key) = self.thought_bg_key.take() {
                ecs.sprite_cache.remove(&old_key);
            }
            let entity = ecs.add_ui_sized(
                text_x,
                center_y,
                bg_w,
                bg_h,
                "assets/tex/dev_tools/black.png",
                device,
                queue,
            );
            ecs.update_transform_z(entity, Z_UI_THOUGHT_BG);
            ecs.update_sprite_alpha(entity, self.thought_alpha * 0.72);
            self.thought_bg = Some(entity);
            self.thought_bg_key = Some(bg_key);
        } else if let Some(entity) = self.thought_bg {
            ecs.update_transform_position(entity, text_x, center_y);
        }

        let icon_key = Self::ui_sized_key(b.icon, icon_size, icon_size);
        if self.thought_icon_key != Some(icon_key) {
            if let Some(old) = self.thought_icon.take() {
                ecs.delete_entity(old);
            }
            if let Some(old_key) = self.thought_icon_key.take() {
                ecs.sprite_cache.remove(&old_key);
            }
            let entity = ecs.add_ui_sized(
                icon_x,
                center_y,
                icon_size,
                icon_size,
                b.icon,
                device,
                queue,
            );
            ecs.update_transform_z(entity, Z_UI_THOUGHT_ICON);
            ecs.update_sprite_alpha(entity, self.thought_alpha);
            self.thought_icon = Some(entity);
            self.thought_icon_key = Some(icon_key);
        } else if let Some(entity) = self.thought_icon {
            ecs.update_transform_position(entity, icon_x, center_y);
        }

        let handle = text_renderer.set_text_fit_z(
            ecs,
            device,
            queue,
            TextHandle::new(self.thought_text, self.thought_text_key),
            &b.label,
            font_size,
            text_x,
            center_y,
            bg_w,
            bg_h,
            1.0,
            WHITE,
            Z_UI_THOUGHT_TEXT,
        );
        if let Some(entity) = handle.entity {
            ecs.update_sprite_alpha(entity, self.thought_alpha);
        }
        self.thought_text = handle.entity;
        self.thought_text_key = handle.key;
        self.thought_target = 1.0;
    }

    /// Плавное появление/скрытие облачка мысли.
    fn tick_thought(&mut self, ecs: &mut EcsAdapter, dt: f64) {
        let step = UI_FADE_SPEED * dt as f32;
        if self.thought_target > self.thought_alpha {
            self.thought_alpha = (self.thought_alpha + step).min(self.thought_target);
        } else if self.thought_alpha > self.thought_target {
            self.thought_alpha = (self.thought_alpha - step * 0.7).max(self.thought_target);
        }
        if let Some(entity) = self.thought_bg {
            ecs.update_sprite_alpha(entity, self.thought_alpha * 0.72);
        }
        if let Some(entity) = self.thought_icon {
            ecs.update_sprite_alpha(entity, self.thought_alpha);
        }
        if let Some(entity) = self.thought_text {
            ecs.update_sprite_alpha(entity, self.thought_alpha);
        }
        if self.thought_target == 0.0 && self.thought_alpha <= 0.01 {
            self.thought_alpha = 0.0;
            self.clear_thought(ecs);
        }
    }

    /// Ежекадровый тик анимаций HUD: пульсы счётчиков и фейды подсказок.
    pub fn tick(&mut self, ecs: &mut EcsAdapter, dt: f64) {
        self.tick_stats_pulse(ecs, dt);
        self.tick_hover(ecs, dt);
        self.tick_tooltip(ecs, dt);
        self.tick_thought(ecs, dt);
    }
}
