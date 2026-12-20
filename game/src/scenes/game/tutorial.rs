// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 EnotCoder

// ========================================================================
//  Interactive tutorial: compact card with 4 goals, no pause.
//  Auto-advances when the player actually completes each step.
// ========================================================================

use crate::core::constants::*;
use crate::ui::text_renderer::TextRenderer;
use crate::EcsAdapter;
use specs::Entity;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    PlaceBox,
    TakeFood,
    FillRack,
    PlaceCassa,
    Done,
}

impl Step {
    pub fn index(self) -> usize {
        match self {
            Step::PlaceBox => 0,
            Step::TakeFood => 1,
            Step::FillRack => 2,
            Step::PlaceCassa => 3,
            Step::Done => 4,
        }
    }
}

struct StepDef {
    icon: &'static str,
    title_key: &'static str,
    hint_key: &'static str,
}

const STEPS: [StepDef; 4] = [
    StepDef {
        icon: "assets/tex/ui/icon_slots/icon_slots_object/regular/box.png",
        title_key: "tut_place_box",
        hint_key: "tut_place_box_hint",
    },
    StepDef {
        icon: "assets/tex/ui/icon_slots/icon_slots_object/regular/box.png",
        title_key: "tut_take_food",
        hint_key: "tut_take_food_hint",
    },
    StepDef {
        icon: "assets/tex/ui/icon_slots/icon_slots_object/regular/rack.png",
        title_key: "tut_fill_rack",
        hint_key: "tut_fill_rack_hint",
    },
    StepDef {
        icon: "assets/tex/ui/icon_slots/icon_slots_object/regular/cassa.png",
        title_key: "tut_place_cassa",
        hint_key: "tut_place_cassa_hint",
    },
];

// Card layout (UI coords). Placed below the HUD panel to avoid overlap.
const CARD_X: f32 = 5.2;
const CARD_Y: f32 = -0.2;
const CARD_W: f32 = 5.4;
const CARD_H: f32 = 2.4;
const ICON_X: f32 = 3.1;
const ICON_Y: f32 = 0.15;
const ICON_SIZE: f32 = 0.75;
const TEXT_X: f32 = 5.7;
const TITLE_Y: f32 = 0.45;
const HINT_Y: f32 = -0.15;
const TEXT_W: f32 = 3.9;
const PROGRESS_X: f32 = 5.7;
const PROGRESS_Y: f32 = -0.75;
const SKIP_X: f32 = 6.9;
const SKIP_Y: f32 = -1.05;
const HIDE_X: f32 = 4.8;
const HIDE_Y: f32 = -1.05;
const BTN_W: f32 = 1.5;
const BTN_H: f32 = 0.45;

pub struct Tutorial {
    visible: bool,
    done: bool,
    dismissed: bool,
    step: Step,
    // card entities
    panel: Option<Entity>,
    icon: Option<Entity>,
    title: Option<Entity>,
    hint: Option<Entity>,
    progress: Option<Entity>,
    skip_bg: Option<Entity>,
    skip_label: Option<Entity>,
    hide_bg: Option<Entity>,
    hide_label: Option<Entity>,
    // animation
    anim_t: f32,
    // track shown content to avoid redundant text rebuilds
    shown_step: Option<Step>,
    shown_lang: crate::i18n::Lang,
}

impl Tutorial {
    pub fn new() -> Self {
        Self {
            visible: false,
            done: false,
            dismissed: false,
            step: Step::PlaceBox,
            panel: None,
            icon: None,
            title: None,
            hint: None,
            progress: None,
            skip_bg: None,
            skip_label: None,
            hide_bg: None,
            hide_label: None,
            anim_t: 0.0,
            shown_step: None,
            shown_lang: crate::i18n::current(),
        }
    }

    pub fn is_visible(&self) -> bool {
        self.visible
    }

    pub fn is_done(&self) -> bool {
        self.done
    }

    pub fn set_done(&mut self, done: bool) {
        self.done = done;
        self.dismissed = done;
    }

    pub fn is_dismissed(&self) -> bool {
        self.dismissed
    }

    pub fn current_step(&self) -> Step {
        self.step
    }

