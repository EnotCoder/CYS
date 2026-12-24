// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 EnotCoder

// ========================================================================
//  Окно достижений и всплывающие уведомления о новых достижениях.
//  Окно показывает все достижения и статус «Получено / Закрыто»;
//  уведомления выводятся по одному вверху экрана и не блокируют ввод.
// ========================================================================

use std::collections::VecDeque;

use specs::Entity;

use crate::core::constants::*;
use crate::input::platform::InputSource;
use crate::ui::anim::{AnimEvent, PanelAnim};
use crate::ui::text_renderer::TextRenderer;
use crate::ui::{
    button_clicked, create_button_modal, create_panel_modal, destroy_button, destroy_panel,
    update_button_hover, Button, Panel,
};
use crate::EcsAdapter;

const PANEL_W: f32 = 8.8;
const PANEL_H: f32 = 6.6;
const TITLE_Y: f32 = 2.82;
const COUNTER_X: f32 = 3.15;
const ROW_W: f32 = 8.1;
const ROW_H: f32 = 0.84;
const ROW_Y_TOP: f32 = 1.82;
const ROW_STEP: f32 = 0.96;
const ROW_NAME_X: f32 = -0.85;
const ROW_NAME_BOX_W: f32 = 5.9;
const ROW_NAME_BOX_H: f32 = 0.42;
const ROW_DESC_BOX_H: f32 = 0.34;
const ROW_STATUS_X: f32 = 3.3;
const ROW_STATUS_BOX_W: f32 = 1.4;
const BACK_Y: f32 = -2.78;
const BACK_W: f32 = 2.4;
const BACK_H: f32 = 0.62;

const TOAST_X: f32 = 0.0;
const TOAST_Y: f32 = 3.76;
const TOAST_W: f32 = 7.0;
const TOAST_H: f32 = 0.62;
const TOAST_TEXT_BOX_W: f32 = 6.6;
const TOAST_TEXT_BOX_H: f32 = 0.52;
const TOAST_FONT_SIZE: f32 = 32.0;
const TOAST_BG_ALPHA: f32 = 0.88;
pub const TOAST_DURATION: f64 = 2.8;
const TOAST_FADE: f64 = 0.25;
const TOAST_GAP: f64 = 0.15;

pub struct AchievementsWindow {
    pub open: bool,
    pub panel: Panel,
    back: Button,
    rows: Vec<RowEntities>,
    texts: Vec<Entity>,
    anim: PanelAnim,
}

struct RowEntities {
    bg: Entity,
    name: Entity,
    desc: Entity,
    status: Entity,
}

impl AchievementsWindow {
    pub fn new() -> Self {
        Self {
            open: false,
            panel: Panel::new(0.0, 0.0, PANEL_W, PANEL_H, 0.85),
            back: Button::new(0.0, BACK_Y, BACK_W, BACK_H, crate::i18n::tr("back")),
            rows: Vec::new(),
            texts: Vec::new(),
            anim: PanelAnim::new(),
        }
    }

    fn collect_entities(&self) -> Vec<Entity> {
        let mut out = Vec::new();
        if let Some(e) = self.panel.entity {
            out.push(e);
        }
        if let Some(e) = self.back.bg {
            out.push(e);
        }
        if let Some(e) = self.back.text {
            out.push(e);
        }
        for row in &self.rows {
            out.push(row.bg);
            out.push(row.name);
            out.push(row.desc);
            out.push(row.status);
        }
        out.extend(self.texts.iter().copied());
        out
    }

    fn destroy_content(&mut self, ecs: &mut EcsAdapter) {
        destroy_panel(ecs, &mut self.panel);
        destroy_button(ecs, &mut self.back);
        for row in self.rows.drain(..) {
            for e in [row.bg, row.name, row.desc, row.status] {
                ecs.delete_entity(e);
            }
        }
        for e in self.texts.drain(..) {
            ecs.delete_entity(e);
        }
    }

