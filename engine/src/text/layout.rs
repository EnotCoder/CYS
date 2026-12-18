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

/// Request for fitting a localized string into a fixed-size box.
/// Widths and heights are measured in raster pixels so the result stays
/// independent of the world-unit scale.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FitRequest<'a> {
    pub text: &'a str,
    pub base_px: u32,
    pub min_px: u32,
    pub max_width_px: f32,
    /// Non-positive value means "height is not constrained".
    pub max_height_px: f32,
}

/// Result of fitting: integer font size and the lines to render.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FitResult {
    pub font_px: u32,
    pub lines: Vec<String>,
}

/// Wraps `text` into lines that fit `max_width_px`. Long single words are
/// split by characters as a last resort so no line can overflow the box.
pub fn wrap_text<F>(text: &str, max_width_px: f32, line_width_px: F) -> Vec<String>
where
    F: Fn(&str) -> f32,
{
    let max_width_px = max_width_px.max(1.0);
    let mut lines = Vec::new();

    for paragraph in text.split('\n') {
        let mut current = String::new();
        for word in paragraph.split_whitespace() {
            if line_width_px(word) > max_width_px {
                if !current.is_empty() {
                    lines.push(std::mem::take(&mut current));
                }
                let mut piece = String::new();
                for c in word.chars() {
                    let candidate = format!("{piece}{c}");
                    if !piece.is_empty() && line_width_px(&candidate) > max_width_px {
                        lines.push(std::mem::take(&mut piece));
                        piece = c.to_string();
                        continue;
                    }
                    piece = candidate;
                }
                current = piece;
                continue;
            }

            let candidate = if current.is_empty() {
                word.to_string()
            } else {
                format!("{current} {word}")
            };
            if !current.is_empty() && line_width_px(&candidate) > max_width_px {
                lines.push(std::mem::take(&mut current));
                current = word.to_string();
            } else {
                current = candidate;
            }
        }
        lines.push(current);
    }

    if lines.is_empty() {
        lines.push(String::new());
    }
    lines
}

/// Picks the largest integer font size at which the wrapped text fits both
/// the width and (when constrained) the height of the box. Never scales up
/// beyond `base_px` and never goes below `min_px`.
pub fn fit_text<F, H>(request: FitRequest<'_>, line_width_px: F, line_height_px: H) -> FitResult
where
    F: Fn(&str, u32) -> f32,
    H: Fn(u32) -> f32,
{
    let min_px = request.min_px.max(1);
    let base_px = request.base_px.max(min_px);
    let max_width_px = request.max_width_px.max(1.0);

    let original_lines: Vec<&str> = request.text.split('\n').collect();

    for font_px in (min_px..=base_px).rev() {
        let fits_width = original_lines
            .iter()
            .all(|line| line_width_px(line, font_px) <= max_width_px);
        let fits_height = request.max_height_px <= 0.0
            || original_lines.len() as f32 * line_height_px(font_px) <= request.max_height_px;
        if fits_width && fits_height {
            return FitResult {
                font_px,
                lines: original_lines.iter().map(|line| line.to_string()).collect(),
            };
        }
    }

    FitResult {
        font_px: min_px,
        lines: wrap_text(request.text, max_width_px, |line| line_width_px(line, min_px)),
    }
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

#[cfg(test)]
mod tests {
    use super::*;

    fn width(line: &str, px: u32) -> f32 {
        line.chars().count() as f32 * px as f32
    }

    fn height(px: u32) -> f32 {
        px as f32
    }

    #[test]
    fn fit_shrinks_to_an_integer_font_size() {
        let result = fit_text(
            FitRequest {
                text: "SETTINGS",
                base_px: 40,
                min_px: 12,
                max_width_px: 160.0,
                max_height_px: 0.0,
            },
            width,
            height,
        );
        assert_eq!(result.font_px, 20);
        assert_eq!(result.lines, vec!["SETTINGS".to_string()]);
    }

    #[test]
    fn fit_never_scales_up() {
        let result = fit_text(
            FitRequest {
                text: "OK",
                base_px: 40,
                min_px: 12,
                max_width_px: 1000.0,
                max_height_px: 0.0,
            },
            width,
            height,
        );
        assert_eq!(result.font_px, 40);
    }

    #[test]
    fn fit_wraps_by_words_at_minimum_size() {
        let result = fit_text(
            FitRequest {
                text: "one two three four",
                base_px: 20,
                min_px: 20,
                max_width_px: 200.0,
                max_height_px: 0.0,
            },
            width,
            height,
        );
        assert_eq!(result.font_px, 20);
        assert_eq!(result.lines, vec!["one two", "three four"]);
    }

    #[test]
    fn fit_splits_a_word_longer_than_the_box() {
        let result = fit_text(
            FitRequest {
                text: "ABCDEFGHIJ",
                base_px: 20,
                min_px: 20,
                max_width_px: 40.0,
                max_height_px: 0.0,
            },
            width,
            height,
        );
        assert_eq!(result.lines, vec!["AB", "CD", "EF", "GH", "IJ"]);
    }

    #[test]
    fn fit_respects_the_height_limit() {
        let result = fit_text(
            FitRequest {
                text: "one two three four",
                base_px: 30,
                min_px: 10,
                max_width_px: 60.0,
                max_height_px: 35.0,
            },
            width,
            height,
        );
        assert!(result.font_px <= 10 || result.lines.len() * result.font_px as usize <= 35);
        assert!(result.lines.iter().all(|line| width(line, result.font_px) <= 60.0));
    }
}
