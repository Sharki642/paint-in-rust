//! Scanline-Polygonfüllung (Even-Odd-Regel) für einen oder mehrere geschlossene Pfade.
//! Koordinaten sind Pixelindizes (Punkt (3,4) = Mitte von Pixel 3,4).

use crate::canvas::{Canvas, Rgba};

pub fn fill_polygons(canvas: &mut Canvas, paths: &[Vec<(f32, f32)>], color: Rgba) {
    let pts = paths.iter().flatten();
    let (mut ymin, mut ymax) = (f32::MAX, f32::MIN);
    for &(_, y) in pts {
        ymin = ymin.min(y);
        ymax = ymax.max(y);
    }
    if ymin > ymax {
        return;
    }
    let y0 = (ymin.ceil() as i32).max(0);
    let y1 = (ymax.floor() as i32).min(canvas.height() as i32 - 1);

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
                canvas.fill_rect(xl, y, xr - xl + 1, 1, color);
            }
        }
    }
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