    pub fn open(
        &mut self,
        ecs: &mut EcsAdapter,
        text_renderer: &mut TextRenderer,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
    ) {
        if self.open {
            return;
        }
        if self.anim.is_active() {
            self.anim.cancel(ecs);
            self.destroy_content(ecs);
        }
        self.open = true;
        create_panel_modal(ecs, device, queue, &mut self.panel);

        let title = text_renderer.add_text_fit_z(
            ecs,
            device,
            queue,
            crate::i18n::tr("achievements"),
            48.0,
            -0.55,
            TITLE_Y,
            5.6,
            2.0,
            1.0,
            WHITE,
            Z_UI_MODAL_TEXT,
        );
        self.texts.push(title);
        let counter = format!(
            "{}/{}",
            crate::achievements::unlocked_count(),
            crate::achievements::Achievement::ALL.len()
        );
        let counter_ent = text_renderer.add_text_fit_z(
            ecs,
            device,
            queue,
            &counter,
            36.0,
            COUNTER_X,
            TITLE_Y,
            ROW_STATUS_BOX_W,
            1.4,
            1.0,
            GOLD,
            Z_UI_MODAL_TEXT,
        );
        self.texts.push(counter_ent);

        for (i, achievement) in crate::achievements::Achievement::ALL.into_iter().enumerate() {
            let y = ROW_Y_TOP - i as f32 * ROW_STEP;
            let unlocked = crate::achievements::is_unlocked(achievement);
            let row_bg = ecs.add_ui_sized(
                0.0,
                y,
                ROW_W,
                ROW_H,
                "assets/tex/dev_tools/black.png",
                device,
                queue,
            );
            ecs.update_sprite_alpha(row_bg, if unlocked { 0.42 } else { 0.22 });
            ecs.update_transform_z(row_bg, Z_UI_MODAL_CONTROL);

            let name_color = if unlocked { GOLD } else { GRAY };
            let desc_color = if unlocked { WHITE } else { GRAY };
            let name = text_renderer.add_text_fit_z(
                ecs,
                device,
                queue,
                achievement.title(),
                34.0,
                ROW_NAME_X,
                y + 0.18,
                ROW_NAME_BOX_W,
                ROW_NAME_BOX_H,
                1.0,
                name_color,
                Z_UI_MODAL_TEXT,
            );
            let desc = text_renderer.add_text_fit_z(
                ecs,
                device,
                queue,
                achievement.description(),
                23.0,
                ROW_NAME_X,
                y - 0.19,
                ROW_NAME_BOX_W,
                ROW_DESC_BOX_H,
                1.0,
                desc_color,
                Z_UI_MODAL_TEXT,
            );
            let (status_text, status_color) = if unlocked {
                (crate::i18n::tr("ach_unlocked"), GREEN)
            } else {
                (crate::i18n::tr("ach_locked"), GRAY)
            };
            let status = text_renderer.add_text_fit_z(
                ecs,
                device,
                queue,
                status_text,
                28.0,
                ROW_STATUS_X,
                y,
                ROW_STATUS_BOX_W,
                1.0,
                1.0,
                status_color,
                Z_UI_MODAL_TEXT,
            );
            self.rows.push(RowEntities {
                bg: row_bg,
                name,
                desc,
                status,
            });
        }

        self.back.label = crate::i18n::tr("back").to_string();
        create_button_modal(ecs, text_renderer, device, queue, &mut self.back);
        let ents = self.collect_entities();
        self.anim.start_open(ecs, ents);
    }

    pub fn close(&mut self, ecs: &mut EcsAdapter) {
        if !self.open {
            return;
        }
        self.open = false;
        let ents = self.collect_entities();
        self.anim.start_close(ecs, ents);
    }

    pub fn reset(&mut self, ecs: &mut EcsAdapter) {
        self.anim.cancel(ecs);
        self.open = false;
        self.destroy_content(ecs);
    }

    pub fn tick(&mut self, ecs: &mut EcsAdapter, dt: f64) {
        if self.anim.tick(ecs, dt) == AnimEvent::Closed {
            self.destroy_content(ecs);
        }
    }

