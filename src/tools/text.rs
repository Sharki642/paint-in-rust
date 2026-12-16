//! Text-Tool: Textfeld aufziehen, tippen. Schrift, Größe, Fett/Kursiv/Unterstrichen/
//! Durchgestrichen und deckender/transparenter Hintergrund kommen aus dem „Text“-Tab.
//! Der Text wird live auf die Leinwand gerendert (Vorschau) und beim Fixieren übernommen.

use ab_glyph::{Font, FontVec, PxScale, ScaleFont};
use eframe::egui::{self, Color32, CursorIcon, Painter, Shape, Stroke};

use super::{draw_handle, Btn, OverlayCtx, Pos, Tool, ToolCtx};
use crate::canvas::{Canvas, Rgba};
use crate::fonts;

const DEFAULT_W: i32 = 180;

#[derive(Clone, Debug, PartialEq)]
pub struct TextStyle {
    /// Leer = Standardschrift (wird beim ersten Benutzen gesetzt)
    pub family: String,
    pub size_pt: f32,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub strike: bool,
    /// Hintergrund in Color 2 füllen
    pub opaque: bool,
}

impl Default for TextStyle {
    fn default() -> Self {
        Self { family: String::new(), size_pt: 11.0, bold: false, italic: false, underline: false, strike: false, opaque: false }
    }
}

pub const FONT_SIZES: [f32; 16] = [8.0, 9.0, 10.0, 11.0, 12.0, 14.0, 16.0, 18.0, 20.0, 22.0, 24.0, 26.0, 28.0, 36.0, 48.0, 72.0];

/// Eine umbrochene Zeile: Zeichen `start..end` und die x-Position vor jedem Zeichen
/// (plus die Endposition, also `end - start + 1` Werte).
#[derive(Clone, Debug)]
struct Line {
    start: usize,
    end: usize,
    xs: Vec<f32>,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum State {
    Idle,
    DrawBox { a: Pos, b: Pos },
    Editing,
    Resizing { handle: usize },
}

pub struct TextTool {
    state: State,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    text: Vec<char>,
    cursor: usize,
    lines: Vec<Line>,
    line_h: f32,
    key: Option<(TextStyle, Rgba, Rgba)>,
}

fn px_size(pt: f32) -> f32 {
    pt * 96.0 / 72.0
}

/// Zeilenumbruch an Leerzeichen (notfalls mitten im Wort), harte Umbrüche bei '\n'.
fn layout<F: Font, SF: ScaleFont<F>>(text: &[char], font: &SF, width: f32) -> Vec<Line> {
    let mut lines = Vec::new();
    let n = text.len();
    let mut start = 0;
    let mut xs = vec![0.0f32];
    let mut prev: Option<ab_glyph::GlyphId> = None;
    let mut last_space: Option<usize> = None;

    let advance = |prev: Option<ab_glyph::GlyphId>, c: char| {
        let g = font.glyph_id(c);
        let k = prev.map_or(0.0, |p| font.kern(p, g));
        (g, k, font.h_advance(g))
    };

    let mut idx = 0;
    while idx <= n {
        if idx == n || text[idx] == '\n' {
            lines.push(Line { start, end: idx, xs: std::mem::replace(&mut xs, vec![0.0]) });
            start = idx + 1;
            prev = None;
            last_space = None;
            idx += 1;
            continue;
        }
        let c = text[idx];
        let (g, k, adv) = advance(prev, c);
        let x = *xs.last().unwrap();
        if x + k + adv > width && idx > start && c != ' ' {
            // Umbruch nach dem letzten Leerzeichen, sonst vor diesem Zeichen
            let brk = last_space.map_or(idx, |s| s + 1);
            let keep = brk - start;
            let rest: Vec<char> = text[brk..idx].to_vec();
            xs.truncate(keep + 1);
            lines.push(Line { start, end: brk, xs: std::mem::replace(&mut xs, vec![0.0]) });
            start = brk;
            prev = None;
            last_space = None;
            for ch in rest {
                let (g2, k2, a2) = advance(prev, ch);
                xs.push(xs.last().unwrap() + k2 + a2);
                prev = Some(g2);
            }
            let (g, k, adv) = advance(prev, c);
            xs.push(xs.last().unwrap() + k + adv);
            prev = Some(g);
        } else {
            xs.push(x + k + adv);
            prev = Some(g);
        }
        if c == ' ' {
            last_space = Some(idx);
        }
        idx += 1;
    }
    lines
}

impl Default for TextTool {
    fn default() -> Self {
        Self {
            state: State::Idle,
            x: 0,
            y: 0,
            w: DEFAULT_W,
            h: 20,
            text: Vec::new(),
            cursor: 0,
            lines: Vec::new(),
            line_h: 16.0,
            key: None,
        }
    }
}

impl TextTool {
    fn font(style: &TextStyle) -> Option<std::sync::Arc<FontVec>> {
        let fam = if style.family.is_empty() { fonts::default_family() } else { style.family.clone() };
        fonts::load(&fam, style.bold, style.italic)
    }

