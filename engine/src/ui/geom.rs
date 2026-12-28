// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 EnotCoder

pub fn ndc_to_ui(mx: f32, my: f32, window_size: (f32, f32), ui_scale: f32) -> (f32, f32) {
    crate::util::ndc_to_world(mx, my, window_size, ui_scale, 0.0, 0.0)
}

pub fn contains_point(wx: f32, wy: f32, cx: f32, cy: f32, half_w: f32, half_h: f32) -> bool {
    (wx - cx).abs() < half_w && (wy - cy).abs() < half_h
}
