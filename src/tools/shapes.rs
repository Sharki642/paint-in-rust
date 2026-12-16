//! Formen: Geometrie, Rasterung und das „schwebende“ Form-Werkzeug mit Anfassern.

use std::f32::consts::{PI, TAU};

use eframe::egui::{Color32, CursorIcon, Painter, Pos2, Shape, Stroke};

use super::{draw_handle, Btn, OverlayCtx, Pos, Tool, ToolCtx};
use crate::canvas::{Canvas, Rgba};
use crate::raster::{ellipse, polygon, stroke};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShapeKind {
    Line,
    Curve,
    Oval,
    Rect,
    RoundRect,
    Polygon,
    Triangle,
    RightTriangle,
    Diamond,
    Pentagon,
    Hexagon,
    ArrowRight,
    ArrowLeft,
    ArrowUp,
    ArrowDown,
    Star4,
    Star5,
    Star6,
    CalloutRect,
    CalloutOval,
    CalloutCloud,
    Heart,
    Lightning,
}

impl ShapeKind {
    pub const ALL: [ShapeKind; 23] = [
        ShapeKind::Line,
        ShapeKind::Curve,
        ShapeKind::Oval,
        ShapeKind::Rect,
        ShapeKind::RoundRect,
        ShapeKind::Polygon,
        ShapeKind::Triangle,
        ShapeKind::RightTriangle,
        ShapeKind::Diamond,
        ShapeKind::Pentagon,
        ShapeKind::Hexagon,
        ShapeKind::ArrowRight,
        ShapeKind::ArrowLeft,
        ShapeKind::ArrowUp,
        ShapeKind::ArrowDown,
        ShapeKind::Star4,
        ShapeKind::Star5,
        ShapeKind::Star6,
        ShapeKind::CalloutRect,
        ShapeKind::CalloutOval,
        ShapeKind::CalloutCloud,
        ShapeKind::Heart,
        ShapeKind::Lightning,
    ];

    pub fn label(self) -> &'static str {
        match self {
            ShapeKind::Line => "Line",
            ShapeKind::Curve => "Curve",
            ShapeKind::Oval => "Oval",
            ShapeKind::Rect => "Rectangle",
            ShapeKind::RoundRect => "Rounded rectangle",
            ShapeKind::Polygon => "Polygon",
            ShapeKind::Triangle => "Triangle",
            ShapeKind::RightTriangle => "Right triangle",
            ShapeKind::Diamond => "Diamond",
            ShapeKind::Pentagon => "Pentagon",
            ShapeKind::Hexagon => "Hexagon",
            ShapeKind::ArrowRight => "Right arrow",
            ShapeKind::ArrowLeft => "Left arrow",
            ShapeKind::ArrowUp => "Up arrow",
            ShapeKind::ArrowDown => "Down arrow",
            ShapeKind::Star4 => "Four-point star",
            ShapeKind::Star5 => "Five-point star",
            ShapeKind::Star6 => "Six-point star",
            ShapeKind::CalloutRect => "Rounded rectangular callout",
            ShapeKind::CalloutOval => "Oval callout",
            ShapeKind::CalloutCloud => "Cloud callout",
            ShapeKind::Heart => "Heart",
            ShapeKind::Lightning => "Lightning",
        }
    }

    /// Linie und Kurve haben keine Füllung.
    pub fn fillable(self) -> bool {
        !matches!(self, ShapeKind::Line | ShapeKind::Curve)
    }
}

// ---------------------------------------------------------------------------
// Geometrie: alle Formen als geschlossene Pfade in einer Box (x0,y0)-(x1,y1)
// ---------------------------------------------------------------------------

type P = (f32, f32);

/// Skaliert Punkte so, dass ihre Bounding-Box genau [0,1]² ist.
fn normalize(pts: Vec<P>) -> Vec<P> {
    let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    for &(x, y) in &pts {
        x0 = x0.min(x);
        y0 = y0.min(y);
        x1 = x1.max(x);
        y1 = y1.max(y);
    }
    let (w, h) = ((x1 - x0).max(1e-6), (y1 - y0).max(1e-6));
    pts.into_iter().map(|(x, y)| ((x - x0) / w, (y - y0) / h)).collect()
}