    fn eff_h(&self) -> i32 {
        self.h.max((self.lines.len().max(1) as f32 * self.line_h).ceil() as i32)
    }

    /// Text neu umbrechen und als Vorschau auf die Leinwand zeichnen.
    fn render(&mut self, ctx: &mut ToolCtx) {
        ctx.revert();
        let style = ctx.settings.text.clone();
        let (fg, bg) = (ctx.colors.color1, ctx.colors.color2);
        self.key = Some((style.clone(), fg, bg));
        let Some(font) = Self::font(&style) else { return };
        let px = px_size(style.size_pt);
        let sf = font.as_scaled(PxScale::from(px));
        self.line_h = (sf.height() + sf.line_gap()).ceil();
        self.lines = layout(&self.text, &sf, self.w as f32);
        if self.text.is_empty() && !style.opaque {
            return;
        }
        if style.opaque {
            ctx.canvas.fill_rect(self.x, self.y, self.w, self.eff_h(), bg);
        }
        let ascent = sf.ascent();
        for (li, line) in self.lines.iter().enumerate() {
            let top = self.y as f32 + li as f32 * self.line_h;
            let baseline = top + ascent;
            for (k, i) in (line.start..line.end).enumerate() {
                let c = self.text[i];
                if c.is_whitespace() {
                    continue;
                }
                let mut glyph = sf.scaled_glyph(c);
                glyph.position = ab_glyph::point(self.x as f32 + line.xs[k], baseline);
                draw_glyph(ctx.canvas, &*font, glyph, fg);
            }
            // Linien nur bis zum letzten sichtbaren Zeichen (ohne Leerzeichen am Zeilenende)
            let visible = (line.start..line.end).rev().find(|&i| !self.text[i].is_whitespace()).map_or(0, |i| i + 1 - line.start);
            let (x0, x1) = (self.x as f32 + line.xs[0], self.x as f32 + line.xs[visible]);
            let thick = (px / 15.0).round().max(1.0) as i32;
            let mut deco = |y: f32| {
                ctx.canvas.fill_rect(x0.round() as i32, y.round() as i32, (x1 - x0).round() as i32, thick, fg);
            };
            if style.underline {
                deco(baseline + px * 0.1);
            }
            if style.strike {
                deco(baseline - px * 0.28);
            }
        }
    }

    fn inside(&self, p: Pos) -> bool {
        p.x >= self.x && p.x < self.x + self.w && p.y >= self.y && p.y < self.y + self.eff_h()
    }

    fn handles(&self) -> Vec<(f32, f32)> {
        let (l, t) = (self.x as f32, self.y as f32);
        let (r, b) = (l + self.w as f32, t + self.eff_h() as f32);
        let (mx, my) = ((l + r) / 2.0, (t + b) / 2.0);
        vec![(l, t), (mx, t), (r, t), (r, my), (r, b), (mx, b), (l, b), (l, my)]
    }

    fn hit_handle(&self, p: Pos, radius: f32) -> Option<usize> {
        let (px, py) = (p.x as f32 + 0.5, p.y as f32 + 0.5);
        self.handles().iter().position(|&(hx, hy)| (hx - px).abs() <= radius && (hy - py).abs() <= radius)
    }

    /// Zeile, in der der Cursor steht (an Umbrüchen zählt die folgende Zeile).
    fn cursor_line(&self) -> usize {
        let c = self.cursor;
        for (i, l) in self.lines.iter().enumerate() {
            let next_starts_here = self.lines.get(i + 1).is_some_and(|n| n.start == c);
            if c >= l.start && c <= l.end && !next_starts_here {
                return i;
            }
        }
        self.lines.len().saturating_sub(1)
    }

    fn cursor_xy(&self) -> (f32, f32) {
        let li = self.cursor_line();
        let Some(l) = self.lines.get(li) else { return (self.x as f32, self.y as f32) };
        let k = self.cursor.clamp(l.start, l.end) - l.start;
        (self.x as f32 + l.xs[k], self.y as f32 + li as f32 * self.line_h)
    }

    /// Nächstgelegene Zeichenposition zu einem Punkt in Bildkoordinaten.
    fn index_at(&self, x: f32, y: f32) -> usize {
        if self.lines.is_empty() {
            return 0;
        }
        let li = (((y - self.y as f32) / self.line_h).floor().max(0.0) as usize).min(self.lines.len() - 1);
        let l = &self.lines[li];
        let rel = x - self.x as f32;
        let k = (0..l.xs.len())
            .min_by(|&a, &b| (l.xs[a] - rel).abs().total_cmp(&(l.xs[b] - rel).abs()))
            .unwrap_or(0);
        l.start + k
    }