    /// Show tutorial (fresh or reopened from settings).
    pub fn show(&mut self) {
        if self.done || self.step == Step::Done {
            self.done = false;
            self.step = Step::PlaceBox;
            self.shown_step = None;
        }
        self.dismissed = false;
        self.visible = true;
        self.anim_t = 0.0;
    }

    pub fn hide(&mut self, ecs: &mut EcsAdapter) {
        self.visible = false;
        self.dismissed = true;
        self.destroy(ecs);
    }

    pub fn skip(&mut self, ecs: &mut EcsAdapter) {
        self.done = true;
        self.dismissed = true;
        self.visible = false;
        self.step = Step::Done;
        self.destroy(ecs);
    }

    pub fn complete(&mut self) {
        // final step done -> close immediately
        self.step = Step::Done;
        self.done = true;
        self.dismissed = true;
        self.visible = false;
    }

    /// Advance to a specific step (used for auto-skip of already satisfied steps).
    pub fn set_step(&mut self, step: Step) {
        if self.step != step {
            self.step = step;
            self.shown_step = None;
        }
    }

    pub fn skip_hit(&self, wx: f32, wy: f32) -> bool {
        self.visible
            && self.step != Step::Done
            && (wx - SKIP_X).abs() <= BTN_W / 2.0
            && (wy - SKIP_Y).abs() <= BTN_H / 2.0
    }

    pub fn hide_hit(&self, wx: f32, wy: f32) -> bool {
        self.visible
            && self.step != Step::Done
            && (wx - HIDE_X).abs() <= BTN_W / 2.0
            && (wy - HIDE_Y).abs() <= BTN_H / 2.0
    }

    /// Returns true if click was consumed by tutorial buttons.
    pub fn handle_click(&mut self, ecs: &mut EcsAdapter, wx: f32, wy: f32) -> bool {
        if !self.visible || self.step == Step::Done {
            return false;
        }
        if self.skip_hit(wx, wy) {
            self.skip(ecs);
            crate::audio::play("click");
            return true;
        }
        if self.hide_hit(wx, wy) {
            // hide for now but keep progress (not marked done) so it can be reopened
            self.hide(ecs);
            crate::audio::play("click");
            return true;
        }
        false
    }

    fn destroy(&mut self, ecs: &mut EcsAdapter) {
        for e in [
            self.panel.take(),
            self.icon.take(),
            self.title.take(),
            self.hint.take(),
            self.progress.take(),
            self.skip_bg.take(),
            self.skip_label.take(),
            self.hide_bg.take(),
            self.hide_label.take(),
        ]
        .into_iter()
        .flatten()
        {
            ecs.delete_entity(e);
        }
        self.shown_step = None;
    }

