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
    // Панель повторяет пропорции текстуры console_texture.png (48×32)
    // и увеличена ещё на 20%: 5.4 × 3.6 вместо прежних 4.5 × 3.0.
    const X: f32 = -4.9;
    const Y: f32 = 2.7;
    const W: f32 = 5.4;
    const H: f32 = Self::W * 32.0 / 48.0;
    const INPUT_Y: f32 = 3.35;
    const OUTPUT_Y: f32 = 3.8;
    const TEXT_LEFT: f32 = -7.4;
    const TEXT_MAX_W: f32 = 3.6;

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

    pub fn handle_text(&mut self, ecs: &mut EcsAdapter) {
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
                    self.execute(&cmd, ecs);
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

    fn execute(&mut self, cmd: &str, ecs: &mut EcsAdapter) {
        if cmd.is_empty() {
            return;
        }
        let parts: Vec<&str> = cmd.split_whitespace().collect();
        let name = parts[0];
        match name {
            "hello" | "hi" | "Hello" | "Hi" => {
                self.output = "Hello my user!".to_string();
            }
            "set" => {
                self.cmd_set(&parts, ecs);
            }
            "cls" | "clear" => {
                self.output.clear();
                self.input.clear();
            }
            "give" => {
                self.cmd_give(&parts, ecs);
            }
            "info" => {
                self.output = format!(
                    "CYS - create your shop | version {}",
                    env!("CARGO_PKG_VERSION")
                );
            }
            "help" => {
                self.output = "hello | hi | set time HH:MM | clear | cls | give <amount> <food|money> | info | help | end | exit".to_string();
            }
            "end" | "exit" => {
                self.close(ecs);
            }
            _ => {
                self.output = format!("unknown command: {}", name);
            }
        }
    }

    fn cmd_set(&mut self, parts: &[&str], ecs: &mut EcsAdapter) {
        if parts.len() < 3 {
            self.output = "usage: set time HH:MM".to_string();
            return;
        }
        if parts[1] != "time" {
            self.output = format!("can set only: time (got {})", parts[1]);
            return;
        }
        let value = parts[2];
        match parse_time(value) {
            Some((hours, minutes)) => {
                ecs.world
                    .write_resource::<crate::ecs::components::SetTimeRequest>()
                    .0 = Some((hours, minutes));
                self.output = format!("time set to {:02}:{:02}", hours, minutes);
            }
            None if is_time_format(value) => {
                self.output = format!("time value out of range: {}", value);
            }
            None => {
                self.output = format!("invalid time format, expected HH:MM (got {})", value);
            }
        }
    }

    fn cmd_give(&mut self, parts: &[&str], ecs: &mut EcsAdapter) {
        if parts.len() < 3 {
            self.output = "usage: give <amount> <food|money>".to_string();
            return;
        }
        let amount: i32 = match parts[1].parse() {
            Ok(n) => n,
            Err(_) => {
                self.output = "usage: give <amount> <food|money>".to_string();
                return;
            }
        };
        match parts[2] {
            "money" => {
                let mut money = ecs.world.write_resource::<crate::ecs::components::Money>();
                money.0 += amount;
                self.output = format!("money + {}", amount);
            }
            "food" => {
                let mut food = ecs.world.write_resource::<crate::ecs::components::TotalFood>();
                food.0 += amount;
                self.output = format!("food + {}", amount);
            }
            other => {
                self.output = format!("can give only: food, money (got {})", other);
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
                "assets/tex/ui/console_texture.png",
                device,
                queue,
            );
            ecs.update_transform_z(bg, Z_UI_DIALOG);
            self.bg = Some(bg);
            self.dirty = true;
        }

        if !self.dirty && self.input_text.is_some() && self.output_text.is_some() {
            return;
        }
        self.dirty = false;

        let input_line = format!("> {}_", self.input);
        let (iw, _) = text_renderer.text_world_size(&input_line, FONT_SIZE_BTN, Self::TEXT_MAX_W, 1.0, GREEN);
        let input_x = Self::TEXT_LEFT + iw / 2.0;
        let (ie, ik) = text_renderer.set_text(
            ecs,
            device,
            queue,
            self.input_text,
            self.input_key,
            &input_line,
            FONT_SIZE_BTN,
            input_x,
            Self::INPUT_Y,
            Self::TEXT_MAX_W,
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
        let (ow, _) = text_renderer.text_world_size(&output_line, FONT_SIZE_BTN, Self::TEXT_MAX_W, 1.0, WHITE);
        let output_x = Self::TEXT_LEFT + ow / 2.0;
        let (oe, ok) = text_renderer.set_text(
            ecs,
            device,
            queue,
            self.output_text,
            self.output_key,
            &output_line,
            FONT_SIZE_BTN,
            output_x,
            Self::OUTPUT_Y,
            Self::TEXT_MAX_W,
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

fn is_time_format(value: &str) -> bool {
    let bytes = value.as_bytes();
    bytes.len() == 5
        && bytes[0].is_ascii_digit()
        && bytes[1].is_ascii_digit()
        && bytes[2] == b':'
        && bytes[3].is_ascii_digit()
        && bytes[4].is_ascii_digit()
}

fn parse_time(value: &str) -> Option<(u8, u8)> {
    if !is_time_format(value) {
        return None;
    }
    let hours: u8 = value[0..2].parse().ok()?;
    let minutes: u8 = value[3..5].parse().ok()?;
    if hours <= 23 && minutes <= 59 {
        Some((hours, minutes))
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::{is_time_format, parse_time};

    #[test]
    fn parse_time_accepts_valid_clock_values() {
        assert_eq!(parse_time("00:00"), Some((0, 0)));
        assert_eq!(parse_time("23:59"), Some((23, 59)));
        assert_eq!(parse_time("09:05"), Some((9, 5)));
    }

    #[test]
    fn parse_time_rejects_bad_values() {
        assert_eq!(parse_time("24:00"), None);
        assert_eq!(parse_time("12:60"), None);
        assert_eq!(parse_time("1:00"), None);
        assert_eq!(parse_time("12-00"), None);
        assert_eq!(parse_time("ab:cd"), None);

        assert!(is_time_format("12:00"));
        assert!(!is_time_format("12-00"));
    }
}
