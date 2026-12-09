//! Bresenham-Linie.

/// Ruft `plot` für jeden Pixel der Linie von (x0,y0) bis (x1,y1) auf (inkl. Endpunkte).
pub fn line(x0: i32, y0: i32, x1: i32, y1: i32, mut plot: impl FnMut(i32, i32)) {
    let dx = (x1 - x0).abs();
    let dy = -(y1 - y0).abs();
    let sx = if x0 < x1 { 1 } else { -1 };
    let sy = if y0 < y1 { 1 } else { -1 };
    let mut err = dx + dy;
    let (mut x, mut y) = (x0, y0);
    loop {
        plot(x, y);
        if x == x1 && y == y1 {
            break;
        }
        let e2 = 2 * err;
        if e2 >= dy {
            err += dy;
            x += sx;
        }
        if e2 <= dx {
            err += dx;
            y += sy;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn collect(x0: i32, y0: i32, x1: i32, y1: i32) -> Vec<(i32, i32)> {
        let mut v = Vec::new();
        line(x0, y0, x1, y1, |x, y| v.push((x, y)));
        v
    }

    #[test]
    fn single_point() {
        assert_eq!(collect(3, 3, 3, 3), vec![(3, 3)]);
    }

    #[test]
    fn horizontal_and_diagonal() {
        assert_eq!(collect(0, 0, 3, 0), vec![(0, 0), (1, 0), (2, 0), (3, 0)]);
        assert_eq!(collect(2, 2, 0, 0), vec![(2, 2), (1, 1), (0, 0)]);
    }

    #[test]
    fn steep_line_is_connected() {
        let pts = collect(0, 0, 2, 7);
        assert_eq!(pts.len(), 8);
        for w in pts.windows(2) {
            assert!((w[0].0 - w[1].0).abs() <= 1 && (w[0].1 - w[1].1).abs() <= 1);
        }
    }
}