    /// Ensure card entities exist and match current step.
    pub fn sync(
        &mut self,
        ecs: &mut EcsAdapter,
        tr: &mut TextRenderer,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
    ) {
        if !self.visible {
            if self.panel.is_some() {
                self.destroy(ecs);
            }
            return;
        }

        let lang = crate::i18n::current();
        let needs_rebuild =
            self.panel.is_none() || self.shown_step != Some(self.step) || self.shown_lang != lang;
        if !needs_rebuild {
            return;
        }
        // Keep the pop-in animation when only the language or step changed.
        let had_card = self.panel.is_some();
        self.destroy(ecs);

        let panel = ecs.add_ui_sized(
            CARD_X,
            CARD_Y,
            CARD_W,
            CARD_H,
            "assets/tex/dev_tools/black.png",
            device,
            queue,
        );
        ecs.update_sprite_alpha(panel, 0.82);
        ecs.update_transform_z(panel, Z_UI_TOOLTIP_BG);
        self.panel = Some(panel);

        let (title_text, hint_text, icon_path, progress_text, title_color) =
            if self.step == Step::Done {
                (
                    crate::i18n::tr("tut_done").to_string(),
                    crate::i18n::tr("tut_done_hint").to_string(),
                    "assets/tex/ui/icon_slots/icon_slots_object/regular/cassa.png".to_string(),
                    format!("4/4  {}", crate::i18n::tr("done")),
                    GREEN,
                )
            } else {
                let i = self.step.index();
                let def = &STEPS[i];
                (
                    crate::i18n::tr(def.title_key).to_string(),
                    crate::i18n::tr(def.hint_key).to_string(),
                    def.icon.to_string(),
                    format!("{}/4", i + 1),
                    GOLD,
                )
            };

        let icon = ecs.add_ui_sized(
            ICON_X, ICON_Y, ICON_SIZE, ICON_SIZE, &icon_path, device, queue,
        );
        ecs.update_transform_z(icon, Z_UI_TOOLTIP_TEXT);
        self.icon = Some(icon);

        let title = tr.add_text_fit_z(
            ecs,
            device,
            queue,
            &title_text,
            36.0,
            TEXT_X,
            TITLE_Y,
            TEXT_W,
            1.2,
            1.0,
            title_color,
            Z_UI_TOOLTIP_TEXT,
        );
        ecs.update_transform_z(title, Z_UI_TOOLTIP_TEXT);
        self.title = Some(title);

        let hint = tr.add_text_fit_z(
            ecs,
            device,
            queue,
            &hint_text,
            24.0,
            TEXT_X,
            HINT_Y,
            TEXT_W,
            1.0,
            1.0,
            WHITE,
            Z_UI_TOOLTIP_TEXT,
        );
        ecs.update_transform_z(hint, Z_UI_TOOLTIP_TEXT);
        self.hint = Some(hint);

        let progress = tr.add_text_fit_z(
            ecs,
            device,
            queue,
            &progress_text,
            24.0,
            PROGRESS_X,
            PROGRESS_Y,
            1.4,
            1.0,
            1.0,
            GRAY,
            Z_UI_TOOLTIP_TEXT,
        );
        ecs.update_transform_z(progress, Z_UI_TOOLTIP_TEXT);
        self.progress = Some(progress);

        if self.step != Step::Done {
            let hide_bg = ecs.add_ui_sized(
                HIDE_X,
                HIDE_Y,
                BTN_W,
                BTN_H,
                "assets/tex/dev_tools/black.png",
                device,
                queue,
            );
            ecs.update_sprite_alpha(hide_bg, 0.55);
            ecs.update_transform_z(hide_bg, Z_UI_TOOLTIP_BG);
            self.hide_bg = Some(hide_bg);
            let hide_label = tr.add_text_fit_z(
                ecs,
                device,
                queue,
                crate::i18n::tr("hide"),
                28.0,
                HIDE_X,
                HIDE_Y,
                1.2,
                BTN_H,
                1.0,
                WHITE,
                Z_UI_TOOLTIP_TEXT,
            );
            ecs.update_transform_z(hide_label, Z_UI_TOOLTIP_TEXT);
            self.hide_label = Some(hide_label);

            let skip_bg = ecs.add_ui_sized(
                SKIP_X,
                SKIP_Y,
                BTN_W,
                BTN_H,
                "assets/tex/dev_tools/black.png",
                device,
                queue,
            );
            ecs.update_sprite_alpha(skip_bg, 0.55);
            ecs.update_transform_z(skip_bg, Z_UI_TOOLTIP_BG);
            self.skip_bg = Some(skip_bg);
            let skip_label = tr.add_text_fit_z(
                ecs,
                device,
                queue,
                crate::i18n::tr("skip"),
                28.0,
                SKIP_X,
                SKIP_Y,
                1.2,
                BTN_H,
                1.0,
                WHITE,
                Z_UI_TOOLTIP_TEXT,
            );
            ecs.update_transform_z(skip_label, Z_UI_TOOLTIP_TEXT);
            self.skip_label = Some(skip_label);
        }

        self.shown_step = Some(self.step);
        self.shown_lang = lang;
        if !had_card {
            self.anim_t = 0.0;
        }
    }

    /// Animate card pop-in.
    pub fn tick_anim(&mut self, ecs: &mut EcsAdapter, dt: f32) {
        if !self.visible {
            return;
        }
        self.anim_t = (self.anim_t + dt * 6.0).min(1.0);
        let t = self.anim_t;
        let alpha = t;
        let _scale = 0.85 + 0.15 * (t * std::f32::consts::FRAC_PI_2).sin();
        if let Some(p) = self.panel {
            ecs.update_sprite_alpha(p, 0.82 * alpha);
        }
        if let Some(p) = self.skip_bg {
            ecs.update_sprite_alpha(p, 0.55 * alpha);
        }
        if let Some(p) = self.hide_bg {
            ecs.update_sprite_alpha(p, 0.55 * alpha);
        }
    }
}
