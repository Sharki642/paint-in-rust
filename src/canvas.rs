//! RGBA-Pixelpuffer der Leinwand inkl. Dirty-Rect-Tracking.
//! Bewusst unabhängig von egui, damit die Raster-Algorithmen testbar bleiben.

pub type Rgba = [u8; 4];

pub const WHITE: Rgba = [255, 255, 255, 255];

/// Ganzzahliges Rechteck in Bildkoordinaten.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IRect {
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
}

impl IRect {
    pub fn union(self, o: IRect) -> IRect {
        let x0 = self.x.min(o.x);
        let y0 = self.y.min(o.y);
        let x1 = (self.x + self.w).max(o.x + o.w);
        let y1 = (self.y + self.h).max(o.y + o.h);
        IRect { x: x0, y: y0, w: x1 - x0, h: y1 - y0 }
    }
}

/// Was seit dem letzten Textur-Upload geändert wurde.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dirty {
    None,
    Full,
    Rect(IRect),
}

pub struct Canvas {
    width: u32,
    height: u32,
    pixels: Vec<u8>,
    dirty: Dirty,
    /// Wird bei jeder Pixeländerung erhöht – damit erkennt die App „ungespeichert“.
    revision: u64,
    /// Geänderter Bereich seit dem letzten Undo-Commit (unabhängig vom Textur-Dirty-Rect).
    change: Option<IRect>,
}

#[allow(dead_code)] // Teile davon werden erst in späteren Meilensteinen benutzt
impl Canvas {
    pub fn new(width: u32, height: u32, fill: Rgba) -> Self {
        let width = width.max(1);
        let height = height.max(1);
        Self {
            width,
            height,
            pixels: fill.repeat((width * height) as usize),
            dirty: Dirty::Full,
            revision: 0,
            change: None,
        }
    }

