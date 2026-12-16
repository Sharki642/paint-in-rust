//! Pinsel: normaler Pinsel, zwei Kalligrafie-Pinsel, Airbrush, Öl, Wachsmalstift,
//! Marker, natürlicher Bleistift, Wasserfarbe.
//!
//! Halbtransparente Pinsel färben jeden Pixel pro Strich nur einmal (`visited`),
//! sonst würde das dichte Stempeln entlang der Linie sofort deckend werden.

use super::{Btn, Pos, Tool, ToolCtx};
use crate::canvas::{Canvas, Rgba};
use crate::raster::line::line;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BrushKind {
    Brush,
    Calligraphy1,
    Calligraphy2,
    Airbrush,
    Oil,
    Crayon,
    Marker,
    NaturalPencil,
    Watercolor,
}

impl BrushKind {
    pub const ALL: [BrushKind; 9] = [
        BrushKind::Brush,
        BrushKind::Calligraphy1,
        BrushKind::Calligraphy2,
        BrushKind::Airbrush,
        BrushKind::Oil,
        BrushKind::Crayon,
        BrushKind::Marker,
        BrushKind::NaturalPencil,
        BrushKind::Watercolor,
    ];

    pub fn label(self) -> &'static str {
        match self {
            BrushKind::Brush => "Brush",
            BrushKind::Calligraphy1 => "Calligraphy brush 1",
            BrushKind::Calligraphy2 => "Calligraphy brush 2",
            BrushKind::Airbrush => "Airbrush",
            BrushKind::Oil => "Oil brush",
            BrushKind::Crayon => "Crayon",
            BrushKind::Marker => "Marker",
            BrushKind::NaturalPencil => "Natural pencil",
            BrushKind::Watercolor => "Watercolor brush",
        }
    }

    pub fn sizes(self) -> &'static [u32] {
        match self {
            BrushKind::Brush => &[2, 4, 8, 12, 16],
            BrushKind::Calligraphy1 | BrushKind::Calligraphy2 => &[4, 8, 12, 16, 24],
            BrushKind::Airbrush => &[8, 16, 24, 32],
            BrushKind::Oil | BrushKind::Marker | BrushKind::Watercolor => &[8, 12, 16, 24],
            BrushKind::Crayon => &[6, 10, 14, 20],
            BrushKind::NaturalPencil => &[2, 3, 4, 6],
        }
    }

    pub fn index(self) -> usize {
        BrushKind::ALL.iter().position(|&k| k == self).unwrap_or(0)
    }
}

/// Kleiner deterministischer Zufallsgenerator (xorshift), damit wir kein extra Crate brauchen.
struct Rng(u32);

impl Rng {
    fn next(&mut self) -> u32 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.0 = x;
        x
    }

    /// Zahl in [0, 1)
    fn f(&mut self) -> f32 {
        (self.next() >> 8) as f32 / (1u32 << 24) as f32
    }
}

/// Ortsfestes Rauschen 0…1 – wirkt wie Papierstruktur (bleibt beim Übermalen gleich).
fn noise(x: i32, y: i32, seed: u32) -> f32 {
    let mut h = (x as u32).wrapping_mul(374_761_393) ^ (y as u32).wrapping_mul(668_265_263) ^ seed;
    h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    h ^= h >> 16;
    (h & 0xffff) as f32 / 65535.0
}

pub struct BrushTool {
    kind: BrushKind,
    btn: Option<Btn>,
    last: Pos,
    /// Pixel, die in diesem Strich schon gefärbt wurden (Breite × Höhe der Leinwand)
    visited: Vec<bool>,
    visited_w: u32,
    rng: Rng,
    /// Zurückgelegte Strecke (Öl-Pinsel verliert langsam Farbe)
    travelled: f32,
    /// Borsten des Öl-Pinsels: (dx, dy, Deckkraft)
    bristles: Vec<(i32, i32, f32)>,
    /// Airbrush: angesammelte Zeit für die nächsten Sprühpunkte
    spray_acc: f32,
}

impl BrushTool {
    pub fn new(kind: BrushKind) -> Self {
        Self {
            kind,
            btn: None,
            last: Pos { x: 0, y: 0 },
            visited: Vec::new(),
            visited_w: 0,
            rng: Rng(0x9E37_79B9),
            travelled: 0.0,
            bristles: Vec::new(),
            spray_acc: 0.0,
        }
    }