fn regular(n: usize, start_deg: f32) -> Vec<P> {
    let s = start_deg.to_radians();
    normalize((0..n).map(|i| {
        let a = s + TAU * i as f32 / n as f32;
        (a.cos(), a.sin())
    }).collect())
}

fn star(n: usize, inner: f32) -> Vec<P> {
    normalize((0..2 * n).map(|i| {
        let a = -PI / 2.0 + PI * i as f32 / n as f32;
        let r = if i % 2 == 0 { 1.0 } else { inner };
        (r * a.cos(), r * a.sin())
    }).collect())
}

/// Bogen um (cx,cy) von a0 bis a1 (Grad, im Uhrzeigersinn auf dem Bildschirm).
fn arc(cx: f32, cy: f32, rx: f32, ry: f32, a0: f32, a1: f32, n: usize) -> Vec<P> {
    (0..=n)
        .map(|i| {
            let a = (a0 + (a1 - a0) * i as f32 / n as f32).to_radians();
            (cx + rx * a.cos(), cy + ry * a.sin())
        })
        .collect()
}

fn segs(r: f32) -> usize {
    ((r * 0.8) as usize).clamp(4, 64)
}

fn rounded_rect(x0: f32, y0: f32, x1: f32, y1: f32, r: f32, tail: Option<[P; 3]>) -> Vec<P> {
    let r = r.min((x1 - x0) / 2.0).min((y1 - y0) / 2.0).max(0.0);
    let n = segs(r);
    let mut v = arc(x0 + r, y0 + r, r, r, 180.0, 270.0, n);
    v.extend(arc(x1 - r, y0 + r, r, r, 270.0, 360.0, n));
    v.extend(arc(x1 - r, y1 - r, r, r, 0.0, 90.0, n));
    if let Some(t) = tail {
        v.extend(t);
    }
    v.extend(arc(x0 + r, y1 - r, r, r, 90.0, 180.0, n));
    v
}

fn map(unit: &[P], x0: f32, y0: f32, x1: f32, y1: f32) -> Vec<P> {
    unit.iter().map(|&(u, v)| (x0 + u * (x1 - x0), y0 + v * (y1 - y0))).collect()
}

const ARROW_RIGHT: [P; 7] = [(0.0, 0.3), (0.55, 0.3), (0.55, 0.0), (1.0, 0.5), (0.55, 1.0), (0.55, 0.7), (0.0, 0.7)];
const LIGHTNING: [P; 11] = [
    (0.38, 0.0),
    (0.62, 0.0),
    (0.52, 0.30),
    (0.74, 0.30),
    (0.58, 0.55),
    (0.80, 0.55),
    (0.22, 1.0),
    (0.40, 0.64),
    (0.20, 0.64),
    (0.34, 0.38),
    (0.14, 0.38),
];

