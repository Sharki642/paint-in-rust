//! Scanline-Polygonfüllung (Even-Odd-Regel) für einen oder mehrere geschlossene Pfade.
//! Koordinaten sind Pixelindizes (Punkt (3,4) = Mitte von Pixel 3,4).

use crate::canvas::{Canvas, Rgba};

/// Ruft `span(y, xl, xr)` für jede gefüllte Zeilenstrecke zwischen `ylo` und `yhi` auf.
pub fn polygon_spans(paths: &[Vec<(f32, f32)>], ylo: i32, yhi: i32, mut span: impl FnMut(i32, i32, i32)) {
    let (mut ymin, mut ymax) = (f32::MAX, f32::MIN);
    for &(_, y) in paths.iter().flatten() {
        ymin = ymin.min(y);
        ymax = ymax.max(y);
    }
    if ymin > ymax {
        return;
    }
    let y0 = (ymin.ceil() as i32).max(ylo);
    let y1 = (ymax.floor() as i32).min(yhi);

    let mut xs: Vec<f32> = Vec::new();
    for y in y0..=y1 {
        let yc = y as f32;
        xs.clear();
        for path in paths {
            let n = path.len();
            if n < 3 {
                continue;
            }
            for i in 0..n {
                let a = path[i];
                let b = path[(i + 1) % n];
                // halboffen, damit Eckpunkte nicht doppelt zählen
                if (a.1 <= yc && b.1 > yc) || (b.1 <= yc && a.1 > yc) {
                    xs.push(a.0 + (yc - a.1) / (b.1 - a.1) * (b.0 - a.0));
                }
            }
        }
        xs.sort_by(|a, b| a.total_cmp(b));
        for pair in xs.chunks_exact(2) {
            let xl = pair[0].round() as i32;
            let xr = pair[1].round() as i32;
            if xr >= xl {
                span(y, xl, xr);
            }
        }
    }
}

pub fn fill_polygons(canvas: &mut Canvas, paths: &[Vec<(f32, f32)>], color: Rgba) {
    let yhi = canvas.height() as i32 - 1;
    polygon_spans(paths, 0, yhi, |y, l, r| canvas.fill_rect(l, y, r - l + 1, 1, color));
}

/// Maske (w×h, Ursprung x0/y0) der Polygonfläche – für Freiform-Auswahlen.
pub fn polygon_mask(path: &[(f32, f32)], x0: i32, y0: i32, w: u32, h: u32) -> Vec<bool> {
    let mut m = vec![false; (w * h) as usize];
    polygon_spans(&[path.to_vec()], y0, y0 + h as i32 - 1, |y, l, r| {
        let row = ((y - y0) as u32 * w) as usize;
        for x in l.max(x0)..=r.min(x0 + w as i32 - 1) {
            m[row + (x - x0) as usize] = true;
        }
    });
    // Umriss selbst gehört auch dazu
    for &(x, y) in path {
        let (px, py) = (x.round() as i32 - x0, y.round() as i32 - y0);
        if px >= 0 && py >= 0 && (px as u32) < w && (py as u32) < h {
            m[(py as u32 * w + px as u32) as usize] = true;
        }
    }
    m
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::canvas::WHITE;

    const RED: Rgba = [255, 0, 0, 255];

    #[test]
    fn fills_triangle() {
        let mut c = Canvas::new(20, 20, WHITE);
        fill_polygons(&mut c, &[vec![(10.0, 2.0), (18.0, 18.0), (2.0, 18.0)]], RED);
        assert_eq!(c.get_pixel(10, 10), Some(RED));
        assert_eq!(c.get_pixel(3, 4), Some(WHITE));
        assert_eq!(c.get_pixel(17, 17), Some(RED));
    }

    #[test]
    fn even_odd_hole() {
        let mut c = Canvas::new(20, 20, WHITE);
        let outer = vec![(0.0, 0.0), (19.0, 0.0), (19.0, 19.0), (0.0, 19.0)];
        let inner = vec![(5.0, 5.0), (14.0, 5.0), (14.0, 14.0), (5.0, 14.0)];
        fill_polygons(&mut c, &[outer, inner], RED);
        assert_eq!(c.get_pixel(2, 10), Some(RED));
        assert_eq!(c.get_pixel(10, 10), Some(WHITE));
    }
}
