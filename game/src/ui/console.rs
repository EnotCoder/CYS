// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 EnotCoder

use crate::core::constants::*;
use crate::ui::text_input::TEXT_INPUT;
use crate::ui::text_renderer::TextRenderer;
use crate::EcsAdapter;
use specs::{Entity, WorldExt};

/// Зона панели, по которой начался свайп: поле ввода листает историю команд,
/// остальная часть — скроллбек вывода.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TouchZone {
    History,
    Output,
}

pub struct Console {
    pub open: bool,
    input: String,
    // Скроллбек вывода: новые строки добавляются в конец, показываются последние.
    output: Vec<String>,
    // История введённых команд (стрелки вверх/вниз).
    history: Vec<String>,
    history_pos: usize,
    history_draft: String,
    // Сколько строк вывода прокручено вверх (0 — показываются последние).
    scroll: usize,
    bg: Option<Entity>,
    scroll_up: Option<Entity>,
    scroll_down: Option<Entity>,
    input_text: Option<Entity>,
    input_key: Option<u64>,
    output_text: Vec<Option<Entity>>,
    output_key: Vec<Option<u64>>,
    dirty: bool,
}

impl Console {
    // Панель повторяет пропорции текстуры console_texture.png (48×32)
    // и увеличена ещё на 20%: 5.4 × 3.6 вместо прежних 4.5 × 3.0.
    const X: f32 = -4.9;
    const Y: f32 = 2.7;
    const W: f32 = 5.4;
    const H: f32 = Self::W * 32.0 / 48.0;
    // Поле ввода — внизу панели, как в настоящем терминале.
    const INPUT_Y: f32 = 1.28;
    // Строки вывода растут вверх от этой позиции; новые — ближе к вводу.
    const OUTPUT_BASE_Y: f32 = 2.0;
    const OUTPUT_LINE_H: f32 = 0.71;
    const MAX_OUTPUT_LINES: usize = 4;
    const OUTPUT_HISTORY_MAX: usize = 200;
    // Верхняя граница зоны ввода для свайпа: ниже неё листается история команд.
    const INPUT_ZONE_TOP: f32 = 1.75;
    // Кнопки прокрутки вывода у правого края панели (для тач-экранов).
    const SCROLL_BTN_X: f32 = -2.6;
    const SCROLL_UP_Y: f32 = 3.85;
    const SCROLL_DOWN_Y: f32 = 2.35;
    const SCROLL_BTN_SIZE: f32 = 0.5;
    const TEXT_LEFT: f32 = -7.4;
    // Оставляем место справа под кнопки прокрутки.
    const TEXT_MAX_W: f32 = 4.5;

