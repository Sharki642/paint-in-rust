//! View-Funktionen: Lineale, Gitterlinien, Vollbild, Miniaturansicht.

use std::f32::consts::FRAC_PI_2;

use eframe::egui::{self, epaint::TextShape, Align2, Color32, FontId, Painter, Pos2, Rect, Stroke, Vec2};

use super::{PaintApp, CANVAS_MARGIN};

const RULER: f32 = 18.0;
const RULER_BG: Color32 = Color32::from_rgb(250, 250, 250);
const TICK: Color32 = Color32::from_gray(90);

/// Abstand der beschrifteten Striche in Bildpixeln (≥ ~50 Bildschirmpunkte).
fn major_step(zoom: f32) -> u32 {
    const STEPS: [u32; 14] = [1, 2, 5, 10, 20, 25, 50, 100, 200, 250, 500, 1000, 2000, 5000];
    STEPS.iter().copied().find(|&s| s as f32 * zoom >= 50.0).unwrap_or(10000)
}

/// Ein Lineal. `origin` = Bildschirmkoordinate von Bildpixel 0 entlang der Achse.
fn draw_ruler(painter: &Painter, rect: Rect, horizontal: bool, origin: f32, zoom: f32, cursor: Option<i32>) {
    painter.rect_filled(rect, 0.0, RULER_BG);
    let (lo, hi) = if horizontal { (rect.left(), rect.right()) } else { (rect.top(), rect.bottom()) };
    let edge = if horizontal { rect.bottom() } else { rect.right() };
    // Trennlinie zur Arbeitsfläche
    let border = if horizontal {
        [Pos2::new(lo, edge - 0.5), Pos2::new(hi, edge - 0.5)]
    } else {
        [Pos2::new(edge - 0.5, lo), Pos2::new(edge - 0.5, hi)]
    };
    painter.line_segment(border, Stroke::new(1.0_f32, Color32::from_gray(180)));

    let major = major_step(zoom);
    let minor = major as f32 / if major % 10 == 0 { 10.0 } else { 5.0 };
    let first = ((lo - origin) / zoom / minor).floor() as i64;
    let last = ((hi - origin) / zoom / minor).ceil() as i64;
    let tick = |pos: f32, len: f32| {
        let p = if horizontal {
            [Pos2::new(pos, edge), Pos2::new(pos, edge - len)]
        } else {
            [Pos2::new(edge, pos), Pos2::new(edge - len, pos)]
        };
        painter.line_segment(p, Stroke::new(1.0_f32, TICK));
    };
    for k in first..=last {
        let v = k as f32 * minor;
        let pos = (origin + v * zoom).round() + 0.5;
        if pos < lo || pos > hi {
            continue;
        }
        let is_major = (v.round() as i64) % major as i64 == 0 && (v - v.round()).abs() < 1e-3;
        if is_major {
            tick(pos, RULER - 2.0);
            let galley = painter.layout_no_wrap(format!("{}", v.round() as i64), FontId::proportional(9.0), TICK);
            if horizontal {
                painter.galley(Pos2::new(pos + 2.0, rect.top() + 1.0), galley, TICK);
            } else {
                // senkrecht beschriftet, wie im Original
                let shape = TextShape::new(Pos2::new(rect.left() + 1.0, pos - 2.0), galley, TICK).with_angle(-FRAC_PI_2);
                painter.add(shape);
            }
        } else {
            tick(pos, 4.0);
        }
    }

    // Markierung der Mausposition
    if let Some(c) = cursor {
        let pos = origin + (c as f32 + 0.5) * zoom;
        if pos >= lo && pos <= hi {
            let p = if horizontal {
                [Pos2::new(pos, rect.top()), Pos2::new(pos, edge)]
            } else {
                [Pos2::new(rect.left(), pos), Pos2::new(edge, pos)]
            };
            painter.line_segment(p, Stroke::new(1.0_f32, Color32::from_rgb(0, 120, 215)));
        }
    }
}

