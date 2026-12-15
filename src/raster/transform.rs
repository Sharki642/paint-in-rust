//! Bild-Transformationen: Spiegeln, Drehen, Skalieren, Verzerren.
//! Arbeiten auf einem RGBA-Puffer mit optionaler Maske (für Freiform-Auswahlen).

use crate::canvas::Rgba;

#[derive(Clone, Debug, PartialEq)]
pub struct Img {
    pub w: u32,
    pub h: u32,
    pub px: Vec<u8>,
    /// true = Pixel gehört zur Auswahl. None = alles.
    pub mask: Option<Vec<bool>>,
}

impl Img {
    pub fn new(w: u32, h: u32, px: Vec<u8>) -> Self {
        debug_assert_eq!(px.len(), (w * h * 4) as usize);
        Self { w, h, px, mask: None }
    }

    #[inline]
    pub fn get(&self, x: u32, y: u32) -> Rgba {
        let i = ((y * self.w + x) * 4) as usize;
        [self.px[i], self.px[i + 1], self.px[i + 2], self.px[i + 3]]
    }

    #[inline]
    pub fn masked(&self, x: u32, y: u32) -> bool {
        self.mask.as_ref().is_none_or(|m| m[(y * self.w + x) as usize])
    }

    /// Ersetzt Pixel außerhalb der Maske durch `bg` und entfernt die Maske.
    pub fn flatten(mut self, bg: Rgba) -> Img {
        if let Some(m) = self.mask.take() {
            for (i, inside) in m.iter().enumerate() {
                if !inside {
                    self.px[i * 4..i * 4 + 4].copy_from_slice(&bg);
                }
            }
        }
        self
    }

    /// Allgemeines Umrechnen: `f(zielx, ziely)` liefert den Quellpixel oder None.
    /// Nicht abgebildete Zielpixel bekommen `bg` und fallen aus der Maske.
    fn remap(&self, nw: u32, nh: u32, bg: Rgba, f: impl Fn(i32, i32) -> Option<(i32, i32)>) -> Img {
        let (nw, nh) = (nw.max(1), nh.max(1));
        let mut px = Vec::with_capacity((nw * nh * 4) as usize);
        let mut mask = Vec::with_capacity((nw * nh) as usize);
        for y in 0..nh as i32 {
            for x in 0..nw as i32 {
                match f(x, y).filter(|&(sx, sy)| sx >= 0 && sy >= 0 && (sx as u32) < self.w && (sy as u32) < self.h) {
                    Some((sx, sy)) => {
                        px.extend_from_slice(&self.get(sx as u32, sy as u32));
                        mask.push(self.masked(sx as u32, sy as u32));
                    }
                    None => {
                        px.extend_from_slice(&bg);
                        mask.push(false);
                    }
                }
            }
        }
        let mask = (!mask.iter().all(|&b| b)).then_some(mask);
        Img { w: nw, h: nh, px, mask }
    }

    pub fn flip_h(&self) -> Img {
        let w = self.w as i32;
        self.remap(self.w, self.h, [0; 4], |x, y| Some((w - 1 - x, y)))
    }

    pub fn flip_v(&self) -> Img {
        let h = self.h as i32;
        self.remap(self.w, self.h, [0; 4], |x, y| Some((x, h - 1 - y)))
    }

    /// 90° im Uhrzeigersinn.
    pub fn rot_cw(&self) -> Img {
        let h = self.h as i32;
        self.remap(self.h, self.w, [0; 4], |x, y| Some((y, h - 1 - x)))
    }

    /// 90° gegen den Uhrzeigersinn.
    pub fn rot_ccw(&self) -> Img {
        let w = self.w as i32;
        self.remap(self.h, self.w, [0; 4], |x, y| Some((w - 1 - y, x)))
    }

    pub fn rot_180(&self) -> Img {
        let (w, h) = (self.w as i32, self.h as i32);
        self.remap(self.w, self.h, [0; 4], |x, y| Some((w - 1 - x, h - 1 - y)))
    }

    /// Pixelgenaues Strecken (für Auswahl-Anfasser).
    pub fn scale_nearest(&self, nw: u32, nh: u32) -> Img {
        if nw == self.w && nh == self.h {
            return self.clone();
        }
        let (sw, sh) = (self.w as f32 / nw.max(1) as f32, self.h as f32 / nh.max(1) as f32);
        self.remap(nw, nh, [0; 4], |x, y| Some((((x as f32 + 0.5) * sw) as i32, ((y as f32 + 0.5) * sh) as i32)))
    }

