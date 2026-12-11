//! Dicke Linien: runder Stempel entlang einer Bresenham-Linie.

use super::line::line;
use crate::canvas::{Canvas, Rgba};

/// Kreisförmiger Stempel mit Durchmesser `size`, zentriert auf (x, y).
pub fn stamp_disc(canvas: &mut Canvas, x: i32, y: i32, size: u32, color: Rgba) {
    if size <= 1 {
        canvas.set_pixel(x, y, color);
        return;
    }
    if size == 2 {
        canvas.fill_rect(x, y, 2, 2, color);
        return;
    }
    let s = size as i32;
    let c = (s - 1) as f32 / 2.0;
    let r2 = (s as f32 / 2.0).powi(2);
    let off = (s - 1) / 2;
    for dy in 0..s {
        let fy = dy as f32 - c;
        // Breite der Zeile im Kreis
        let half = (r2 - fy * fy).max(0.0).sqrt();
        let x0 = (c - half + 0.5).ceil() as i32;
        let x1 = (c + half - 0.5).floor() as i32;
        if x1 >= x0 {
            canvas.fill_rect(x - off + x0, y - off + dy, x1 - x0 + 1, 1, color);
        }
    }
}

pub fn thick_line(canvas: &mut Canvas, x0: i32, y0: i32, x1: i32, y1: i32, size: u32, color: Rgba) {
    line(x0, y0, x1, y1, |x, y| stamp_disc(canvas, x, y, size, color));
}

/// Linienzug durch gerundete Punkte; `closed` verbindet den letzten mit dem ersten Punkt.
pub fn thick_polyline(canvas: &mut Canvas, pts: &[(f32, f32)], closed: bool, size: u32, color: Rgba) {
    if pts.is_empty() {
        return;
    }
    let r: Vec<(i32, i32)> = pts.iter().map(|&(x, y)| (x.round() as i32, y.round() as i32)).collect();
    if r.len() == 1 {
        stamp_disc(canvas, r[0].0, r[0].1, size, color);
        return;
    }
    for w in r.windows(2) {
        thick_line(canvas, w[0].0, w[0].1, w[1].0, w[1].1, size, color);
    }
    if closed {
        let (a, b) = (r[r.len() - 1], r[0]);
        thick_line(canvas, a.0, a.1, b.0, b.1, size, color);
    }
}
