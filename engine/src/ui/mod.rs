// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 EnotCoder

// ========================================================================
//  ui — переиспользуемые виджеты и счётчик FPS.
//  Окна инвентаря/магазина/модов живут в крейте game.
// ========================================================================

#![allow(dead_code)]

pub mod components;
pub mod fps;
pub mod geom;
pub mod interaction;

pub use crate::text::text_input;
pub use components::*;
pub use geom::{contains_point, ndc_to_ui};
pub use interaction::{step_hover_scale, HOVER_SCALE_DEFAULT, HOVER_SCALE_HOVERED, HOVER_SCALE_SPEED};