    fn insert(&mut self, s: &str) {
        for c in s.chars().filter(|c| *c == '\n' || !c.is_control()) {
            self.text.insert(self.cursor, c);
            self.cursor += 1;
        }
    }

    fn commit_or_discard(&mut self, ctx: &mut ToolCtx) {
        if self.text.is_empty() {
            ctx.revert();
        }
        ctx.commit();
        self.state = State::Idle;
        self.text.clear();
        self.cursor = 0;
    }
}

/// Glyphe mit Kantenglättung (Abdeckung → Deckkraft) auf die Leinwand zeichnen.
fn draw_glyph(canvas: &mut Canvas, font: &FontVec, glyph: ab_glyph::Glyph, c: Rgba) {
    let Some(og) = font.outline_glyph(glyph) else { return };
    let b = og.px_bounds();
    og.draw(|gx, gy, cov| {
        let a = (cov.clamp(0.0, 1.0) * c[3] as f32).round() as u8;
        if a > 0 {
            canvas.blend_pixel(b.min.x as i32 + gx as i32, b.min.y as i32 + gy as i32, [c[0], c[1], c[2], a]);
        }
    });
}

impl Tool for TextTool {
    fn on_press(&mut self, ctx: &mut ToolCtx, pos: Pos, _btn: Btn) {
        if self.state == State::Editing {
            if let Some(h) = self.hit_handle(pos, ctx.grab_radius().min(4.0)) {
                self.state = State::Resizing { handle: h };
                return;
            }
            if self.inside(pos) {
                self.cursor = self.index_at(pos.x as f32 + 0.5, pos.y as f32 + 0.5);
                return;
            }
            // Klick daneben: Text fixieren (wie im Original wird kein neues Feld begonnen)
            self.commit_or_discard(ctx);
            return;
        }
        self.state = State::DrawBox { a: pos, b: pos };
    }

    fn on_drag(&mut self, ctx: &mut ToolCtx, pos: Pos) {
        match self.state {
            State::DrawBox { a, .. } => self.state = State::DrawBox { a, b: pos },
            State::Resizing { handle } => {
                let (mut l, mut t, mut r, mut b) = (self.x, self.y, self.x + self.w, self.y + self.h);
                if matches!(handle, 0 | 6 | 7) {
                    l = pos.x.min(r - 10);
                }
                if matches!(handle, 2..=4) {
                    r = pos.x.max(l + 10);
                }
                if matches!(handle, 0..=2) {
                    t = pos.y.min(b - 5);
                }
                if matches!(handle, 4..=6) {
                    b = pos.y.max(t + 5);
                }
                (self.x, self.y, self.w, self.h) = (l, t, r - l, b - t);
                self.render(ctx);
            }
            State::Editing | State::Idle => {}
        }
    }

    fn on_release(&mut self, ctx: &mut ToolCtx, pos: Pos) {
        self.on_drag(ctx, pos);
        match self.state {
            State::DrawBox { a, b } => {
                let (l, t) = (a.x.min(b.x), a.y.min(b.y));
                let (w, h) = ((a.x - b.x).abs() + 1, (a.y - b.y).abs() + 1);
                self.x = l;
                self.y = t;
                // Nur geklickt → Standardbreite, eine Zeile hoch
                (self.w, self.h) = if w < 8 && h < 8 { (DEFAULT_W, 1) } else { (w.max(10), h) };
                self.text.clear();
                self.cursor = 0;
                self.state = State::Editing;
                self.render(ctx);
            }
            State::Resizing { .. } => self.state = State::Editing,
            _ => {}
        }
    }

