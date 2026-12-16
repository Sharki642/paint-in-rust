//! Eigene Icons – alle mit dem egui-Painter gezeichnet (keine Bilddateien, nichts von Windows).
//! Entworfen auf einem 16×16-Raster und auf das Ziel-Rechteck skaliert.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use eframe::egui::{self, Color32, FontId, Painter, Pos2, Rect, Shape, Stroke};

use crate::canvas::{Canvas, Rgba};
use crate::raster::{ellipse, stroke};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    Paste,
    Cut,
    Copy,
    Select,
    Crop,
    Resize,
    Rotate,
    Pencil,
    Fill,
    Text,
    Eraser,
    Picker,
    Magnifier,
    Brush,
    Size,
    EditColors,
    Save,
    Undo,
    Redo,
    ZoomIn,
    ZoomOut,
    Zoom100,
    FullScreen,
    Outline,
    ShapeFill,
}

const INK: Color32 = Color32::from_rgb(50, 50, 55);
const BLUE: Color32 = Color32::from_rgb(30, 110, 200);
const PAPER: Color32 = Color32::WHITE;

/// Zeichenstift auf dem 16er-Raster.
struct Pen<'a> {
    p: &'a Painter,
    r: Rect,
}

impl Pen<'_> {
    fn pt(&self, x: f32, y: f32) -> Pos2 {
        Pos2::new(self.r.left() + x / 16.0 * self.r.width(), self.r.top() + y / 16.0 * self.r.height())
    }
    fn s(&self, w: f32) -> f32 {
        w * self.r.width() / 16.0
    }
    fn line(&self, a: (f32, f32), b: (f32, f32), w: f32, c: Color32) {
        self.p.line_segment([self.pt(a.0, a.1), self.pt(b.0, b.1)], Stroke::new(self.s(w), c));
    }
    fn poly(&self, pts: &[(f32, f32)], fill: Color32, outline: Color32) {
        let v: Vec<Pos2> = pts.iter().map(|&(x, y)| self.pt(x, y)).collect();
        self.p.add(Shape::convex_polygon(v, fill, Stroke::new(self.s(0.9), outline)));
    }
    fn rect(&self, x0: f32, y0: f32, x1: f32, y1: f32, fill: Color32, outline: Color32) {
        self.poly(&[(x0, y0), (x1, y0), (x1, y1), (x0, y1)], fill, outline);
    }
    fn circle(&self, x: f32, y: f32, r: f32, fill: Color32, outline: Color32) {
        self.p.circle(self.pt(x, y), self.s(r), fill, Stroke::new(self.s(0.9), outline));
    }
    fn ring(&self, x: f32, y: f32, r: f32, w: f32, c: Color32) {
        self.p.circle_stroke(self.pt(x, y), self.s(r), Stroke::new(self.s(w), c));
    }
    fn dashed(&self, pts: &[(f32, f32)], c: Color32) {
        let v: Vec<Pos2> = pts.iter().map(|&(x, y)| self.pt(x, y)).collect();
        self.p.extend(Shape::dashed_line(&v, Stroke::new(self.s(1.0), c), self.s(2.0), self.s(1.5)));
    }
    /// Kreisbogen (Grad) mit Pfeilspitze am Ende.
    fn arc_arrow(&self, cx: f32, cy: f32, r: f32, a0: f32, a1: f32, c: Color32) {
        let n = 16;
        let pts: Vec<Pos2> = (0..=n)
            .map(|i| {
                let a = (a0 + (a1 - a0) * i as f32 / n as f32).to_radians();
                self.pt(cx + r * a.cos(), cy + r * a.sin())
            })
            .collect();
        self.p.add(Shape::line(pts, Stroke::new(self.s(1.6), c)));
        let a = a1.to_radians();
        let tip = (cx + r * a.cos(), cy + r * a.sin());
        // Tangente in Laufrichtung
        let dir = if a1 > a0 { a + FRAC_PI_2 } else { a - FRAC_PI_2 };
        let (dx, dy) = (dir.cos(), dir.sin());
        let (nx, ny) = (-dy, dx);
        let back = (tip.0 - dx * 3.0, tip.1 - dy * 3.0);
        self.poly(
            &[
                (tip.0 + dx * 1.2, tip.1 + dy * 1.2),
                (back.0 + nx * 2.2, back.1 + ny * 2.2),
                (back.0 - nx * 2.2, back.1 - ny * 2.2),
            ],
            c,
            c,
        );
    }
}