/// Pfade der Form in der Box. Bei Linie: 2 Punkte, offen.
pub fn shape_paths(kind: ShapeKind, x0: f32, y0: f32, x1: f32, y1: f32) -> Vec<Vec<P>> {
    let (w, h) = (x1 - x0, y1 - y0);
    let (cx, cy) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
    let m = |unit: &[P]| vec![map(unit, x0, y0, x1, y1)];
    let ell_n = |rx: f32, ry: f32| ((rx + ry) as usize).clamp(16, 400);
    match kind {
        ShapeKind::Line => vec![vec![(x0, y0), (x1, y1)]],
        ShapeKind::Rect => m(&[(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)]),
        ShapeKind::Oval | ShapeKind::Curve => {
            let (rx, ry) = (w / 2.0, h / 2.0);
            let mut v = arc(cx, cy, rx, ry, 0.0, 360.0, ell_n(rx, ry));
            v.pop();
            vec![v]
        }
        ShapeKind::RoundRect => vec![rounded_rect(x0, y0, x1, y1, w.min(h) * 0.15, None)],
        ShapeKind::Polygon => m(&[(0.1, 0.2), (0.6, 0.0), (1.0, 0.45), (0.7, 1.0), (0.0, 0.8)]),
        ShapeKind::Triangle => m(&[(0.5, 0.0), (1.0, 1.0), (0.0, 1.0)]),
        ShapeKind::RightTriangle => m(&[(0.0, 0.0), (1.0, 1.0), (0.0, 1.0)]),
        ShapeKind::Diamond => m(&[(0.5, 0.0), (1.0, 0.5), (0.5, 1.0), (0.0, 0.5)]),
        ShapeKind::Pentagon => m(&regular(5, -90.0)),
        ShapeKind::Hexagon => m(&regular(6, 0.0)),
        ShapeKind::ArrowRight => m(&ARROW_RIGHT),
        ShapeKind::ArrowLeft => m(&ARROW_RIGHT.map(|(u, v)| (1.0 - u, v))),
        ShapeKind::ArrowDown => m(&ARROW_RIGHT.map(|(u, v)| (v, u))),
        ShapeKind::ArrowUp => m(&ARROW_RIGHT.map(|(u, v)| (v, 1.0 - u))),
        ShapeKind::Star4 => m(&star(4, 0.38)),
        ShapeKind::Star5 => m(&star(5, 0.40)),
        ShapeKind::Star6 => m(&star(6, 0.55)),
        ShapeKind::CalloutRect => {
            let by = y0 + 0.72 * h;
            let tail = [(x0 + 0.42 * w, by), (x0 + 0.18 * w, y1), (x0 + 0.26 * w, by)];
            vec![rounded_rect(x0, y0, x1, by, w.min(by - y0) * 0.15, Some(tail))]
        }
        ShapeKind::CalloutOval => {
            let (rx, ry) = (w / 2.0, 0.4 * h);
            let ecy = y0 + ry;
            let mut v = arc(cx, ecy, rx, ry, 130.0, 470.0, ell_n(rx, ry));
            v.push((x0 + 0.12 * w, y1));
            vec![v]
        }
        ShapeKind::CalloutCloud => {
            let (rx, ry) = (w / 2.0, 0.38 * h);
            let ecy = y0 + ry;
            let n = ell_n(rx, ry) * 2;
            let body: Vec<P> = (0..n)
                .map(|i| {
                    let a = TAU * i as f32 / n as f32;
                    let f = 0.86 + 0.14 * (5.0 * a).sin().abs();
                    (cx + rx * f * a.cos(), ecy + ry * f * a.sin())
                })
                .collect();
            let puff = |px: f32, py: f32, sx: f32, sy: f32| {
                let (rx, ry) = (sx * w, sy * h);
                let mut v = arc(x0 + px * w, y0 + py * h, rx, ry, 0.0, 360.0, ell_n(rx, ry));
                v.pop();
                v
            };
            vec![body, puff(0.22, 0.83, 0.07, 0.06), puff(0.10, 0.95, 0.04, 0.04)]
        }
        ShapeKind::Heart => {
            let pts = (0..200)
                .map(|i| {
                    let t = TAU * i as f32 / 200.0;
                    let x = 16.0 * t.sin().powi(3);
                    let y = 13.0 * t.cos() - 5.0 * (2.0 * t).cos() - 2.0 * (3.0 * t).cos() - (4.0 * t).cos();
                    (x, -y)
                })
                .collect();
            m(&normalize(pts))
        }
        ShapeKind::Lightning => m(&LIGHTNING),
    }
}

// ---------------------------------------------------------------------------
// Rasterung
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Style {
    pub outline: Option<Rgba>,
    pub fill: Option<Rgba>,
    pub size: u32,
}

impl Style {
    /// Linke Taste: Umriss = Color 1, Füllung = Color 2; rechte Taste umgekehrt.
    pub fn from_ctx(ctx: &ToolCtx, kind: ShapeKind, btn: Btn) -> Self {
        let s = ctx.settings;
        Style {
            outline: (s.outline || !kind.fillable()).then(|| ctx.colors.for_btn(btn)),
            fill: (s.fill && kind.fillable()).then(|| ctx.colors.other(btn)),
            size: s.shape_size,
        }
    }
}

fn norm(a: Pos, b: Pos) -> (i32, i32, i32, i32) {
    (a.x.min(b.x), a.y.min(b.y), a.x.max(b.x), a.y.max(b.y))
}

