//! Undo/Redo.
//!
//! Statt vor jeder Aktion das ganze Bild zu kopieren, hält `History` eine „Schatten“-Kopie
//! des zuletzt bestätigten Zustands. Beim `commit` wird nur der geänderte Bereich
//! (Dirty Rect der Aktion) als Vorher/Nachher gespeichert. Ändert sich die Bildgröße,
//! wird das ganze Bild gespeichert.

use crate::canvas::{Canvas, IRect};

const MAX_STEPS: usize = 50;
const MAX_BYTES: usize = 512 * 1024 * 1024;

#[derive(Clone)]
struct Image {
    w: u32,
    h: u32,
    pixels: Vec<u8>,
}

impl Image {
    fn of(c: &Canvas) -> Self {
        Self { w: c.width(), h: c.height(), pixels: c.pixels().to_vec() }
    }

    fn region(&self, r: IRect) -> Vec<u8> {
        let row = (r.w * 4) as usize;
        let mut out = Vec::with_capacity(row * r.h as usize);
        for y in r.y..r.y + r.h {
            let i = ((y * self.w + r.x) * 4) as usize;
            out.extend_from_slice(&self.pixels[i..i + row]);
        }
        out
    }

    fn write_region(&mut self, r: IRect, bytes: &[u8]) {
        let row = (r.w * 4) as usize;
        for (k, y) in (r.y..r.y + r.h).enumerate() {
            let i = ((y * self.w + r.x) * 4) as usize;
            self.pixels[i..i + row].copy_from_slice(&bytes[k * row..(k + 1) * row]);
        }
    }
}

enum Edit {
    Region { rect: IRect, before: Vec<u8>, after: Vec<u8> },
    Full { before: Image, after: Image },
}

impl Edit {
    fn bytes(&self) -> usize {
        match self {
            Edit::Region { before, after, .. } => before.len() + after.len(),
            Edit::Full { before, after } => before.pixels.len() + after.pixels.len(),
        }
    }
}

pub struct History {
    undo: Vec<Edit>,
    redo: Vec<Edit>,
    shadow: Image,
}

impl History {
    pub fn new(canvas: &mut Canvas) -> Self {
        canvas.take_change();
        Self { undo: Vec::new(), redo: Vec::new(), shadow: Image::of(canvas) }
    }