fn magnifier(pen: &Pen, sign: Option<char>) {
    pen.circle(6.5, 6.5, 4.6, Color32::from_rgb(225, 240, 252), INK);
    pen.ring(6.5, 6.5, 4.6, 1.4, INK);
    pen.line((10.0, 10.0), (14.5, 14.5), 2.6, INK);
    match sign {
        Some('+') => {
            pen.line((4.2, 6.5), (8.8, 6.5), 1.3, INK);
            pen.line((6.5, 4.2), (6.5, 8.8), 1.3, INK);
        }
        Some('-') => pen.line((4.2, 6.5), (8.8, 6.5), 1.3, INK),
        Some('1') => pen.line((6.5, 4.0), (6.5, 9.0), 1.3, INK),
        _ => {}
    }
}

/// Zeichnet `icon` in `rect`.
pub fn paint(painter: &Painter, icon: Icon, rect: Rect) {
    let pen = Pen { p: painter, r: rect };
    match icon {
        Icon::Paste => {
            pen.rect(2.0, 3.0, 11.0, 14.5, Color32::from_rgb(196, 140, 80), Color32::from_rgb(120, 80, 40));
            pen.rect(4.0, 1.5, 9.0, 4.5, Color32::from_gray(200), INK);
            pen.rect(7.0, 6.0, 14.5, 15.5, PAPER, INK);
            for y in [8.5, 10.5, 12.5] {
                pen.line((8.5, y), (13.0, y), 0.8, Color32::from_gray(150));
            }
        }
        Icon::Cut => {
            pen.line((5.5, 10.0), (11.5, 1.5), 1.3, INK);
            pen.line((10.5, 10.0), (4.5, 1.5), 1.3, INK);
            pen.ring(4.5, 12.3, 2.2, 1.3, Color32::from_rgb(200, 40, 40));
            pen.ring(11.5, 12.3, 2.2, 1.3, Color32::from_rgb(200, 40, 40));
        }
        Icon::Copy => {
            pen.rect(2.0, 1.5, 10.0, 11.5, PAPER, INK);
            pen.rect(6.0, 4.5, 14.0, 14.5, PAPER, INK);
            for y in [7.0, 9.0, 11.0] {
                pen.line((7.5, y), (12.5, y), 0.8, Color32::from_gray(150));
            }
        }
        Icon::Select => {
            pen.rect(2.5, 3.5, 13.5, 12.5, Color32::from_rgba_unmultiplied(200, 225, 250, 120), Color32::TRANSPARENT);
            pen.dashed(&[(2.5, 3.5), (13.5, 3.5), (13.5, 12.5), (2.5, 12.5), (2.5, 3.5)], INK);
        }
        Icon::Crop => {
            pen.line((4.0, 1.0), (4.0, 12.0), 1.6, INK);
            pen.line((4.0, 12.0), (15.0, 12.0), 1.6, INK);
            pen.line((1.0, 4.0), (12.0, 4.0), 1.6, BLUE);
            pen.line((12.0, 4.0), (12.0, 15.0), 1.6, BLUE);
        }
        Icon::Resize => {
            pen.rect(1.5, 1.5, 14.5, 14.5, PAPER, Color32::from_gray(140));
            pen.rect(1.5, 7.5, 8.5, 14.5, Color32::from_rgb(170, 205, 240), INK);
            pen.line((7.0, 9.0), (12.5, 3.5), 1.3, BLUE);
            pen.poly(&[(13.5, 2.5), (13.5, 6.5), (9.5, 2.5)], BLUE, BLUE);
        }
        Icon::Rotate => {
            pen.rect(3.0, 6.0, 11.0, 14.5, Color32::from_rgb(170, 205, 240), INK);
            pen.arc_arrow(9.0, 8.0, 5.0, 200.0, 330.0, BLUE);
        }
        Icon::Pencil => {
            pen.poly(&[(11.0, 2.0), (14.0, 5.0), (5.0, 14.0), (2.0, 11.0)], Color32::from_rgb(244, 196, 64), INK);
            pen.poly(&[(11.0, 2.0), (14.0, 5.0), (15.2, 3.8), (12.2, 0.8)], Color32::from_rgb(236, 140, 150), INK);
            pen.poly(&[(2.0, 11.0), (5.0, 14.0), (0.8, 15.2)], Color32::from_rgb(240, 215, 170), INK);
            pen.line((0.8, 15.2), (1.6, 14.4), 1.0, INK);
        }
        Icon::Fill => {
            pen.poly(&[(2.5, 7.5), (8.0, 2.0), (13.5, 7.5), (8.0, 13.0)], Color32::from_gray(225), INK);
            pen.line((5.0, 5.0), (3.0, 1.5), 1.0, INK);
            // Farbe läuft unten rechts aus dem Eimer
            pen.line((13.5, 7.5), (13.5, 10.5), 1.4, BLUE);
            pen.circle(13.5, 12.2, 1.9, BLUE, BLUE);
        }
        Icon::Text => {
            painter.text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                "A",
                FontId::proportional(rect.height() * 0.95),
                INK,
            );
        }
        Icon::Eraser => {
            pen.poly(&[(2.0, 9.5), (8.0, 3.5), (14.0, 9.5), (8.0, 15.5)], Color32::from_rgb(240, 150, 170), INK);
            pen.poly(&[(2.0, 9.5), (5.0, 6.5), (11.0, 12.5), (8.0, 15.5)], PAPER, INK);
        }
        Icon::Picker => {
            pen.line((2.5, 13.5), (9.5, 6.5), 2.0, Color32::from_gray(150));
            pen.line((2.5, 13.5), (4.0, 12.0), 2.0, BLUE);
            pen.line((8.0, 5.0), (11.0, 8.0), 1.6, INK);
            pen.circle(12.0, 4.0, 2.6, INK, INK);
        }
        Icon::Magnifier => magnifier(&pen, None),
        Icon::Brush => {
            pen.line((14.0, 2.0), (8.0, 8.0), 2.2, Color32::from_rgb(150, 100, 50));
            pen.poly(&[(7.0, 7.0), (9.0, 9.0), (8.0, 10.0), (6.0, 8.0)], Color32::from_gray(170), INK);
            pen.poly(&[(6.0, 8.0), (8.0, 10.0), (4.0, 14.5), (1.5, 15.0), (2.0, 12.0)], BLUE, INK);
        }
        Icon::Size => {
            for (i, w) in [0.8, 1.6, 2.6, 3.8].iter().enumerate() {
                let y = 2.5 + i as f32 * 3.6;
                pen.line((2.0, y), (14.0, y), *w, INK);
            }
        }
        Icon::EditColors => {
            let cols = [
                Color32::from_rgb(230, 40, 40),
                Color32::from_rgb(250, 200, 30),
                Color32::from_rgb(60, 180, 70),
                Color32::from_rgb(40, 170, 220),
                Color32::from_rgb(50, 70, 200),
                Color32::from_rgb(170, 60, 180),
            ];
            let c = pen.pt(8.0, 8.0);
            let r = pen.s(6.8);
            for (i, col) in cols.iter().enumerate() {
                let a0 = -PI / 2.0 + TAU * i as f32 / 6.0;
                let a1 = a0 + TAU / 6.0;
                let mut v = vec![c];
                for k in 0..=6 {
                    let a = a0 + (a1 - a0) * k as f32 / 6.0;
                    v.push(c + egui::vec2(a.cos(), a.sin()) * r);
                }
                painter.add(Shape::convex_polygon(v, *col, Stroke::NONE));
            }
            pen.circle(8.0, 8.0, 2.4, PAPER, INK);
            pen.ring(8.0, 8.0, 6.8, 0.8, INK);
        }
        Icon::Save => {
            pen.rect(1.5, 1.5, 14.5, 14.5, Color32::from_rgb(60, 110, 190), INK);
            pen.rect(4.0, 1.5, 12.0, 6.5, PAPER, INK);
            pen.rect(9.5, 2.5, 11.0, 5.5, INK, INK);
            pen.rect(3.5, 9.0, 12.5, 14.5, Color32::from_gray(225), INK);
        }
        Icon::Undo => pen.arc_arrow(8.5, 10.0, 5.5, 10.0, -170.0, BLUE),
        Icon::Redo => pen.arc_arrow(7.5, 10.0, 5.5, 170.0, 370.0, BLUE),
        Icon::ZoomIn => magnifier(&pen, Some('+')),
        Icon::ZoomOut => magnifier(&pen, Some('-')),
        Icon::Zoom100 => magnifier(&pen, Some('1')),
        Icon::FullScreen => {
            pen.rect(1.5, 2.5, 14.5, 13.5, Color32::from_rgb(200, 225, 250), INK);
            for (a, b, c) in [
                ((3.5, 4.5), (6.5, 4.5), (3.5, 7.5)),
                ((12.5, 4.5), (9.5, 4.5), (12.5, 7.5)),
                ((3.5, 11.5), (6.5, 11.5), (3.5, 8.5)),
                ((12.5, 11.5), (9.5, 11.5), (12.5, 8.5)),
            ] {
                pen.line(a, b, 1.2, BLUE);
                pen.line(a, c, 1.2, BLUE);
            }
        }
        Icon::Outline => {
            pen.rect(2.0, 4.0, 12.0, 14.0, Color32::TRANSPARENT, INK);
            pen.line((9.0, 9.0), (15.0, 1.5), 1.6, Color32::from_rgb(150, 100, 50));
        }
        Icon::ShapeFill => {
            pen.rect(2.0, 4.0, 12.0, 14.0, Color32::from_rgb(120, 170, 230), INK);
            pen.circle(13.5, 3.5, 1.8, BLUE, BLUE);
        }
    }
}