    /// Erzeugt eine Leinwand aus vorhandenen RGBA-Daten (z. B. geladenes Bild).
    pub fn from_rgba(width: u32, height: u32, pixels: Vec<u8>) -> Self {
        assert_eq!(pixels.len(), (width * height * 4) as usize);
        Self { width, height, pixels, dirty: Dirty::Full, revision: 0, change: None }
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn width(&self) -> u32 {
        self.width
    }

    pub fn height(&self) -> u32 {
        self.height
    }

    pub fn pixels(&self) -> &[u8] {
        &self.pixels
    }

    #[inline]
    pub fn in_bounds(&self, x: i32, y: i32) -> bool {
        x >= 0 && y >= 0 && (x as u32) < self.width && (y as u32) < self.height
    }

    #[inline]
    fn idx(&self, x: u32, y: u32) -> usize {
        ((y * self.width + x) * 4) as usize
    }

    pub fn get_pixel(&self, x: i32, y: i32) -> Option<Rgba> {
        if !self.in_bounds(x, y) {
            return None;
        }
        let i = self.idx(x as u32, y as u32);
        Some([self.pixels[i], self.pixels[i + 1], self.pixels[i + 2], self.pixels[i + 3]])
    }

    /// Setzt einen Pixel deckend; außerhalb der Leinwand wird ignoriert.
    pub fn set_pixel(&mut self, x: i32, y: i32, c: Rgba) {
        if !self.in_bounds(x, y) {
            return;
        }
        let i = self.idx(x as u32, y as u32);
        self.pixels[i..i + 4].copy_from_slice(&c);
        self.mark_dirty(IRect { x: x as u32, y: y as u32, w: 1, h: 1 });
    }

    /// Lesen ohne Bounds-Check auf i32 (Aufrufer garantiert x < w, y < h).
    #[inline]
    pub fn get_raw(&self, x: u32, y: u32) -> Rgba {
        let i = self.idx(x, y);
        [self.pixels[i], self.pixels[i + 1], self.pixels[i + 2], self.pixels[i + 3]]
    }

    /// Schreiben ohne Dirty-Markierung – Aufrufer muss `mark_dirty` selbst aufrufen.
    #[inline]
    pub fn put_raw(&mut self, x: u32, y: u32, c: Rgba) {
        let i = self.idx(x, y);
        self.pixels[i..i + 4].copy_from_slice(&c);
    }

    /// Schneidet ein (evtl. teilweise außerhalb liegendes) Rechteck auf die Leinwand zu.
    pub fn clip_rect(&self, x: i32, y: i32, w: i32, h: i32) -> Option<IRect> {
        let x0 = x.max(0);
        let y0 = y.max(0);
        let x1 = (x + w).min(self.width as i32);
        let y1 = (y + h).min(self.height as i32);
        (x1 > x0 && y1 > y0).then(|| IRect { x: x0 as u32, y: y0 as u32, w: (x1 - x0) as u32, h: (y1 - y0) as u32 })
    }

    pub fn fill_rect(&mut self, x: i32, y: i32, w: i32, h: i32, c: Rgba) {
        let Some(r) = self.clip_rect(x, y, w, h) else { return };
        for yy in r.y..r.y + r.h {
            for xx in r.x..r.x + r.w {
                self.put_raw(xx, yy, c);
            }
        }
        self.mark_dirty(r);
    }

    /// Ersetzt im Rechteck alle Pixel der Farbe `from` durch `to` (Farb-Radierer).
    pub fn replace_in_rect(&mut self, x: i32, y: i32, w: i32, h: i32, from: Rgba, to: Rgba) {
        let Some(r) = self.clip_rect(x, y, w, h) else { return };
        for yy in r.y..r.y + r.h {
            for xx in r.x..r.x + r.w {
                if self.get_raw(xx, yy) == from {
                    self.put_raw(xx, yy, to);
                }
            }
        }
        self.mark_dirty(r);
    }

    /// Alpha-Blending (source-over) eines Pixels.
    pub fn blend_pixel(&mut self, x: i32, y: i32, c: Rgba) {
        if c[3] == 255 {
            return self.set_pixel(x, y, c);
        }
        if c[3] == 0 {
            return;
        }
        let Some(dst) = self.get_pixel(x, y) else { return };
        let sa = c[3] as f32 / 255.0;
        let da = dst[3] as f32 / 255.0;
        let oa = sa + da * (1.0 - sa);
        let mut out = [0u8; 4];
        for k in 0..3 {
            let v = (c[k] as f32 * sa + dst[k] as f32 * da * (1.0 - sa)) / oa.max(1e-6);
            out[k] = v.round().clamp(0.0, 255.0) as u8;
        }
        out[3] = (oa * 255.0).round() as u8;
        self.set_pixel(x, y, out);
    }

    pub fn fill(&mut self, c: Rgba) {
        for px in self.pixels.chunks_exact_mut(4) {
            px.copy_from_slice(&c);
        }
        self.mark_all_dirty();
    }

    /// Ändert die Leinwandgröße; Inhalt bleibt oben links erhalten,
    /// neue Flächen werden mit `bg` gefüllt.
    pub fn resize_canvas(&mut self, new_w: u32, new_h: u32, bg: Rgba) {
        let new_w = new_w.max(1);
        let new_h = new_h.max(1);
        if new_w == self.width && new_h == self.height {
            return;
        }
        let mut out = bg.repeat((new_w * new_h) as usize);
        let copy_w = self.width.min(new_w) as usize;
        for y in 0..self.height.min(new_h) {
            let src = self.idx(0, y);
            let dst = (y * new_w * 4) as usize;
            out[dst..dst + copy_w * 4].copy_from_slice(&self.pixels[src..src + copy_w * 4]);
        }
        self.width = new_w;
        self.height = new_h;
        self.pixels = out;
        self.mark_all_dirty();
    }

    fn full_rect(&self) -> IRect {
        IRect { x: 0, y: 0, w: self.width, h: self.height }
    }

    pub fn mark_dirty(&mut self, r: IRect) {
        self.revision += 1;
        self.change = Some(self.change.map_or(r, |c| c.union(r)));
        self.dirty = match self.dirty {
            Dirty::None => Dirty::Rect(r),
            Dirty::Full => Dirty::Full,
            Dirty::Rect(old) => Dirty::Rect(old.union(r)),
        };
    }

    pub fn mark_all_dirty(&mut self) {
        self.revision += 1;
        self.change = Some(self.full_rect());
        self.dirty = Dirty::Full;
    }

    /// Liefert und löscht den seit dem letzten Aufruf geänderten Bereich (für Undo).
    pub fn take_change(&mut self) -> Option<IRect> {
        self.change.take()
    }

    /// Schreibt einen zusammenhängenden RGBA-Puffer (Größe r.w × r.h) zurück.
    pub fn write_region(&mut self, r: IRect, bytes: &[u8]) {
        let row = (r.w * 4) as usize;
        for (k, y) in (r.y..r.y + r.h).enumerate() {
            let i = self.idx(r.x, y);
            self.pixels[i..i + row].copy_from_slice(&bytes[k * row..(k + 1) * row]);
        }
        self.mark_dirty(r);
    }

    /// Ersetzt Größe und Inhalt komplett, behält aber den Änderungszähler bei.
    pub fn replace_contents(&mut self, width: u32, height: u32, pixels: Vec<u8>) {
        assert_eq!(pixels.len(), (width * height * 4) as usize);
        self.width = width;
        self.height = height;
        self.pixels = pixels;
        self.mark_all_dirty();
    }

    pub fn take_dirty(&mut self) -> Dirty {
        std::mem::replace(&mut self.dirty, Dirty::None)
    }

    /// Kopiert einen rechteckigen Ausschnitt als zusammenhängenden RGBA-Puffer.
    pub fn region_rgba(&self, r: IRect) -> Vec<u8> {
        let mut out = Vec::with_capacity((r.w * r.h * 4) as usize);
        for y in r.y..r.y + r.h {
            let i = self.idx(r.x, y);
            out.extend_from_slice(&self.pixels[i..i + (r.w * 4) as usize]);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn set_and_get() {
        let mut c = Canvas::new(4, 3, WHITE);
        c.take_dirty();
        c.set_pixel(2, 1, [1, 2, 3, 255]);
        assert_eq!(c.get_pixel(2, 1), Some([1, 2, 3, 255]));
        assert_eq!(c.get_pixel(4, 0), None);
        assert_eq!(c.take_dirty(), Dirty::Rect(IRect { x: 2, y: 1, w: 1, h: 1 }));
    }

    #[test]
    fn dirty_union() {
        let mut c = Canvas::new(10, 10, WHITE);
        c.take_dirty();
        c.set_pixel(1, 1, [0, 0, 0, 255]);
        c.set_pixel(5, 7, [0, 0, 0, 255]);
        assert_eq!(c.take_dirty(), Dirty::Rect(IRect { x: 1, y: 1, w: 5, h: 7 }));
    }

    #[test]
    fn resize_keeps_content() {
        let mut c = Canvas::new(3, 3, WHITE);
        c.set_pixel(1, 1, [9, 9, 9, 255]);
        c.resize_canvas(5, 2, [0, 0, 0, 255]);
        assert_eq!(c.get_pixel(1, 1), Some([9, 9, 9, 255]));
        assert_eq!(c.get_pixel(4, 1), Some([0, 0, 0, 255]));
        assert_eq!(c.region_rgba(IRect { x: 0, y: 0, w: 5, h: 2 }).len(), 40);
    }
}