    /// Neues/geöffnetes Bild: Verlauf leeren.
    pub fn reset(&mut self, canvas: &mut Canvas) {
        *self = Self::new(canvas);
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    /// Schließt eine Aktion ab. Gibt false zurück, wenn sich nichts geändert hat.
    pub fn commit(&mut self, canvas: &mut Canvas) -> bool {
        let Some(r) = canvas.take_change() else { return false };
        let edit = if canvas.width() == self.shadow.w && canvas.height() == self.shadow.h {
            let before = self.shadow.region(r);
            let after = canvas.region_rgba(r);
            if before == after {
                return false;
            }
            self.shadow.write_region(r, &after);
            Edit::Region { rect: r, before, after }
        } else {
            let after = Image::of(canvas);
            let before = std::mem::replace(&mut self.shadow, after.clone());
            Edit::Full { before, after }
        };
        self.undo.push(edit);
        self.redo.clear();
        self.trim();
        true
    }

    /// Verwirft alle Änderungen seit dem letzten Commit (z. B. Strich mit Rechtsklick abbrechen).
    pub fn revert_uncommitted(&mut self, canvas: &mut Canvas) {
        let Some(r) = canvas.take_change() else { return };
        if canvas.width() == self.shadow.w && canvas.height() == self.shadow.h {
            canvas.write_region(r, &self.shadow.region(r));
        } else {
            let s = self.shadow.clone();
            canvas.replace_contents(s.w, s.h, s.pixels);
        }
        canvas.take_change();
    }

    pub fn undo(&mut self, canvas: &mut Canvas) -> bool {
        self.revert_uncommitted(canvas);
        let Some(edit) = self.undo.pop() else { return false };
        match &edit {
            Edit::Region { rect, before, .. } => self.apply_region(canvas, *rect, before),
            Edit::Full { before, .. } => self.apply_full(canvas, before),
        }
        self.redo.push(edit);
        true
    }

    pub fn redo(&mut self, canvas: &mut Canvas) -> bool {
        self.revert_uncommitted(canvas);
        let Some(edit) = self.redo.pop() else { return false };
        match &edit {
            Edit::Region { rect, after, .. } => self.apply_region(canvas, *rect, after),
            Edit::Full { after, .. } => self.apply_full(canvas, after),
        }
        self.undo.push(edit);
        true
    }

    fn apply_region(&mut self, canvas: &mut Canvas, r: IRect, bytes: &[u8]) {
        canvas.write_region(r, bytes);
        self.shadow.write_region(r, bytes);
        canvas.take_change();
    }

    fn apply_full(&mut self, canvas: &mut Canvas, img: &Image) {
        canvas.replace_contents(img.w, img.h, img.pixels.clone());
        self.shadow = img.clone();
        canvas.take_change();
    }

    fn trim(&mut self) {
        let mut total: usize = self.undo.iter().map(Edit::bytes).sum();
        while self.undo.len() > MAX_STEPS || (total > MAX_BYTES && self.undo.len() > 1) {
            total -= self.undo.remove(0).bytes();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::canvas::{Rgba, WHITE};

    const RED: Rgba = [255, 0, 0, 255];
    const BLUE: Rgba = [0, 0, 255, 255];

    #[test]
    fn undo_redo_region() {
        let mut c = Canvas::new(10, 10, WHITE);
        let mut h = History::new(&mut c);
        c.set_pixel(1, 1, RED);
        c.set_pixel(3, 2, RED);
        assert!(h.commit(&mut c));
        c.set_pixel(5, 5, BLUE);
        assert!(h.commit(&mut c));

        assert!(h.undo(&mut c));
        assert_eq!(c.get_pixel(5, 5), Some(WHITE));
        assert_eq!(c.get_pixel(1, 1), Some(RED));
        assert!(h.undo(&mut c));
        assert_eq!(c.get_pixel(1, 1), Some(WHITE));
        assert!(!h.undo(&mut c));

        assert!(h.redo(&mut c));
        assert!(h.redo(&mut c));
        assert_eq!(c.get_pixel(3, 2), Some(RED));
        assert_eq!(c.get_pixel(5, 5), Some(BLUE));
        assert!(!h.redo(&mut c));
    }

    #[test]
    fn new_action_clears_redo() {
        let mut c = Canvas::new(4, 4, WHITE);
        let mut h = History::new(&mut c);
        c.set_pixel(0, 0, RED);
        h.commit(&mut c);
        h.undo(&mut c);
        c.set_pixel(1, 1, BLUE);
        h.commit(&mut c);
        assert!(!h.can_redo());
    }

    #[test]
    fn no_change_no_step() {
        let mut c = Canvas::new(4, 4, WHITE);
        let mut h = History::new(&mut c);
        c.set_pixel(0, 0, WHITE); // gleiche Farbe
        assert!(!h.commit(&mut c));
        assert!(!h.can_undo());
    }

    #[test]
    fn undo_resize() {
        let mut c = Canvas::new(4, 4, WHITE);
        let mut h = History::new(&mut c);
        c.set_pixel(3, 3, RED);
        h.commit(&mut c);
        c.resize_canvas(2, 2, WHITE);
        h.commit(&mut c);
        h.undo(&mut c);
        assert_eq!((c.width(), c.height()), (4, 4));
        assert_eq!(c.get_pixel(3, 3), Some(RED));
        h.redo(&mut c);
        assert_eq!((c.width(), c.height()), (2, 2));
    }

    #[test]
    fn revert_cancels_stroke() {
        let mut c = Canvas::new(4, 4, WHITE);
        let mut h = History::new(&mut c);
        c.set_pixel(2, 2, RED);
        h.revert_uncommitted(&mut c);
        assert_eq!(c.get_pixel(2, 2), Some(WHITE));
        assert!(!h.commit(&mut c));
    }
}