/// Programm-Icon (Fenster/Taskleiste): Farbpalette mit Pinsel, 64×64.
pub fn app_icon() -> egui::IconData {
    let n = 64;
    let mut c = Canvas::new(n, n, [0, 0, 0, 0]);
    let wood: Rgba = [222, 184, 135, 255];
    let dark: Rgba = [120, 80, 40, 255];
    ellipse::fill_spans(3, 10, 58, 56, |y, l, r| c.fill_rect(l, y, r - l + 1, 1, wood));
    ellipse::outline(3, 10, 58, 56, |x, y| stroke::stamp_disc(&mut c, x, y, 2, dark));
    // Daumenloch
    ellipse::fill_spans(13, 36, 23, 46, |y, l, r| c.fill_rect(l, y, r - l + 1, 1, [0, 0, 0, 0]));
    for (x, y, col) in [
        (18, 22, [230, 40, 40, 255]),
        (30, 17, [250, 200, 30, 255]),
        (43, 21, [60, 170, 70, 255]),
        (47, 34, [40, 110, 210, 255]),
        (38, 45, [170, 60, 180, 255]),
    ] {
        stroke::stamp_disc(&mut c, x, y, 9, col);
    }
    // Pinsel quer darüber
    stroke::thick_line(&mut c, 60, 4, 36, 30, 5, [150, 100, 50, 255]);
    stroke::thick_line(&mut c, 37, 29, 31, 35, 6, [190, 190, 190, 255]);
    stroke::thick_line(&mut c, 31, 35, 26, 41, 4, [40, 110, 210, 255]);
    egui::IconData { rgba: c.pixels().to_vec(), width: n, height: n }
}
