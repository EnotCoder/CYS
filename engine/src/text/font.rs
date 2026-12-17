// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 EnotCoder

use ab_glyph::{Font as AbFont, FontRef, Point, PxScale, ScaleFont};
use image::RgbaImage;

use super::layout::{TextLayout, TextSize};
use super::style::{Outline, TextStyle};

#[derive(Clone)]
pub struct RasterizedText {
    pub pixels: Vec<u8>,
    pub width: u32,
    pub height: u32,
}

pub struct TextFont {
    font: FontRef<'static>,
}

impl TextFont {
    pub fn from_bytes(font_data: &'static [u8]) -> Self {
        let font = FontRef::try_from_slice(font_data).expect("Failed to parse font");
        Self { font }
    }

    pub fn from_asset(path: &str) -> Self {
        let font_data: &'static [u8] = Box::leak(
            crate::assets::asset::load_bytes(path)
                .expect("Failed to read font file")
                .into_boxed_slice(),
        );
        Self::from_bytes(font_data)
    }

    pub fn measure(&self, text: &str, style: &TextStyle, size: TextSize) -> TextLayout {
        let (w, h) = self.bitmap_size(text, style);
        TextLayout::from_bitmap(w, h, size)
    }

    pub fn rasterize(&self, text: &str, style: &TextStyle) -> RasterizedText {
        let scale = PxScale::from(style.font_px.max(1.0));
        let scaled_font = self.font.as_scaled(scale);

        let mut total_w = 0u32;
        for c in text.chars() {
            let gid = scaled_font.glyph_id(c);
            total_w += scaled_font.h_advance(gid).ceil() as u32;
        }
        let ascent = scaled_font.ascent();
        let descent = scaled_font.descent();
        let min_px_top = -ascent;
        let max_px_bot = -descent;

        let outline_px = style.outline.map(|o| o.px.max(0.0)).unwrap_or(0.0);
        let ol = outline_px.ceil() as u32;
        total_w += ol * 2;
        if total_w == 0 {
            total_w = 1;
        }
        let baseline_row = (-min_px_top).ceil() as u32 + ol;
        let h = (baseline_row as f32 + max_px_bot + outline_px).ceil() as u32 + ol;
        let h = h.max(1);

        let mut image = RgbaImage::new(total_w, h);
        if let Some(outline) = style.outline.filter(|o| o.px > 0.0) {
            self.draw_outline(&scaled_font, text, &mut image, baseline_row, outline);
        }
        self.draw_fill(&scaled_font, text, &mut image, baseline_row, outline_px, style.color);

        RasterizedText {
            pixels: image.into_raw(),
            width: total_w,
            height: h,
        }
    }

    fn bitmap_size(&self, text: &str, style: &TextStyle) -> (u32, u32) {
        let scale = PxScale::from(style.font_px.max(1.0));
        let scaled_font = self.font.as_scaled(scale);
        let mut total_w = 0u32;
        for c in text.chars() {
            let gid = scaled_font.glyph_id(c);
            total_w += scaled_font.h_advance(gid).ceil() as u32;
        }
        let ascent = scaled_font.ascent();
        let descent = scaled_font.descent();
        let min_px_top = -ascent;
        let max_px_bot = -descent;
        let outline_px = style.outline.map(|o| o.px.max(0.0)).unwrap_or(0.0);
        let ol = outline_px.ceil() as u32;
        total_w += ol * 2;
        if total_w == 0 {
            total_w = 1;
        }
        let baseline_row = (-min_px_top).ceil() as u32 + ol;
        let h = (baseline_row as f32 + max_px_bot + outline_px).ceil() as u32 + ol;
        (total_w, h.max(1))
    }

    fn draw_outline(
        &self,
        scaled_font: &ab_glyph::PxScaleFont<&FontRef<'static>>,
        text: &str,
        image: &mut RgbaImage,
        baseline_row: u32,
        outline: Outline,
    ) {
        let r = outline.px.ceil() as i32;
        let ol_f = outline.px;
        let (total_w, h) = image.dimensions();
        let mut x_cursor = 0f32;
        for c in text.chars() {
            let gid = scaled_font.glyph_id(c);
            let mut glyph = scaled_font.scaled_glyph(c);
            glyph.position = Point {
                x: x_cursor + ol_f,
                y: 0.0,
            };
            if let Some(outlined) = scaled_font.outline_glyph(glyph) {
                let b = outlined.px_bounds();
                let y_off = baseline_row as i32 + b.min.y as i32;
                outlined.draw(|gx, gy, cover| {
                    if cover <= 0.0 {
                        return;
                    }
                    let px = (b.min.x + gx as f32) as i32;
                    let py = (y_off + gy as i32) as i32;
                    for dy in -r..=r {
                        for dx in -r..=r {
                            if dx * dx + dy * dy <= r * r {
                                let sx = px + dx;
                                let sy = py + dy;
                                if sx >= 0 && sx < total_w as i32 && sy >= 0 && sy < h as i32 {
                                    let pix = image.get_pixel_mut(sx as u32, sy as u32);
                                    if pix[3] < 200 {
                                        pix[0] = outline.color[0];
                                        pix[1] = outline.color[1];
                                        pix[2] = outline.color[2];
                                        pix[3] = outline.color[3];
                                    }
                                }
                            }
                        }
                    }
                });
            }
            x_cursor += scaled_font.h_advance(gid);
        }
    }

    fn draw_fill(
        &self,
        scaled_font: &ab_glyph::PxScaleFont<&FontRef<'static>>,
        text: &str,
        image: &mut RgbaImage,
        baseline_row: u32,
        outline_px: f32,
        color: [u8; 3],
    ) {
        let (total_w, h) = image.dimensions();
        let mut x_cursor = 0f32;
        for c in text.chars() {
            let gid = scaled_font.glyph_id(c);
            let mut glyph = scaled_font.scaled_glyph(c);
            glyph.position = Point {
                x: x_cursor + outline_px,
                y: 0.0,
            };
            if let Some(outlined) = scaled_font.outline_glyph(glyph) {
                let b = outlined.px_bounds();
                let y_off = baseline_row as i32 + b.min.y as i32;
                outlined.draw(|gx, gy, cover| {
                    let px = (b.min.x + gx as f32) as u32;
                    let py = (y_off + gy as i32) as u32;
                    if px < total_w && py < h && cover > 0.0 {
                        let fg_a = cover.min(1.0);
                        let pix = image.get_pixel_mut(px, py);
                        let bg_a = pix[3] as f32 / 255.0;
                        let out_a = fg_a + bg_a * (1.0 - fg_a);
                        let out_v = if out_a > 0.0 { fg_a / out_a } else { 0.0 };
                        pix[0] = (out_v * color[0] as f32) as u8;
                        pix[1] = (out_v * color[1] as f32) as u8;
                        pix[2] = (out_v * color[2] as f32) as u8;
                        pix[3] = (out_a * 255.0) as u8;
                    }
                });
            }
            x_cursor += scaled_font.h_advance(gid);
        }
    }
}