/// Gitterlinien über der Leinwand. Abstand verdoppelt sich, bis er ≥ 8 Punkte ist.
pub fn draw_grid(painter: &Painter, canvas_rect: Rect, zoom: f32, w: u32, h: u32) {
    let mut step = 1u32;
    while (step as f32) * zoom < 8.0 {
        step *= 2;
    }
    let clip = painter.clip_rect().intersect(canvas_rect);
    if !clip.is_positive() {
        return;
    }
    let stroke = Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(128, 128, 128, 110));
    let x0 = (((clip.left() - canvas_rect.left()) / zoom) as u32 / step) * step;
    let mut x = x0;
    while x <= w {
        let sx = (canvas_rect.left() + x as f32 * zoom).round() + 0.5;
        if sx > clip.right() {
            break;
        }
        painter.line_segment([Pos2::new(sx, clip.top()), Pos2::new(sx, clip.bottom())], stroke);
        x += step;
    }
    let y0 = (((clip.top() - canvas_rect.top()) / zoom) as u32 / step) * step;
    let mut y = y0;
    while y <= h {
        let sy = (canvas_rect.top() + y as f32 * zoom).round() + 0.5;
        if sy > clip.bottom() {
            break;
        }
        painter.line_segment([Pos2::new(clip.left(), sy), Pos2::new(clip.right(), sy)], stroke);
        y += step;
    }
}

impl PaintApp {
    /// Lineale oben und links (nutzen den Scroll-Zustand des letzten Frames).
    pub(super) fn rulers(&mut self, ui: &mut egui::Ui) {
        let origin = self.last_viewport.min + Vec2::splat(CANVAS_MARGIN) - self.last_offset;
        let zoom = self.zoom;
        let cursor = self.cursor_pos;
        egui::TopBottomPanel::top("ruler_h")
            .exact_height(RULER)
            .frame(egui::Frame::NONE)
            .show_inside(ui, |ui| {
                let r = ui.max_rect();
                let p = ui.painter_at(r);
                draw_ruler(&p, r, true, origin.x, zoom, cursor.map(|c| c.0));
            });
        egui::SidePanel::left("ruler_v")
            .exact_width(RULER)
            .resizable(false)
            .frame(egui::Frame::NONE)
            .show_inside(ui, |ui| {
                let r = ui.max_rect();
                let p = ui.painter_at(r);
                draw_ruler(&p, r, false, origin.y, zoom, cursor.map(|c| c.1));
            });
    }

    pub fn enter_fullscreen(&mut self, ctx: &egui::Context) {
        self.finish_tool();
        self.fullscreen = true;
        self.fullscreen_just_entered = true;
        ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(true));
    }

    /// Vollbild wie im Original: nur das Bild auf schwarzem Grund.
    pub(super) fn fullscreen_view(&mut self, ctx: &egui::Context) {
        egui::CentralPanel::default().frame(egui::Frame::default().fill(Color32::BLACK)).show(ctx, |ui| {
            let avail = ui.max_rect();
            let img = Vec2::new(self.canvas.width() as f32, self.canvas.height() as f32);
            // 100 %, nur bei Bedarf verkleinern
            let scale = (avail.width() / img.x).min(avail.height() / img.y).min(1.0);
            let r = Rect::from_center_size(avail.center(), img * scale);
            if let Some(tex) = &self.texture {
                let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
                ui.painter().image(tex.id(), r, uv, Color32::WHITE);
            }
        });
        let exit = ctx.input(|i| {
            i.pointer.any_pressed() || i.events.iter().any(|e| matches!(e, egui::Event::Key { pressed: true, .. }))
        });
        if exit && !self.fullscreen_just_entered {
            self.fullscreen = false;
            ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(false));
        }
        self.fullscreen_just_entered = false;
    }

    /// Kleines Fenster mit dem ganzen Bild.
    pub(super) fn thumbnail_window(&mut self, ctx: &egui::Context) {
        if !self.show_thumbnail {
            return;
        }
        let Some(tex) = self.texture.as_ref().map(|t| t.id()) else { return };
        let img = Vec2::new(self.canvas.width() as f32, self.canvas.height() as f32);
        let scale = (220.0 / img.x).min(160.0 / img.y).min(1.0);
        egui::Window::new("Thumbnail")
            .open(&mut self.show_thumbnail)
            .resizable(false)
            .collapsible(false)
            .anchor(Align2::RIGHT_TOP, Vec2::new(-12.0, 150.0))
            .show(ctx, |ui| {
                let (r, _) = ui.allocate_exact_size(img * scale, egui::Sense::hover());
                let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
                ui.painter().image(tex, r, uv, Color32::WHITE);
            });
    }
}

#[cfg(test)]
mod tests {
    use super::major_step;

    #[test]
    fn ruler_steps_are_readable() {
        assert_eq!(major_step(1.0), 50);
        assert_eq!(major_step(8.0), 10);
        assert_eq!(major_step(0.125), 500);
    }
}
