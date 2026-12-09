//! Scanline-Flood-Fill (iterativ mit eigenem Stack, kein Rekursions-Overflow).

use crate::canvas::{Canvas, IRect, Rgba};

/// Füllt die zusammenhängende Fläche gleicher Farbe (4er-Nachbarschaft) ab (x, y).
pub fn flood_fill(canvas: &mut Canvas, x: i32, y: i32, color: Rgba) {
    let Some(target) = canvas.get_pixel(x, y) else { return };
    if target == color {
        return;
    }
    let (w, h) = (canvas.width(), canvas.height());
    let (mut bx0, mut by0, mut bx1, mut by1) = (u32::MAX, u32::MAX, 0u32, 0u32);

    let mut stack = vec![(x as u32, y as u32)];
    while let Some((sx, sy)) = stack.pop() {
        if canvas.get_raw(sx, sy) != target {
            continue;
        }
        // Span nach links und rechts ausdehnen
        let mut lx = sx;
        while lx > 0 && canvas.get_raw(lx - 1, sy) == target {
            lx -= 1;
        }
        let mut rx = sx;
        while rx + 1 < w && canvas.get_raw(rx + 1, sy) == target {
            rx += 1;
        }
        for i in lx..=rx {
            canvas.put_raw(i, sy, color);
        }
        bx0 = bx0.min(lx);
        bx1 = bx1.max(rx);
        by0 = by0.min(sy);
        by1 = by1.max(sy);

        // Pro zusammenhängendem Abschnitt in der Zeile darüber/darunter einen Seed
        let neighbors = [sy.checked_sub(1), (sy + 1 < h).then_some(sy + 1)];
        for ny in neighbors.into_iter().flatten() {
            let mut i = lx;
            while i <= rx {
                if canvas.get_raw(i, ny) == target {
                    stack.push((i, ny));
                    while i <= rx && canvas.get_raw(i, ny) == target {
                        i += 1;
                    }
                } else {
                    i += 1;
                }
            }
        }
    }

    if bx0 <= bx1 {
        canvas.mark_dirty(IRect { x: bx0, y: by0, w: bx1 - bx0 + 1, h: by1 - by0 + 1 });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::canvas::{Dirty, WHITE};

    const BLACK: Rgba = [0, 0, 0, 255];
    const RED: Rgba = [255, 0, 0, 255];

    #[test]
    fn fills_enclosed_area_only() {
        let mut c = Canvas::new(7, 7, WHITE);
        // Quadrat-Rahmen 1..=5
        for i in 1..=5 {
            c.set_pixel(i, 1, BLACK);
            c.set_pixel(i, 5, BLACK);
            c.set_pixel(1, i, BLACK);
            c.set_pixel(5, i, BLACK);
        }
        c.take_dirty();
        flood_fill(&mut c, 3, 3, RED);
        assert_eq!(c.get_pixel(3, 3), Some(RED));
        assert_eq!(c.get_pixel(2, 4), Some(RED));
        assert_eq!(c.get_pixel(1, 1), Some(BLACK));
        assert_eq!(c.get_pixel(0, 0), Some(WHITE));
        assert_eq!(c.take_dirty(), Dirty::Rect(IRect { x: 2, y: 2, w: 3, h: 3 }));
    }

    #[test]
    fn large_area_no_overflow() {
        let mut c = Canvas::new(2000, 2000, WHITE);
        flood_fill(&mut c, 0, 0, RED);
        assert_eq!(c.get_pixel(1999, 1999), Some(RED));
    }

    #[test]
    fn concave_shape() {
        // U-Form: Füllung muss um die Ecke laufen
        let mut c = Canvas::new(5, 5, WHITE);
        for y in 0..4 {
            c.set_pixel(2, y, BLACK);
        }
        flood_fill(&mut c, 0, 0, RED);
        assert_eq!(c.get_pixel(4, 0), Some(RED));
        assert_eq!(c.get_pixel(2, 4), Some(RED));
    }
}