    fn on_events(&mut self, ctx: &mut ToolCtx, events: &[egui::Event]) {
        if self.state != State::Editing {
            return;
        }
        let mut changed = false;
        for e in events {
            match e {
                egui::Event::Text(s) => {
                    self.insert(s);
                    changed = true;
                }
                egui::Event::Paste(s) => {
                    self.insert(&s.replace("\r\n", "\n"));
                    changed = true;
                }
                egui::Event::Key { key, pressed: true, .. } => match key {
                    egui::Key::Backspace if self.cursor > 0 => {
                        self.cursor -= 1;
                        self.text.remove(self.cursor);
                        changed = true;
                    }
                    egui::Key::Delete if self.cursor < self.text.len() => {
                        self.text.remove(self.cursor);
                        changed = true;
                    }
                    egui::Key::Enter => {
                        self.insert("\n");
                        changed = true;
                    }
                    egui::Key::ArrowLeft => self.cursor = self.cursor.saturating_sub(1),
                    egui::Key::ArrowRight => self.cursor = (self.cursor + 1).min(self.text.len()),
                    egui::Key::Home => {
                        if let Some(l) = self.lines.get(self.cursor_line()) {
                            self.cursor = l.start;
                        }
                    }
                    egui::Key::End => {
                        if let Some(l) = self.lines.get(self.cursor_line()) {
                            self.cursor = l.end;
                        }
                    }
                    egui::Key::ArrowUp | egui::Key::ArrowDown => {
                        let (cx, cy) = self.cursor_xy();
                        let dy = if *key == egui::Key::ArrowUp { -0.5 } else { 1.5 };
                        let ty = cy + dy * self.line_h;
                        if ty >= self.y as f32 {
                            self.cursor = self.index_at(cx, ty);
                        }
                    }
                    egui::Key::Escape => {
                        self.commit_or_discard(ctx);
                        return;
                    }
                    _ => {}
                },
                _ => {}
            }
        }
        if changed {
            self.render(ctx);
        }
    }

    fn wants_keyboard(&self) -> bool {
        self.state == State::Editing
    }

    fn refresh(&mut self, ctx: &mut ToolCtx) {
        let key = (ctx.settings.text.clone(), ctx.colors.color1, ctx.colors.color2);
        if matches!(self.state, State::Editing) && self.key.as_ref() != Some(&key) {
            self.render(ctx);
        }
    }

    fn finish(&mut self, ctx: &mut ToolCtx) {
        if self.text.is_empty() {
            ctx.revert();
        }
        self.state = State::Idle;
        self.text.clear();
        self.cursor = 0;
    }

    fn is_busy(&self) -> bool {
        self.state != State::Idle
    }

    fn status_size(&self) -> Option<(u32, u32)> {
        match self.state {
            State::DrawBox { a, b } => Some(((a.x - b.x).unsigned_abs() + 1, (a.y - b.y).unsigned_abs() + 1)),
            State::Editing | State::Resizing { .. } => Some((self.w as u32, self.eff_h() as u32)),
            State::Idle => None,
        }
    }

    fn draw_overlay(&self, painter: &Painter, ov: &OverlayCtx) {
        let v = ov.view;
        let dashed = |r: egui::Rect| {
            let pts = [r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom(), r.left_top()];
            painter.extend(Shape::dashed_line(&pts, Stroke::new(1.0_f32, Color32::from_rgb(0, 120, 215)), 4.0, 3.0));
        };
        match self.state {
            State::DrawBox { a, b } => {
                let (l, t) = (a.x.min(b.x), a.y.min(b.y));
                dashed(v.pixel_rect(l, t, (a.x - b.x).abs() + 1, (a.y - b.y).abs() + 1));
            }
            State::Editing | State::Resizing { .. } => {
                dashed(v.pixel_rect(self.x, self.y, self.w, self.eff_h()));
                for (x, y) in self.handles() {
                    draw_handle(painter, v.to_screen(x, y));
                }
                // Textcursor
                let (cx, cy) = self.cursor_xy();
                let top = v.to_screen(cx, cy);
                let bottom = v.to_screen(cx, cy + self.line_h);
                painter.line_segment([top, bottom], Stroke::new(1.5_f32, Color32::BLACK));
            }
            State::Idle => {}
        }
    }

    fn cursor(&self, hover: Option<Pos>, zoom: f32) -> CursorIcon {
        if let Some(p) = hover.filter(|_| self.state == State::Editing) {
            if let Some(h) = self.hit_handle(p, (5.0 / zoom).clamp(1.0, 4.0)) {
                return match h {
                    0 | 4 => CursorIcon::ResizeNwSe,
                    2 | 6 => CursorIcon::ResizeNeSw,
                    1 | 5 => CursorIcon::ResizeVertical,
                    _ => CursorIcon::ResizeHorizontal,
                };
            }
            if self.inside(p) {
                return CursorIcon::Text;
            }
        }
        CursorIcon::Text
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wraps_at_spaces_and_newlines() {
        let Some(font) = TextTool::font(&TextStyle::default()) else { return }; // keine Systemschrift → überspringen
        let sf = font.as_scaled(PxScale::from(16.0));
        let text: Vec<char> = "hello world again\nx".chars().collect();
        let one_word = sf.h_advance(sf.glyph_id('h')) * 7.0;
        let lines = layout(&text, &sf, one_word);
        assert!(lines.len() >= 4, "{lines:?}");
        for l in &lines {
            assert_eq!(l.xs.len(), l.end - l.start + 1);
        }
        assert_eq!(lines.last().unwrap().start, text.len() - 1);
    }
}
