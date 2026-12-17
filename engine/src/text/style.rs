// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 EnotCoder

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Outline {
    pub px: f32,
    pub color: [u8; 4],
}

impl Outline {
    pub fn new(px: f32) -> Self {
        Self {
            px,
            color: [0, 0, 0, 255],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TextStyle {
    pub font_px: f32,
    pub color: [u8; 3],
    pub outline: Option<Outline>,
}

impl TextStyle {
    pub fn new(font_px: f32, color: [u8; 3]) -> Self {
        Self {
            font_px,
            color,
            outline: None,
        }
    }

    pub fn with_outline_px(mut self, px: f32) -> Self {
        self.outline = if px > 0.0 { Some(Outline::new(px)) } else { None };
        self
    }

    pub fn with_outline(mut self, outline: Outline) -> Self {
        self.outline = Some(outline);
        self
    }
}

impl Default for TextStyle {
    fn default() -> Self {
        Self::new(48.0, [255, 255, 255])
    }
}