    pub fn new() -> Self {
        Self {
            open: false,
            input: String::new(),
            output: Vec::new(),
            history: Vec::new(),
            history_pos: 0,
            history_draft: String::new(),
            scroll: 0,
            bg: None,
            scroll_up: None,
            scroll_down: None,
            input_text: None,
            input_key: None,
            output_text: Vec::new(),
            output_key: Vec::new(),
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
        self.scroll_up = None;
        self.scroll_down = None;
        self.input_text = None;
        self.input_key = None;
        self.output_text.clear();
        self.output_key.clear();
        self.dirty = true;
    }

    pub fn on_world_cleared(&mut self) {
        if self.open {
            self.invalidate();
        } else {
            self.bg = None;
            self.scroll_up = None;
            self.scroll_down = None;
            self.input_text = None;
            self.input_key = None;
            self.output_text.clear();
            self.output_key.clear();
        }
    }

    fn destroy_entities(&mut self, ecs: &mut EcsAdapter) {
        if let Some(e) = self.bg.take() {
            ecs.delete_entity(e);
        }
        if let Some(e) = self.scroll_up.take() {
            ecs.delete_entity(e);
        }
        if let Some(e) = self.scroll_down.take() {
            ecs.delete_entity(e);
        }
        Self::remove_text_slot(ecs, &mut self.input_text, &mut self.input_key);
        while !self.output_text.is_empty() {
            let mut entity = self.output_text.pop().unwrap();
            let mut key = self.output_key.pop().unwrap_or(None);
            Self::remove_text_slot(ecs, &mut entity, &mut key);
        }
    }

    fn remove_text_slot(
        ecs: &mut EcsAdapter,
        entity: &mut Option<Entity>,
        key: &mut Option<u64>,
    ) {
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

    fn add_scroll_button(
        ecs: &mut EcsAdapter,
        y: f32,
        angle: f32,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
    ) -> Entity {
        let entity = ecs.add_ui_sized(
            Self::SCROLL_BTN_X,
            y,
            Self::SCROLL_BTN_SIZE,
            Self::SCROLL_BTN_SIZE,
            "assets/tex/ui/mini_icons/next_right.png",
            device,
            queue,
        );
        ecs.update_transform_z(entity, Z_UI_DIALOG_TEXT);
        ecs.world
            .write_storage::<crate::ecs::components::Rotation>()
            .insert(
                entity,
                crate::ecs::components::Rotation {
                    rotation: [0.0, 0.0, angle],
                },
            )
            .ok();
        entity
    }

    /// Добавляет строку в скроллбек вывода.
    fn print(&mut self, line: String) {
        self.output.push(line);
        if self.output.len() > Self::OUTPUT_HISTORY_MAX {
            self.output.remove(0);
        }
        self.scroll = 0;
        self.dirty = true;
    }

    fn print_lines(&mut self, lines: &[&str]) {
        for line in lines {
            self.print((*line).to_string());
        }
    }

    /// Предыдущая команда из истории (стрелка вверх).
    pub fn history_prev(&mut self) {
        if self.history.is_empty() {
            return;
        }
        if self.history_pos == self.history.len() {
            self.history_draft = self.input.clone();
        }
        if self.history_pos > 0 {
            self.history_pos -= 1;
        }
        self.input = self.history[self.history_pos].clone();
        self.dirty = true;
    }

    /// Следующая команда из истории (стрелка вниз).
    pub fn history_next(&mut self) {
        if self.history.is_empty() || self.history_pos >= self.history.len() {
            return;
        }
        self.history_pos += 1;
        self.input = if self.history_pos == self.history.len() {
            self.history_draft.clone()
        } else {
            self.history[self.history_pos].clone()
        };
        self.dirty = true;
    }

    /// Определяет, что листает свайп, начавшийся в точке `(wx, wy)`
    /// UI-пространства. `None` — точка вне панели консоли.
    pub fn touch_zone(&self, wx: f32, wy: f32) -> Option<TouchZone> {
        let inside = (wx - Self::X).abs() <= Self::W / 2.0
            && (wy - Self::Y).abs() <= Self::H / 2.0;
        if !inside {
            return None;
        }
        if wy < Self::INPUT_ZONE_TOP {
            Some(TouchZone::History)
        } else {
            Some(TouchZone::Output)
        }
    }

    fn hit_button(wx: f32, wy: f32, cx: f32, cy: f32) -> bool {
        (wx - cx).abs() <= Self::SCROLL_BTN_SIZE / 2.0
            && (wy - cy).abs() <= Self::SCROLL_BTN_SIZE / 2.0
    }

    /// Тап/клик по кнопкам прокрутки в панели. Возвращает true, если нажатие
    /// пришлось на кнопку (тогда его не нужно трактовать как свайп/клик сцены).
    pub fn tap_scroll_button(&mut self, wx: f32, wy: f32) -> bool {
        if Self::hit_button(wx, wy, Self::SCROLL_BTN_X, Self::SCROLL_UP_Y) {
            self.scroll_output_up();
            true
        } else if Self::hit_button(wx, wy, Self::SCROLL_BTN_X, Self::SCROLL_DOWN_Y) {
            self.scroll_output_down();
            true
        } else {
            false
        }
    }

    /// Прокрутка вывода к более старым строкам (PageUp).
    pub fn scroll_output_up(&mut self) {
        let max = self.output.len().saturating_sub(Self::MAX_OUTPUT_LINES);
        if self.scroll < max {
            self.scroll += 1;
            self.dirty = true;
        }
    }

    /// Прокрутка вывода к более новым строкам (PageDown).
    pub fn scroll_output_down(&mut self) {
        if self.scroll > 0 {
            self.scroll -= 1;
            self.dirty = true;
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
                    if !cmd.is_empty() {
                        let duplicate = self
                            .history
                            .last()
                            .map(|last| last == &cmd)
                            .unwrap_or(false);
                        if !duplicate {
                            self.history.push(cmd.clone());
                        }
                        self.history_pos = self.history.len();
                        self.history_draft.clear();
                    }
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
                self.print("Hello my user!".to_string());
            }
            "set" => {
                self.cmd_set(&parts, ecs);
            }
            "cls" | "clear" => {
                self.output.clear();
                self.input.clear();
                self.scroll = 0;
                self.dirty = true;
            }
            "give" => {
                self.cmd_give(&parts, ecs);
            }
            "info" => {
                self.print("CYS - create your shop".to_string());
                self.print(format!("version {}", env!("CARGO_PKG_VERSION")));
            }
            "help" => {
                self.print_lines(&[
                    "hello | hi | clear | cls",
                    "set time HH:MM",
                    "give <n> <food|money>",
                    "info | help | end | exit",
                ]);
            }
            "end" | "exit" => {
                self.close(ecs);
            }
            _ => {
                self.print(format!("unknown command: {}", name));
            }
        }
    }

    fn cmd_set(&mut self, parts: &[&str], ecs: &mut EcsAdapter) {
        if parts.len() < 3 {
            self.print("usage: set time HH:MM".to_string());
            return;
        }
        if parts[1] != "time" {
            self.print(format!("can set only: time (got {})", parts[1]));
            return;
        }
        let value = parts[2];
        match parse_time(value) {
            Some((hours, minutes)) => {
                ecs.world
                    .write_resource::<crate::ecs::components::SetTimeRequest>()
                    .0 = Some((hours, minutes));
                self.print(format!("time set to {:02}:{:02}", hours, minutes));
            }
            None if is_time_format(value) => {
                self.print(format!("time value out of range: {}", value));
            }
            None => {
                self.print(format!(
                    "invalid time format, expected HH:MM (got {})",
                    value
                ));
            }
        }
    }

    fn cmd_give(&mut self, parts: &[&str], ecs: &mut EcsAdapter) {
        if parts.len() < 3 {
            self.print("usage: give <amount> <food|money>".to_string());
            return;
        }
        let amount = match parse_give_amount(parts[1]) {
            Ok(n) => n,
            Err(GiveAmountError::NotPositive) => {
                self.print("amount must be positive".to_string());
                return;
            }
            Err(GiveAmountError::TooLarge) => {
                self.print(format!("amount too large: {}", parts[1]));
                return;
            }
            Err(GiveAmountError::Invalid) => {
                self.print("usage: give <amount> <food|money>".to_string());
                return;
            }
        };
        match parts[2] {
            "money" => {
                let mut money = ecs.world.write_resource::<crate::ecs::components::Money>();
                money.0 = money.0.saturating_add(amount);
                self.print(format!("money + {}", amount));
            }
            "food" => {
                let mut food = ecs.world.write_resource::<crate::ecs::components::TotalFood>();
                food.0 = food.0.saturating_add(amount);
                self.print(format!("{} + {}", crate::i18n::tr("food").to_lowercase(), amount));
            }
            other => {
                self.print(format!("can give only: food, money (got {})", other));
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

            // Кнопки прокрутки: стрелка next_right поворачивается вверх/вниз.
            let up = Self::add_scroll_button(
                ecs,
                Self::SCROLL_UP_Y,
                std::f32::consts::FRAC_PI_2,
                device,
                queue,
            );
            let down = Self::add_scroll_button(
                ecs,
                Self::SCROLL_DOWN_Y,
                -std::f32::consts::FRAC_PI_2,
                device,
                queue,
            );
            self.scroll_up = Some(up);
            self.scroll_down = Some(down);
            self.dirty = true;
        }

        if !self.dirty && self.input_text.is_some() {
            return;
        }
        self.dirty = false;

        // Кнопка гаснет, когда прокручивать больше некуда.
        let max_scroll = self.output.len().saturating_sub(Self::MAX_OUTPUT_LINES);
        if let Some(e) = self.scroll_up {
            ecs.update_sprite_alpha(e, if self.scroll < max_scroll { 1.0 } else { 0.35 });
        }
        if let Some(e) = self.scroll_down {
            ecs.update_sprite_alpha(e, if self.scroll > 0 { 1.0 } else { 0.35 });
        }

        let input_line = format!("> {}_", self.input);
        let (iw, _) =
            text_renderer.text_world_size(&input_line, FONT_SIZE_BTN, Self::TEXT_MAX_W, 1.0, GREEN);
        let input_x = Self::TEXT_LEFT + iw / 2.0;
        let handle = text_renderer.set_text_fit_width(
            ecs,
            device,
            queue,
            crate::ui::text_renderer::TextHandle::new(self.input_text, self.input_key),
            &input_line,
            FONT_SIZE_BTN,
            input_x,
            Self::INPUT_Y,
            Self::TEXT_MAX_W,
            1.0,
            GREEN,
        );
        let (ie, ik) = (handle.entity, handle.key);
        self.input_text = ie;
        self.input_key = ik;
        if let Some(e) = self.input_text {
            ecs.update_transform_z(e, Z_UI_DIALOG_TEXT);
        }

        let visible_end = self.output.len().saturating_sub(self.scroll);
        let visible_start = visible_end.saturating_sub(Self::MAX_OUTPUT_LINES);
        let visible_len = visible_end - visible_start;

        while self.output_text.len() > visible_len {
            let mut entity = self.output_text.pop().unwrap();
            let mut key = self.output_key.pop().unwrap_or(None);
            Self::remove_text_slot(ecs, &mut entity, &mut key);
        }
        self.output_text.resize(visible_len, None);
        self.output_key.resize(visible_len, None);

        for i in 0..visible_len {
            let line = &self.output[visible_start + i];
            let y = Self::OUTPUT_BASE_Y + (visible_len - 1 - i) as f32 * Self::OUTPUT_LINE_H;
            let display = if line.is_empty() { " " } else { line.as_str() };
            let (ow, _) =
                text_renderer.text_world_size(display, FONT_SIZE_BTN, Self::TEXT_MAX_W, 1.0, WHITE);
            let output_x = Self::TEXT_LEFT + ow / 2.0;
            let handle = text_renderer.set_text_fit_width(
                ecs,
                device,
                queue,
                crate::ui::text_renderer::TextHandle::new(self.output_text[i], self.output_key[i]),
                display,
                FONT_SIZE_BTN,
                output_x,
                y,
                Self::TEXT_MAX_W,
                1.0,
                WHITE,
            );
            let (oe, ok) = (handle.entity, handle.key);
            self.output_text[i] = oe;
            self.output_key[i] = ok;
            if let Some(e) = self.output_text[i] {
                ecs.update_transform_z(e, Z_UI_DIALOG_TEXT);
            }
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

/// Причина отказа для `give <amount>`; сумма всегда должна быть положительной.
#[derive(Debug, PartialEq, Eq)]
enum GiveAmountError {
    NotPositive,
    TooLarge,
    Invalid,
}

fn parse_give_amount(value: &str) -> Result<i32, GiveAmountError> {
    match value.parse::<i64>() {
        Ok(n) if n <= 0 => Err(GiveAmountError::NotPositive),
        Ok(n) if n > i32::MAX as i64 => Err(GiveAmountError::TooLarge),
        Ok(n) => Ok(n as i32),
        Err(_) => Err(GiveAmountError::Invalid),
    }
}

#[cfg(test)]
mod tests {
    use super::{
        is_time_format, parse_give_amount, parse_time, Console, GiveAmountError, TouchZone,
    };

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

    #[test]
    fn parse_give_amount_requires_positive_fitting_value() {
        assert_eq!(parse_give_amount("5"), Ok(5));
        assert_eq!(parse_give_amount("1"), Ok(1));
        assert_eq!(parse_give_amount("0"), Err(GiveAmountError::NotPositive));
        assert_eq!(parse_give_amount("-1"), Err(GiveAmountError::NotPositive));
        assert_eq!(
            parse_give_amount("-2147483648"),
            Err(GiveAmountError::NotPositive)
        );
        assert_eq!(
            parse_give_amount("2147483648"),
            Err(GiveAmountError::TooLarge)
        );
        assert_eq!(parse_give_amount("12.5"), Err(GiveAmountError::Invalid));
        assert_eq!(parse_give_amount("abc"), Err(GiveAmountError::Invalid));
    }

    #[test]
    fn history_walks_old_commands_and_restores_draft() {
        let mut c = Console::new();
        c.history = vec!["first".to_string(), "second".to_string()];
        c.history_pos = c.history.len();
        c.input = "draft".to_string();

        c.history_prev();
        assert_eq!(c.input, "second");
        c.history_prev();
        assert_eq!(c.input, "first");
        c.history_prev();
        assert_eq!(c.input, "first");

        c.history_next();
        assert_eq!(c.input, "second");
        c.history_next();
        assert_eq!(c.input, "draft");
        c.history_next();
        assert_eq!(c.input, "draft");
    }

    #[test]
    fn output_scrollback_keeps_every_line() {
        let mut c = Console::new();
        c.print_lines(&["one", "two", "three"]);
        assert_eq!(c.output, vec!["one", "two", "three"]);
    }

    #[test]
    fn touch_zone_splits_input_and_output() {
        let c = Console::new();
        let bottom = Console::Y - Console::H / 2.0;
        let top = Console::Y + Console::H / 2.0;

        assert_eq!(
            c.touch_zone(Console::X, bottom + 0.1),
            Some(TouchZone::History)
        );
        assert_eq!(
            c.touch_zone(Console::X, Console::INPUT_Y),
            Some(TouchZone::History)
        );
        assert_eq!(
            c.touch_zone(Console::X, Console::OUTPUT_BASE_Y),
            Some(TouchZone::Output)
        );
        assert_eq!(
            c.touch_zone(Console::X, top - 0.1),
            Some(TouchZone::Output)
        );
        assert_eq!(c.touch_zone(Console::X - Console::W, Console::Y), None);
        assert_eq!(c.touch_zone(Console::X, top + 0.1), None);
    }

    #[test]
    fn output_scroll_stays_within_bounds() {
        let mut c = Console::new();
        c.print_lines(&["1", "2", "3", "4", "5", "6"]);
        assert_eq!(c.scroll, 0);

        c.scroll_output_up();
        c.scroll_output_up();
        c.scroll_output_up();
        assert_eq!(c.scroll, 2);

        c.scroll_output_down();
        c.scroll_output_down();
        c.scroll_output_down();
        assert_eq!(c.scroll, 0);

        c.print("7".to_string());
        assert_eq!(c.scroll, 0);
    }

    #[test]
    fn scroll_buttons_tap_scrolls_output() {
        let mut c = Console::new();
        c.print_lines(&["1", "2", "3", "4", "5", "6"]);

        assert!(c.tap_scroll_button(Console::SCROLL_BTN_X, Console::SCROLL_UP_Y));
        assert_eq!(c.scroll, 1);
        assert!(c.tap_scroll_button(Console::SCROLL_BTN_X, Console::SCROLL_UP_Y));
        assert!(c.tap_scroll_button(Console::SCROLL_BTN_X, Console::SCROLL_UP_Y));
        assert_eq!(c.scroll, 2);

        assert!(!c.tap_scroll_button(Console::X, Console::Y));

        assert!(c.tap_scroll_button(Console::SCROLL_BTN_X, Console::SCROLL_DOWN_Y));
        assert_eq!(c.scroll, 1);
    }

    #[test]
    fn output_lines_fit_without_overlap() {
        let mut renderer =
            crate::ui::text_renderer::TextRenderer::new("assets/font.otf");
        let (_, h) = renderer.text_world_size("Ag", 48.0, 5.0, 1.0, [255, 255, 255]);
        assert!(
            h <= Console::OUTPUT_LINE_H,
            "line height {h} exceeds spacing {}",
            Console::OUTPUT_LINE_H
        );

        let top = Console::Y + Console::H / 2.0;
        let bottom = Console::Y - Console::H / 2.0;
        let half = h / 2.0;
        assert!(Console::INPUT_Y - half >= bottom);
        assert!(
            Console::OUTPUT_BASE_Y
                + (Console::MAX_OUTPUT_LINES - 1) as f32 * Console::OUTPUT_LINE_H
                + half
                <= top
        );

        // Кнопки прокрутки не должны перекрывать текст и вылезать за панель.
        assert!(
            Console::SCROLL_BTN_X - Console::SCROLL_BTN_SIZE / 2.0
                >= Console::TEXT_LEFT + Console::TEXT_MAX_W
        );
        assert!(
            Console::SCROLL_BTN_X + Console::SCROLL_BTN_SIZE / 2.0
                <= Console::X + Console::W / 2.0
        );
        assert!(Console::SCROLL_UP_Y + Console::SCROLL_BTN_SIZE / 2.0 <= top);
        assert!(Console::SCROLL_DOWN_Y - Console::SCROLL_BTN_SIZE / 2.0 >= bottom);
    }
}
