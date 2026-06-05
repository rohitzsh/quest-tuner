//! A tiny software renderer: fills rectangles and draws bitmap text into an
//! ARGB `u32` buffer. No GPU, no platform deps — `app-main` just hands it a
//! `softbuffer` framebuffer.

use crate::font::{self, GLYPH_H, GLYPH_W};
use crate::screen::{LineStyle, ViewModel};
use crate::theme;

/// Draw the full frame for `vm` into `buffer` (`width * height`, ARGB).
pub fn draw(vm: &ViewModel, buffer: &mut [u32], width: usize, height: usize) {
    if width == 0 || height == 0 || buffer.len() < width * height {
        return;
    }
    let mut fb = Frame { buffer, width, height };
    fb.clear(theme::BG);

    let w = width as i32;
    let h = height as i32;
    let m = theme::MARGIN;

    // Subtle content panel behind the body region for contrast.
    fb.fill_rect(m / 2, m / 2, w - m, h - m, theme::PANEL);

    // Title + accent underline.
    fb.text(&vm.title, m, m, theme::TITLE_SCALE, theme::ACCENT);
    let title_bottom = m + GLYPH_H as i32 * theme::TITLE_SCALE + 14;
    fb.fill_rect(m, title_bottom, w - 2 * m, 3, theme::ACCENT);

    // Body lines.
    let mut y = title_bottom + 22;
    let line_h = GLYPH_H as i32 * theme::BODY_SCALE + 12;
    for line in &vm.body {
        if y > h - m {
            break;
        }
        fb.text(&line.text, m, y, theme::BODY_SCALE, style_color(line.style));
        y += line_h;
    }

    // Menu items, bottom-anchored. Focused item gets a filled panel + bar.
    let _ = y; // body height no longer constrains item layout
    for (i, rect) in item_layout(vm.items.len(), width, height) {
        let item = &vm.items[i];
        let focused = i == vm.focus;
        let (rx, ry, rw, rh) = rect;
        if focused {
            fb.fill_rect(rx, ry, rw, rh, theme::FOCUS_BG);
            fb.fill_rect(rx, ry, 8, rh, theme::FOCUS_BAR);
        }
        let color = if !item.enabled {
            theme::DISABLED
        } else if focused {
            theme::TEXT
        } else {
            theme::TEXT_DIM
        };
        let text_y = ry + (rh - GLYPH_H as i32 * theme::ITEM_SCALE) / 2;
        fb.text(&item.label, rx + 24, text_y, theme::ITEM_SCALE, color);
    }
}

/// Pure layout for menu items: returns `(index, (x, y, w, h))` rectangles,
/// bottom-anchored. Shared by [`draw`] and pointer hit-testing so the two never
/// disagree.
pub(crate) fn item_layout(count: usize, width: usize, height: usize) -> Vec<(usize, (i32, i32, i32, i32))> {
    let w = width as i32;
    let h = height as i32;
    let m = theme::MARGIN;
    let item_h = theme::ITEM_HEIGHT;
    let gap = theme::ITEM_GAP;
    let total = count as i32 * (item_h + gap);
    let mut iy = h - m - total;
    let mut out = Vec::with_capacity(count);
    for i in 0..count {
        out.push((i, (m, iy, w - 2 * m, item_h)));
        iy += item_h + gap;
    }
    out
}

/// The item index whose rectangle contains `(px, py)`, if any.
pub(crate) fn hit_test(count: usize, px: i32, py: i32, width: usize, height: usize) -> Option<usize> {
    for (i, (rx, ry, rw, rh)) in item_layout(count, width, height) {
        if px >= rx && px < rx + rw && py >= ry && py < ry + rh {
            return Some(i);
        }
    }
    None
}

fn style_color(style: LineStyle) -> u32 {
    match style {
        LineStyle::Normal => theme::TEXT,
        LineStyle::Dim => theme::TEXT_DIM,
        LineStyle::Ok => theme::OK,
        LineStyle::Warn => theme::WARN,
        LineStyle::Accent => theme::ACCENT,
    }
}

struct Frame<'a> {
    buffer: &'a mut [u32],
    width: usize,
    height: usize,
}

impl Frame<'_> {
    fn clear(&mut self, color: u32) {
        self.buffer[..self.width * self.height].fill(color);
    }

    fn fill_rect(&mut self, x: i32, y: i32, w: i32, h: i32, color: u32) {
        let x0 = x.max(0);
        let y0 = y.max(0);
        let x1 = (x + w).min(self.width as i32);
        let y1 = (y + h).min(self.height as i32);
        for yy in y0..y1 {
            for xx in x0..x1 {
                self.buffer[yy as usize * self.width + xx as usize] = color;
            }
        }
    }

    /// Draw a string at scale `s`, advancing one blank column between glyphs.
    fn text(&mut self, s: &str, x: i32, y: i32, s_scale: i32, color: u32) {
        let mut cx = x;
        let advance = (GLYPH_W as i32 + 1) * s_scale;
        for ch in s.chars() {
            self.glyph(ch, cx, y, s_scale, color);
            cx += advance;
        }
    }

    fn glyph(&mut self, ch: char, x: i32, y: i32, s: i32, color: u32) {
        let g = font::glyph(ch);
        for row in 0..GLYPH_H {
            for col in 0..GLYPH_W {
                if font::pixel(&g, col, row) {
                    self.fill_rect(x + col as i32 * s, y + row as i32 * s, s, s, color);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::screen::{BodyLine, MenuItem, Action, Screen};

    fn sample() -> ViewModel {
        ViewModel {
            title: "HELLO".into(),
            body: vec![BodyLine::normal("Mode: ready"), BodyLine::warn("careful")],
            items: vec![
                MenuItem::new("Apply", Action::Go(Screen::Apply)),
                MenuItem::new("Back", Action::Back),
            ],
            focus: 0,
        }
    }

    #[test]
    fn draws_pixels_for_nonempty_view() {
        let (w, h) = (400usize, 300usize);
        let mut buf = vec![0u32; w * h];
        draw(&sample(), &mut buf, w, h);
        assert!(buf.iter().any(|&p| p == theme::ACCENT), "title accent missing");
        assert!(buf.iter().any(|&p| p == theme::FOCUS_BG), "focus panel missing");
    }

    #[test]
    fn handles_undersized_buffer_gracefully() {
        let mut buf = vec![0u32; 10];
        // Claims 400x300 but buffer is tiny — must not panic / OOB.
        draw(&sample(), &mut buf, 400, 300);
    }

    #[test]
    fn zero_dimensions_are_safe() {
        let mut buf: Vec<u32> = vec![];
        draw(&sample(), &mut buf, 0, 0);
    }
}
