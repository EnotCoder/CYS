// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 EnotCoder

use crate::core::constants::*;
use crate::ui::text_input::TEXT_INPUT;
use crate::ui::text_renderer::TextRenderer;
use crate::EcsAdapter;
use specs::{Entity, WorldExt};

pub struct Console {
    pub open: bool,
    input: String,
    output: String,
    bg: Option<Entity>,
    input_text: Option<Entity>,
    input_key: Option<u64>,
    output_text: Option<Entity>,
    output_key: Option<u64>,
    dirty: bool,
}

impl Console {
    const X: f32 = -4.2;
    const Y: f32 = 3.9;
    const W: f32 = 6.8;
    const H: f32 = 1.1;
    const INPUT_Y: f32 = 3.65;
    const OUTPUT_Y: f32 = 4.1;
    const TEXT_X: f32 = -4.2;
    const TEXT_W: f32 = 6.2;

    pub fn new() -> Self {
        Self {
            open: false,
            input: String::new(),
            output: String::new(),
            bg: None,
            input_text: None,
            input_key: None,
            output_text: None,
            output_key: None,
            dirty: true,
        }
    }

    pub fn toggle(&mut self, ecs: &mut EcsAdapter) {
        if self.open {
            self.close(ecs);
        } else {
            self.open = true;
            self.dirty = true;
            TEXT_INPUT.set_active(true);
            TEXT_INPUT.request_focus();
        }
    }

    pub fn close(&mut self, ecs: &mut EcsAdapter) {
        if !self.open {
            return;
        }
        self.open = false;
        TEXT_INPUT.set_active(false);
        self.destroy_entities(ecs);
    }

    pub fn invalidate(&mut self) {
        self.bg = None;
        self.input_text = None;
        self.input_key = None;
        self.output_text = None;
        self.output_key = None;
        self.dirty = true;
    }

    pub fn on_world_cleared(&mut self) {
        if self.open {
            self.invalidate();
        } else {
            self.bg = None;
            self.input_text = None;
            self.input_key = None;
            self.output_text = None;
            self.output_key = None;
        }
    }

    fn destroy_entities(&mut self, ecs: &mut EcsAdapter) {
        if let Some(e) = self.bg.take() {
            ecs.delete_entity(e);
        }
        self.remove_text(ecs, true);
        self.remove_text(ecs, false);
    }

    fn remove_text(&mut self, ecs: &mut EcsAdapter, is_input: bool) {
        let (entity, key) = if is_input {
            (&mut self.input_text, &mut self.input_key)
        } else {
            (&mut self.output_text, &mut self.output_key)
        };
        let old_path = entity.and_then(|e| {
            ecs.world
                .read_storage::<crate::SpriteComponent>()
                .get(e)
                .map(|s| s.texture_path.to_string())
        });
        if let Some(e) = entity.take() {
            ecs.delete_entity(e);
        }
        if let Some(k) = key.take() {
            match old_path {
                Some(path) => {
                    ecs.remove_sprite_if_unused(k, &path, None);
                }
                None => {
                    ecs.sprite_cache.remove(&k);
                }
            }
        }
    }

    pub fn handle_text(&mut self) {
        if !self.open {
            return;
        }
        let taken = TEXT_INPUT.take();
        if taken.is_empty() {
            return;
        }
        for ch in taken.chars() {
            match ch {
                '\u{8}' => {
                    self.input.pop();
                    self.dirty = true;
                }
                '\n' | '\r' => {
                    let cmd = self.input.trim().to_string();
                    self.input.clear();
                    self.execute(&cmd);
                    self.dirty = true;
                }
                c if !c.is_control() => {
                    if self.input.chars().count() < 64 {
                        self.input.push(c);
                        self.dirty = true;
                    }
                }
                _ => {}
            }
        }
    }

    fn execute(&mut self, cmd: &str) {
        if cmd.is_empty() {
            return;
        }
        let name = cmd.split_whitespace().next().unwrap_or("");
        match name {
            "hello" => {
                self.output = "hello world".to_string();
            }
            _ => {
                self.output = format!("unknown command: {}", name);
            }
        }
    }

    pub fn sync(
        &mut self,
        ecs: &mut EcsAdapter,
        text_renderer: &mut TextRenderer,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
    ) {
        if !self.open {
            return;
        }

        if self.bg.is_none() {
            let bg = ecs.add_ui_sized(
                Self::X,
                Self::Y,
                Self::W,
                Self::H,
                "assets/tex/dev_tools/black.png",
                device,
                queue,
            );
            ecs.update_sprite_alpha(bg, 0.8);
            ecs.update_transform_z(bg, Z_UI_DIALOG);
            self.bg = Some(bg);
            self.dirty = true;
        }

        if !self.dirty && self.input_text.is_some() && self.output_text.is_some() {
            return;
        }
        self.dirty = false;

        let input_line = format!("> {}_", self.input);
        let (ie, ik) = text_renderer.set_text(
            ecs,
            device,
            queue,
            self.input_text,
            self.input_key,
            &input_line,
            FONT_SIZE_BTN,
            Self::TEXT_X,
            Self::INPUT_Y,
            Self::TEXT_W,
            1.0,
            GREEN,
        );
        self.input_text = ie;
        self.input_key = ik;
        if let Some(e) = self.input_text {
            ecs.update_transform_z(e, Z_UI_DIALOG_TEXT);
        }

        let output_line = if self.output.is_empty() {
            " ".to_string()
        } else {
            self.output.clone()
        };
        let (oe, ok) = text_renderer.set_text(
            ecs,
            device,
            queue,
            self.output_text,
            self.output_key,
            &output_line,
            FONT_SIZE_BTN,
            Self::TEXT_X,
            Self::OUTPUT_Y,
            Self::TEXT_W,
            1.0,
            WHITE,
        );
        self.output_text = oe;
        self.output_key = ok;
        if let Some(e) = self.output_text {
            ecs.update_transform_z(e, Z_UI_DIALOG_TEXT);
        }
    }
}