    /// Weiches Skalieren (Resize-Dialog). Maske wird nearest skaliert.
    pub fn resize_bilinear(&self, nw: u32, nh: u32) -> Img {
        let (nw, nh) = (nw.max(1), nh.max(1));
        if nw == self.w && nh == self.h {
            return self.clone();
        }
        let mut out = self.scale_nearest(nw, nh);
        let (sw, sh) = (self.w as f32 / nw as f32, self.h as f32 / nh as f32);
        for y in 0..nh {
            let fy = ((y as f32 + 0.5) * sh - 0.5).clamp(0.0, (self.h - 1) as f32);
            let (y0, ty) = (fy.floor() as u32, fy.fract());
            let y1 = (y0 + 1).min(self.h - 1);
            for x in 0..nw {
                let fx = ((x as f32 + 0.5) * sw - 0.5).clamp(0.0, (self.w - 1) as f32);
                let (x0, tx) = (fx.floor() as u32, fx.fract());
                let x1 = (x0 + 1).min(self.w - 1);
                let (a, b, c, d) = (self.get(x0, y0), self.get(x1, y0), self.get(x0, y1), self.get(x1, y1));
                let i = ((y * nw + x) * 4) as usize;
                for k in 0..4 {
                    let top = a[k] as f32 * (1.0 - tx) + b[k] as f32 * tx;
                    let bot = c[k] as f32 * (1.0 - tx) + d[k] as f32 * tx;
                    out.px[i + k] = (top * (1.0 - ty) + bot * ty).round() as u8;
                }
            }
        }
        out
    }

    /// Verzerren um `deg_x` (waagrecht) und `deg_y` (senkrecht), −89…89°.
    /// Die Fläche wächst; neue Pixel bekommen `bg` und liegen außerhalb der Maske.
    pub fn skew(&self, deg_x: f32, deg_y: f32, bg: Rgba) -> Img {
        let mut img = self.clone();
        if deg_x != 0.0 {
            let t = deg_x.clamp(-89.0, 89.0).to_radians().tan();
            let extra = (img.h as f32 * t.abs()).round() as i32;
            let src = img;
            let h = src.h as f32;
            img = src.remap(src.w + extra as u32, src.h, bg, |x, y| {
                // obere Kante verschiebt sich bei positivem Winkel nach rechts
                let shift = if t >= 0.0 { (h - 1.0 - y as f32) * t } else { y as f32 * -t };
                Some(((x as f32 - shift).round() as i32, y))
            });
        }
        if deg_y != 0.0 {
            let t = deg_y.clamp(-89.0, 89.0).to_radians().tan();
            let extra = (img.w as f32 * t.abs()).round() as i32;
            let src = img;
            let w = src.w as f32;
            img = src.remap(src.w, src.h + extra as u32, bg, |x, y| {
                let shift = if t >= 0.0 { (w - 1.0 - x as f32) * t } else { x as f32 * -t };
                Some((x, (y as f32 - shift).round() as i32))
            });
        }
        img
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Img {
        // 3×2: Pixel-Wert = Index
        let px = (0..6u8).flat_map(|i| [i, 0, 0, 255]).collect();
        Img::new(3, 2, px)
    }

    fn reds(img: &Img) -> Vec<u8> {
        img.px.chunks(4).map(|p| p[0]).collect()
    }

    #[test]
    fn flips_and_rotations() {
        let s = sample(); // 0 1 2 / 3 4 5
        assert_eq!(reds(&s.flip_h()), vec![2, 1, 0, 5, 4, 3]);
        assert_eq!(reds(&s.flip_v()), vec![3, 4, 5, 0, 1, 2]);
        let cw = s.rot_cw(); // 3 0 / 4 1 / 5 2
        assert_eq!((cw.w, cw.h), (2, 3));
        assert_eq!(reds(&cw), vec![3, 0, 4, 1, 5, 2]);
        assert_eq!(cw.rot_ccw(), s);
        assert_eq!(reds(&s.rot_180()), vec![5, 4, 3, 2, 1, 0]);
    }

    #[test]
    fn scale_and_resize() {
        let s = sample();
        let big = s.scale_nearest(6, 4);
        assert_eq!((big.w, big.h), (6, 4));
        assert_eq!(big.get(5, 3)[0], 5);
        let r = s.resize_bilinear(6, 4);
        assert_eq!(r.get(0, 0)[0], 0);
        assert_eq!(r.get(5, 3)[0], 5);
    }

    #[test]
    fn skew_grows_and_masks() {
        let s = sample();
        let k = s.skew(45.0, 0.0, [9, 9, 9, 255]);
        assert_eq!(k.h, 2);
        assert_eq!(k.w, 5);
        assert!(k.mask.is_some());
    }
}
