// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 EnotCoder

/// Converts rasterized glyph pixels to world units.
/// Kept in one place so text size is stable and independent of string length.
pub const PX_TO_WORLD: f32 = 0.013;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TextSize {
    /// Natural size from font raster size. Stable for a given font_px.
    Natural,
    /// Fixed world height; width follows bitmap aspect.
    WorldHeight(f32),
    /// Fixed world width; height follows bitmap aspect.
    WorldWidth(f32),
    /// Fit into max width when text is wider; never scales up.
    MaxWidth(f32),
    /// Fit into a box, preserving aspect; never scales up.
    FitBox { w: f32, h: f32 },
}

impl Default for TextSize {
    fn default() -> Self {
        Self::Natural
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TextLayout {
    pub world_w: f32,
    pub world_h: f32,
    pub bitmap_w: u32,
    pub bitmap_h: u32,
}

impl TextLayout {
    pub fn from_bitmap(bitmap_w: u32, bitmap_h: u32, size: TextSize) -> Self {
        let natural_w = bitmap_w.max(1) as f32 * PX_TO_WORLD;
        let natural_h = bitmap_h.max(1) as f32 * PX_TO_WORLD;
        let (world_w, world_h) = match size {
            TextSize::Natural => (natural_w, natural_h),
            TextSize::WorldHeight(h) => {
                let h = h.max(0.0);
                let aspect = natural_w / natural_h.max(f32::EPSILON);
                (h * aspect, h)
            }
            TextSize::WorldWidth(w) => {
                let w = w.max(0.0);
                let aspect = natural_h / natural_w.max(f32::EPSILON);
                (w, w * aspect)
            }
            TextSize::MaxWidth(max_w) => {
                if max_w > 0.0 && natural_w > max_w {
                    let aspect = natural_w / natural_h.max(f32::EPSILON);
                    (max_w, max_w / aspect)
                } else {
                    (natural_w, natural_h)
                }
            }
            TextSize::FitBox { w, h } => {
                let w = if w > 0.0 { w } else { natural_w };
                let h = if h > 0.0 { h } else { natural_h };
                let scale = (w / natural_w).min(h / natural_h).min(1.0);
                (natural_w * scale, natural_h * scale)
            }
        };
        Self {
            world_w,
            world_h,
            bitmap_w,
            bitmap_h,
        }
    }
}