    pub fn tick_hover(
        &mut self,
        ecs: &mut EcsAdapter,
        input: &dyn InputSource,
        window_size: (f32, f32),
        dt: f64,
    ) {
        if !self.open {
            return;
        }
        update_button_hover(ecs, &mut self.back, input, window_size, dt);
    }

    pub fn back_clicked(&self, input: &dyn InputSource, window_size: (f32, f32)) -> bool {
        self.open && button_clicked(&self.back, input, window_size)
    }
}

struct ActiveToast {
    bg: Entity,
    text: Entity,
    timer: f64,
}

pub struct AchievementToasts {
    active: Option<ActiveToast>,
    queue: VecDeque<crate::achievements::Achievement>,
    wait: f64,
}

impl AchievementToasts {
    pub fn new() -> Self {
        Self {
            active: None,
            queue: VecDeque::new(),
            wait: 0.0,
        }
    }

    /// Сбрасывает только внутреннее состояние (мир ECS уже очищен сценой).
    pub fn clear(&mut self) {
        self.active = None;
        self.queue.clear();
        self.wait = 0.0;
    }

    /// Удаляет активное уведомление и очищает очередь.
    pub fn reset(&mut self, ecs: &mut EcsAdapter) {
        if let Some(toast) = self.active.take() {
            ecs.delete_entity(toast.bg);
            ecs.delete_entity(toast.text);
        }
        self.queue.clear();
        self.wait = 0.0;
    }

    fn spawn(
        &mut self,
        ecs: &mut EcsAdapter,
        text_renderer: &mut TextRenderer,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        achievement: crate::achievements::Achievement,
    ) {
        let bg = ecs.add_ui_sized(
            TOAST_X,
            TOAST_Y,
            TOAST_W,
            TOAST_H,
            "assets/tex/dev_tools/black.png",
            device,
            queue,
        );
        ecs.update_transform_z(bg, Z_UI_TOAST_BG);
        ecs.update_sprite_alpha(bg, 0.0);
        let text = format!(
            "{}: {}",
            crate::i18n::tr("achievement_unlocked"),
            achievement.title()
        );
        let text_ent = text_renderer.add_text_fit_z(
            ecs,
            device,
            queue,
            &text,
            TOAST_FONT_SIZE,
            TOAST_X,
            TOAST_Y,
            TOAST_TEXT_BOX_W,
            TOAST_TEXT_BOX_H,
            1.0,
            GOLD,
            Z_UI_TOAST_TEXT,
        );
        ecs.update_sprite_alpha(text_ent, 0.0);
        self.active = Some(ActiveToast {
            bg,
            text: text_ent,
            timer: 0.0,
        });
    }

    pub fn tick(
        &mut self,
        ecs: &mut EcsAdapter,
        text_renderer: &mut TextRenderer,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        dt: f64,
    ) {
        for achievement in crate::achievements::take_pending() {
            if !self.queue.contains(&achievement) {
                self.queue.push_back(achievement);
            }
        }

        if self.active.is_none() {
            if self.wait > 0.0 {
                self.wait -= dt;
                if self.wait > 0.0 {
                    return;
                }
                self.wait = 0.0;
            }
            if let Some(achievement) = self.queue.pop_front() {
                self.spawn(ecs, text_renderer, device, queue, achievement);
            }
        }

        let Some(toast) = self.active.as_mut() else {
            return;
        };
        toast.timer += dt;
        let elapsed = toast.timer;
        let alpha = if elapsed < TOAST_FADE {
            elapsed / TOAST_FADE
        } else if elapsed > TOAST_DURATION - TOAST_FADE {
            ((TOAST_DURATION - elapsed) / TOAST_FADE).clamp(0.0, 1.0)
        } else {
            1.0
        } as f32;
        ecs.update_sprite_alpha(toast.bg, TOAST_BG_ALPHA * alpha);
        ecs.update_sprite_alpha(toast.text, alpha);

        if elapsed >= TOAST_DURATION {
            let finished = self.active.take().unwrap();
            ecs.delete_entity(finished.bg);
            ecs.delete_entity(finished.text);
            self.wait = TOAST_GAP;
        }
    }
}
