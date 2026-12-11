//! Ellipse in einer Bounding-Box (x0,y0)-(x1,y1), Endpunkte inklusive.
//!
//! Statt des klassischen Midpoint-Algorithmus (der nur ganzzahlige Mittelpunkte kann)
//! wird die Ellipsengleichung zeilen- und spaltenweise ausgewertet. So stimmen auch
//! gerade Breiten/Höhen exakt mit der Box überein, und der Umriss bleibt lückenlos.

fn params(x0: i32, y0: i32, x1: i32, y1: i32) -> (f32, f32, f32, f32) {
    let cx = (x0 + x1) as f32 / 2.0;
    let cy = (y0 + y1) as f32 / 2.0;
    let a = (x1 - x0) as f32 / 2.0;
    let b = (y1 - y0) as f32 / 2.0;
    (cx, cy, a, b)
}

fn extent(r: f32, d: f32, other: f32) -> f32 {
    if other <= 0.0 {
        return r;
    }
    let t = 1.0 - (d / other).powi(2);
    r * t.max(0.0).sqrt()
}

/// Ruft `span(y, xl, xr)` für jede Zeile der gefüllten Ellipse auf.
pub fn fill_spans(x0: i32, y0: i32, x1: i32, y1: i32, mut span: impl FnMut(i32, i32, i32)) {
    let (cx, cy, a, b) = params(x0, y0, x1, y1);
    for y in y0..=y1 {
        let e = extent(a, y as f32 - cy, b);
        span(y, (cx - e).round() as i32, (cx + e).round() as i32);
    }
}

/// Ruft `plot(x, y)` für jeden Pixel des 1-px-Umrisses auf (Pixel können doppelt kommen).
pub fn outline(x0: i32, y0: i32, x1: i32, y1: i32, mut plot: impl FnMut(i32, i32)) {
    let (cx, cy, a, b) = params(x0, y0, x1, y1);
    // Zeilen-Durchlauf deckt die steilen Bereiche ab …
    for y in y0..=y1 {
        let e = extent(a, y as f32 - cy, b);
        plot((cx - e).round() as i32, y);
        plot((cx + e).round() as i32, y);
    }
    // … Spalten-Durchlauf die flachen.
    for x in x0..=x1 {
        let e = extent(b, x as f32 - cx, a);
        plot(x, (cy - e).round() as i32);
        plot(x, (cy + e).round() as i32);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn touches_bounding_box() {
        let mut pts = Vec::new();
        outline(2, 3, 12, 9, |x, y| pts.push((x, y)));
        assert!(pts.iter().all(|&(x, y)| (2..=12).contains(&x) && (3..=9).contains(&y)));
        assert!(pts.contains(&(7, 3)) && pts.contains(&(7, 9)));
        assert!(pts.contains(&(2, 6)) && pts.contains(&(12, 6)));
    }

    #[test]
    fn fill_is_inside_box() {
        fill_spans(0, 0, 9, 5, |y, l, r| {
            assert!((0..=5).contains(&y));
            assert!(0 <= l && l <= r && r <= 9);
        });
    }
}