    fn begin_stroke(&mut self, canvas: &Canvas, size: u32) {
        self.visited = vec![false; (canvas.width() * canvas.height()) as usize];
        self.visited_w = canvas.width();
        self.travelled = 0.0;
        self.spray_acc = 0.0;
        // Borsten zufällig in der Kreisfläche verteilen
        let r = size as f32 / 2.0;
        self.bristles = (0..(size * size) as usize / 2 + 4)
            .filter_map(|_| {
                let (dx, dy) = ((self.rng.f() * 2.0 - 1.0) * r, (self.rng.f() * 2.0 - 1.0) * r);
                (dx * dx + dy * dy <= r * r).then(|| (dx.round() as i32, dy.round() as i32, 0.55 + 0.45 * self.rng.f()))
            })
            .collect();
    }

    /// Färbt einen Pixel einmal pro Strich mit Deckkraft `alpha`.
    fn paint_once(&mut self, canvas: &mut Canvas, x: i32, y: i32, c: Rgba, alpha: f32) {
        if !canvas.in_bounds(x, y) {
            return;
        }
        let i = (y as u32 * self.visited_w + x as u32) as usize;
        if self.visited.get(i).copied().unwrap_or(true) {
            return;
        }
        self.visited[i] = true;
        let a = (alpha.clamp(0.0, 1.0) * c[3] as f32).round() as u8;
        canvas.blend_pixel(x, y, [c[0], c[1], c[2], a]);
    }

    /// Ein Abdruck des Pinsels bei (x, y).
    fn stamp(&mut self, canvas: &mut Canvas, x: i32, y: i32, size: u32, c: Rgba) {
        let s = size as i32;
        let r = size as f32 / 2.0;
        match self.kind {
            BrushKind::Brush => crate::raster::stroke::stamp_disc(canvas, x, y, size, c),
            BrushKind::Calligraphy1 | BrushKind::Calligraphy2 => {
                // schräge Feder, 2 px dick
                let dir = if self.kind == BrushKind::Calligraphy1 { -1 } else { 1 };
                for i in -(s / 2)..=(s / 2) {
                    canvas.set_pixel(x + i, y + dir * i, c);
                    canvas.set_pixel(x + i + 1, y + dir * i, c);
                }
            }
            BrushKind::Airbrush => {} // sprüht in `spray`
            BrushKind::Oil => {
                // Farbe lässt über ~300 px Strichlänge etwas nach
                let load = (1.0 - self.travelled / 300.0).clamp(0.45, 1.0);
                let bristles = std::mem::take(&mut self.bristles);
                for &(dx, dy, a) in &bristles {
                    self.paint_once(canvas, x + dx, y + dy, c, a * load);
                }
                self.bristles = bristles;
            }
            BrushKind::Crayon | BrushKind::NaturalPencil => {
                let (cover, alpha, seed) =
                    if self.kind == BrushKind::Crayon { (0.62, 0.9, 7) } else { (0.55, 0.75, 21) };
                for dy in -s / 2..=s / 2 {
                    for dx in -s / 2..=s / 2 {
                        let (fx, fy) = (dx as f32, dy as f32);
                        if fx * fx + fy * fy > r * r {
                            continue;
                        }
                        let n = noise(x + dx, y + dy, seed);
                        if n < cover {
                            self.paint_once(canvas, x + dx, y + dy, c, alpha * (0.6 + 0.4 * n / cover));
                        }
                    }
                }
            }
            BrushKind::Marker => {
                // eckige, halbtransparente Spitze
                for dy in -s / 2..s - s / 2 {
                    for dx in -s / 2..s - s / 2 {
                        self.paint_once(canvas, x + dx, y + dy, c, 0.45);
                    }
                }
            }
            BrushKind::Watercolor => {
                // weich, Ränder etwas dunkler – wie getrocknete Wasserfarbe
                for dy in -s / 2..=s / 2 {
                    for dx in -s / 2..=s / 2 {
                        let d = ((dx * dx + dy * dy) as f32).sqrt() / r.max(0.5);
                        if d > 1.0 {
                            continue;
                        }
                        let n = noise(x + dx, y + dy, 33);
                        self.paint_once(canvas, x + dx, y + dy, c, 0.18 + 0.22 * d * d + 0.08 * n);
                    }
                }
            }
        }
    }