pub fn render(canvas: &mut Canvas, kind: ShapeKind, style: &Style, a: Pos, b: Pos) {
    if kind == ShapeKind::Line {
        if let Some(c) = style.outline {
            stroke::thick_line(canvas, a.x, a.y, b.x, b.y, style.size, c);
        }
        return;
    }
    let (x0, y0, x1, y1) = norm(a, b);
    if kind == ShapeKind::Oval {
        if let Some(c) = style.fill {
            ellipse::fill_spans(x0, y0, x1, y1, |y, l, r| canvas.fill_rect(l, y, r - l + 1, 1, c));
        }
        if let Some(c) = style.outline {
            ellipse::outline(x0, y0, x1, y1, |x, y| stroke::stamp_disc(canvas, x, y, style.size, c));
        }
        return;
    }
    let paths = shape_paths(kind, x0 as f32, y0 as f32, x1 as f32, y1 as f32);
    if let Some(c) = style.fill {
        polygon::fill_polygons(canvas, &paths, c);
    }
    if let Some(c) = style.outline {
        for p in &paths {
            stroke::thick_polyline(canvas, p, true, style.size, c);
        }
    }
}

/// Symbol für die Formen-Galerie, mit egui gezeichnet.
pub fn paint_icon(painter: &Painter, kind: ShapeKind, rect: eframe::egui::Rect, color: Color32) {
    let r = rect.shrink(3.0);
    let s = Stroke::new(1.2_f32, color);
    let to = |v: &Vec<P>| v.iter().map(|&(x, y)| Pos2::new(x, y)).collect::<Vec<_>>();
    match kind {
        ShapeKind::Line => {
            painter.line_segment([r.left_bottom(), r.right_top()], s);
        }
        ShapeKind::Curve => {
            let pts = crate::raster::bezier::flatten(
                (r.left(), r.bottom()),
                (r.left() + r.width() * 0.2, r.top() - r.height() * 0.3),
                (r.right() - r.width() * 0.2, r.bottom() + r.height() * 0.3),
                (r.right(), r.top()),
            );
            painter.add(Shape::line(to(&pts), s));
        }
        _ => {
            // Einzelne Segmente statt closed_line: egui setzt sonst an sehr spitzen Ecken
            // (z. B. Herz) Gehrungs-Spitzen, die weit aus dem Symbol herausragen.
            for p in shape_paths(kind, r.left(), r.top(), r.right(), r.bottom()) {
                let pts = to(&p);
                for i in 0..pts.len() {
                    painter.line_segment([pts[i], pts[(i + 1) % pts.len()]], s);
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Werkzeug für alle Formen, die durch eine Box (bzw. 2 Endpunkte) definiert sind
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Debug)]
enum State {
    Idle,
    Drawing,
    Floating,
    Moving { grab: Pos },
    Resizing { handle: usize },
}

pub struct BoxShape {
    kind: ShapeKind,
    state: State,
    a: Pos,
    b: Pos,
    btn: Btn,
    style: Option<Style>,
}

impl BoxShape {
    pub fn new(kind: ShapeKind) -> Self {
        Self { kind, state: State::Idle, a: Pos { x: 0, y: 0 }, b: Pos { x: 0, y: 0 }, btn: Btn::Primary, style: None }
    }

    fn render(&mut self, ctx: &mut ToolCtx) {
        ctx.revert();
        let style = Style::from_ctx(ctx, self.kind, self.btn);
        self.style = Some(style);
        render(ctx.canvas, self.kind, &style, self.a, self.b);
    }

    /// Anfasser-Positionen in Bildkoordinaten (Pixelkanten).
    fn handles(&self) -> Vec<(f32, f32)> {
        if self.kind == ShapeKind::Line {
            return vec![
                (self.a.x as f32 + 0.5, self.a.y as f32 + 0.5),
                (self.b.x as f32 + 0.5, self.b.y as f32 + 0.5),
            ];
        }
        let (x0, y0, x1, y1) = norm(self.a, self.b);
        let (l, t, r, b) = (x0 as f32, y0 as f32, x1 as f32 + 1.0, y1 as f32 + 1.0);
        let (mx, my) = ((l + r) / 2.0, (t + b) / 2.0);
        vec![(l, t), (mx, t), (r, t), (r, my), (r, b), (mx, b), (l, b), (l, my)]
    }

    /// Kleine Formen/Auswahlen: Radius begrenzen, damit man sie noch verschieben kann.
    fn hit_handle(&self, p: Pos, radius: f32) -> Option<usize> {
        let (x0, y0, x1, y1) = norm(self.a, self.b);
        let radius = if self.kind == ShapeKind::Line { radius } else { radius.min(((x1 - x0 + 1).min(y1 - y0 + 1) as f32 / 4.0).max(1.0)) };
        let (px, py) = (p.x as f32 + 0.5, p.y as f32 + 0.5);
        self.handles()
            .iter()
            .position(|&(hx, hy)| (hx - px).abs() <= radius && (hy - py).abs() <= radius)
    }

    fn inside(&self, p: Pos) -> bool {
        let (x0, y0, x1, y1) = norm(self.a, self.b);
        p.x >= x0 && p.x <= x1 && p.y >= y0 && p.y <= y1
    }

    fn floating(&self) -> bool {
        !matches!(self.state, State::Idle | State::Drawing)
    }

    /// Mit Shift: Quadrat/Kreis bzw. Linie in 45°-Schritten.
    fn constrain(&self, a: Pos, mut b: Pos, shift: bool) -> Pos {
        if !shift {
            return b;
        }
        let (dx, dy) = (b.x - a.x, b.y - a.y);
        if self.kind == ShapeKind::Line {
            let (adx, ady) = (dx.abs(), dy.abs());
            if adx > 2 * ady {
                b.y = a.y;
            } else if ady > 2 * adx {
                b.x = a.x;
            } else {
                let d = adx.max(ady);
                b = Pos { x: a.x + d * dx.signum(), y: a.y + d * dy.signum() };
            }
        } else {
            let d = dx.abs().max(dy.abs());
            b = Pos { x: a.x + d * if dx < 0 { -1 } else { 1 }, y: a.y + d * if dy < 0 { -1 } else { 1 } };
        }
        b
    }
}

impl Tool for BoxShape {
    fn on_press(&mut self, ctx: &mut ToolCtx, pos: Pos, btn: Btn) {
        if self.floating() {
            if let Some(h) = self.hit_handle(pos, ctx.grab_radius()) {
                self.state = State::Resizing { handle: h };
                return;
            }
            if self.kind != ShapeKind::Line && self.inside(pos) {
                self.state = State::Moving { grab: pos };
                return;
            }
            // Klick daneben: alte Form fixieren, neue beginnen
            ctx.commit();
        }
        self.state = State::Drawing;
        self.btn = btn;
        self.a = pos;
        self.b = pos;
    }

    fn on_drag(&mut self, ctx: &mut ToolCtx, pos: Pos) {
        match self.state {
            State::Drawing => self.b = self.constrain(self.a, pos, ctx.shift),
            State::Moving { grab } => {
                let (dx, dy) = (pos.x - grab.x, pos.y - grab.y);
                self.a = Pos { x: self.a.x + dx, y: self.a.y + dy };
                self.b = Pos { x: self.b.x + dx, y: self.b.y + dy };
                self.state = State::Moving { grab: pos };
            }
            State::Resizing { handle } => {
                if self.kind == ShapeKind::Line {
                    if handle == 0 {
                        self.a = self.constrain(self.b, pos, ctx.shift);
                    } else {
                        self.b = self.constrain(self.a, pos, ctx.shift);
                    }
                } else {
                    let (mut l, mut t, mut r, mut b) = norm(self.a, self.b);
                    // 0 TL, 1 T, 2 TR, 3 R, 4 BR, 5 B, 6 BL, 7 L
                    if matches!(handle, 0 | 6 | 7) {
                        l = pos.x;
                    }
                    if matches!(handle, 2..=4) {
                        r = pos.x;
                    }
                    if matches!(handle, 0..=2) {
                        t = pos.y;
                    }
                    if matches!(handle, 4..=6) {
                        b = pos.y;
                    }
                    self.a = Pos { x: l, y: t };
                    self.b = Pos { x: r, y: b };
                }
            }
            State::Idle | State::Floating => return,
        }
        self.render(ctx);
    }

    fn on_release(&mut self, ctx: &mut ToolCtx, pos: Pos) {
        if self.state == State::Drawing {
            self.b = self.constrain(self.a, pos, ctx.shift);
            if self.a == self.b {
                // nur geklickt: nichts zeichnen
                ctx.revert();
                self.state = State::Idle;
                return;
            }
        } else {
            self.on_drag(ctx, pos);
        }
        self.render(ctx);
        // Ecken normalisieren, damit die Anfasser stimmen
        if self.kind != ShapeKind::Line {
            let (l, t, r, b) = norm(self.a, self.b);
            self.a = Pos { x: l, y: t };
            self.b = Pos { x: r, y: b };
        }
        self.state = State::Floating;
    }

    fn refresh(&mut self, ctx: &mut ToolCtx) {
        if self.floating() && self.style != Some(Style::from_ctx(ctx, self.kind, self.btn)) {
            self.render(ctx);
        }
    }

    fn finish(&mut self, _ctx: &mut ToolCtx) {
        self.state = State::Idle;
    }

    fn is_busy(&self) -> bool {
        self.state != State::Idle
    }

    fn status_size(&self) -> Option<(u32, u32)> {
        (self.state != State::Idle).then(|| {
            let (l, t, r, b) = norm(self.a, self.b);
            ((r - l + 1) as u32, (b - t + 1) as u32)
        })
    }

    fn draw_overlay(&self, painter: &Painter, ov: &OverlayCtx) {
        if !self.floating() {
            return;
        }
        let v = ov.view;
        if self.kind != ShapeKind::Line {
            let (x0, y0, x1, y1) = norm(self.a, self.b);
            let r = v.pixel_rect(x0, y0, x1 - x0 + 1, y1 - y0 + 1);
            let pts = [r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom(), r.left_top()];
            painter.extend(Shape::dashed_line(&pts, Stroke::new(1.0_f32, Color32::from_rgb(0, 120, 215)), 4.0, 3.0));
        }
        for (x, y) in self.handles() {
            draw_handle(painter, v.to_screen(x, y));
        }
    }

    fn cursor(&self, hover: Option<Pos>, zoom: f32) -> CursorIcon {
        let Some(p) = hover.filter(|_| self.floating()) else { return CursorIcon::Crosshair };
        if let Some(h) = self.hit_handle(p, (5.0 / zoom).max(1.0)) {
            if self.kind == ShapeKind::Line {
                return CursorIcon::Grab;
            }
            return match h {
                0 | 4 => CursorIcon::ResizeNwSe,
                2 | 6 => CursorIcon::ResizeNeSw,
                1 | 5 => CursorIcon::ResizeVertical,
                _ => CursorIcon::ResizeHorizontal,
            };
        }
        if self.kind != ShapeKind::Line && self.inside(p) {
            return CursorIcon::Move;
        }
        CursorIcon::Crosshair
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_paths_stay_in_box() {
        for k in ShapeKind::ALL {
            for path in shape_paths(k, 10.0, 20.0, 110.0, 80.0) {
                for (x, y) in path {
                    assert!((9.99..=110.01).contains(&x) && (19.99..=80.01).contains(&y), "{k:?}: {x},{y}");
                }
            }
        }
    }

    #[test]
    fn render_rect_outline_and_fill() {
        let mut c = Canvas::new(20, 20, crate::canvas::WHITE);
        let st = Style { outline: Some([0, 0, 0, 255]), fill: Some([255, 0, 0, 255]), size: 1 };
        render(&mut c, ShapeKind::Rect, &st, Pos { x: 2, y: 2 }, Pos { x: 10, y: 8 });
        assert_eq!(c.get_pixel(2, 2), Some([0, 0, 0, 255]));
        assert_eq!(c.get_pixel(10, 8), Some([0, 0, 0, 255]));
        assert_eq!(c.get_pixel(5, 5), Some([255, 0, 0, 255]));
        assert_eq!(c.get_pixel(11, 5), Some(crate::canvas::WHITE));
    }
}
