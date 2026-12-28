// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 EnotCoder

pub const HOVER_SCALE_DEFAULT: f32 = 1.0;
pub const HOVER_SCALE_HOVERED: f32 = 1.05;
pub const HOVER_SCALE_SPEED: f32 = 10.0;

pub fn step_hover_scale(current: &mut f32, hovered: bool, dt: f64) {
    let target = if hovered { HOVER_SCALE_HOVERED } else { HOVER_SCALE_DEFAULT };
    let next = crate::util::approach(*current, target, HOVER_SCALE_SPEED * dt as f32);
    *current = next.clamp(HOVER_SCALE_DEFAULT, HOVER_SCALE_HOVERED);
}