    /// Airbrush: `n` zufällige Punkte im Kreis um `p`.
    fn spray(&mut self, canvas: &mut Canvas, p: Pos, size: u32, c: Rgba, n: usize) {
        let r = size as f32 / 2.0;
        for _ in 0..n {
            let a = self.rng.f() * std::f32::consts::TAU;
            let d = self.rng.f().sqrt() * r;
            canvas.set_pixel(p.x + (a.cos() * d).round() as i32, p.y + (a.sin() * d).round() as i32, c);
        }
    }

    fn spray_rate(size: u32) -> f32 {
        // Punkte pro Sekunde, proportional zur Fläche
        40.0 * size as f32 * size as f32 / 4.0 + 200.0
    }

    fn stroke_to(&mut self, ctx: &mut ToolCtx, pos: Pos) {
        let Some(btn) = self.btn else { return };
        let c = ctx.colors.for_btn(btn);
        let size = ctx.settings.brush_size(self.kind);
        let last = self.last;
        let dist = (((pos.x - last.x).pow(2) + (pos.y - last.y).pow(2)) as f32).sqrt();
        if self.kind == BrushKind::Airbrush {
            let n = (dist * size as f32 * 0.4) as usize;
            self.spray(ctx.canvas, pos, size, c, n);
        } else {
            let mut pts = Vec::new();
            line(last.x, last.y, pos.x, pos.y, |x, y| pts.push((x, y)));
            for (x, y) in pts {
                self.stamp(ctx.canvas, x, y, size, c);
            }
        }
        self.travelled += dist;
        self.last = pos;
    }
}

impl Tool for BrushTool {
    fn on_press(&mut self, ctx: &mut ToolCtx, pos: Pos, btn: Btn) {
        let size = ctx.settings.brush_size(self.kind);
        self.begin_stroke(ctx.canvas, size);
        self.btn = Some(btn);
        self.last = pos;
        if self.kind == BrushKind::Airbrush {
            let c = ctx.colors.for_btn(btn);
            self.spray(ctx.canvas, pos, size, c, 8);
        } else {
            self.stroke_to(ctx, pos);
        }
    }

    fn on_drag(&mut self, ctx: &mut ToolCtx, pos: Pos) {
        self.stroke_to(ctx, pos);
    }

    fn on_release(&mut self, ctx: &mut ToolCtx, pos: Pos) {
        self.stroke_to(ctx, pos);
        self.btn = None;
        self.visited = Vec::new();
    }

    /// Airbrush sprüht weiter, solange die Taste gedrückt bleibt – auch ohne Bewegung.
    fn refresh(&mut self, ctx: &mut ToolCtx) {
        if self.kind != BrushKind::Airbrush {
            return;
        }
        let Some(btn) = self.btn else { return };
        let size = ctx.settings.brush_size(self.kind);
        self.spray_acc += ctx.dt.min(0.1) * Self::spray_rate(size);
        let n = self.spray_acc as usize;
        self.spray_acc -= n as f32;
        let c = ctx.colors.for_btn(btn);
        let p = self.last;
        self.spray(ctx.canvas, p, size, c, n);
    }

    fn animating(&self) -> bool {
        self.kind == BrushKind::Airbrush && self.btn.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::canvas::WHITE;

    #[test]
    fn noise_is_deterministic_and_in_range() {
        for i in 0..100 {
            let n = noise(i, i * 3, 5);
            assert!((0.0..=1.0).contains(&n));
            assert_eq!(n, noise(i, i * 3, 5));
        }
    }

    #[test]
    fn marker_does_not_build_up_within_stroke() {
        let mut c = Canvas::new(40, 40, WHITE);
        let mut b = BrushTool::new(BrushKind::Marker);
        b.begin_stroke(&c, 8);
        let red = [255, 0, 0, 255];
        for x in 10..20 {
            b.stamp(&mut c, x, 20, 8, red);
        }
        // überall im Strich derselbe Farbton
        assert_eq!(c.get_pixel(12, 20), c.get_pixel(17, 20));
        assert_ne!(c.get_pixel(12, 20), Some(red));
    }
}
