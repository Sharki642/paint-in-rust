//! Auswahl, Zwischenablage und Bild-Befehle (Zuschneiden, Drehen, Größe ändern …).

use std::borrow::Cow;

use super::{PaintApp, CANVAS_MARGIN};
use crate::canvas::{IRect, WHITE};
use crate::io;
use crate::raster::transform::Img;
use crate::tools::select::SelectTool;
use crate::tools::{self, ToolCtx, ToolKind};
use crate::ui::dialogs::{PropsDlg, ResizeDlg};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RotOp {
    Right,
    Left,
    Half,
    FlipV,
    FlipH,
}

impl RotOp {
    pub const ALL: [RotOp; 5] = [RotOp::Right, RotOp::Left, RotOp::Half, RotOp::FlipV, RotOp::FlipH];

    pub fn label(self) -> &'static str {
        match self {
            RotOp::Right => "Rotate right 90°",
            RotOp::Left => "Rotate left 90°",
            RotOp::Half => "Rotate 180°",
            RotOp::FlipV => "Flip vertical",
            RotOp::FlipH => "Flip horizontal",
        }
    }

    pub fn apply(self, img: &Img) -> Img {
        match self {
            RotOp::Right => img.rot_cw(),
            RotOp::Left => img.rot_ccw(),
            RotOp::Half => img.rot_180(),
            RotOp::FlipV => img.flip_v(),
            RotOp::FlipH => img.flip_h(),
        }
    }
}

impl PaintApp {
    /// Führt `f` mit dem Auswahl-Tool aus – falls es das aktive Tool ist.
    fn with_select<R>(&mut self, f: impl FnOnce(&mut SelectTool, &mut ToolCtx) -> R) -> Option<R> {
        let mut out = None;
        self.run_tool(|t, c| {
            if let Some(s) = t.as_select() {
                out = Some(f(s, c));
            }
        });
        out
    }

    pub fn has_selection(&mut self) -> bool {
        self.with_select(|s, _| s.has_selection()).unwrap_or(false)
    }

    fn whole_image(&self) -> Img {
        Img::new(self.canvas.width(), self.canvas.height(), self.canvas.pixels().to_vec())
    }

    /// Ersetzt das ganze Bild (ein Undo-Schritt).
    fn set_whole_image(&mut self, img: Img) {
        let img = img.flatten(self.colors.color2);
        self.canvas.replace_contents(img.w, img.h, img.px);
        self.history.commit(&mut self.canvas);
    }

    /// Wechselt zum Auswahl-Tool (fixiert vorher alles Schwebende).
    fn ensure_select_tool(&mut self) {
        self.finish_tool();
        if self.tool_kind != ToolKind::Select {
            self.select_tool(ToolKind::Select);
        }
    }

    pub fn set_select_mode(&mut self, freeform: bool) {
        self.finish_tool();
        self.settings.select_freeform = freeform;
        self.tool_kind = ToolKind::Select;
        self.tool = tools::make_tool(ToolKind::Select, &self.settings);
        self.active_btn = None;
    }

    // ---------- Zwischenablage ----------

    fn clipboard(&mut self) -> Option<&mut arboard::Clipboard> {
        if self.clipboard.is_none() {
            self.clipboard = arboard::Clipboard::new().ok();
        }
        self.clipboard.as_mut()
    }

    fn clipboard_set(&mut self, img: &Img) {
        self.clip_internal = Some(img.clone());
        if let Some(cb) = self.clipboard() {
            let data = arboard::ImageData { width: img.w as usize, height: img.h as usize, bytes: Cow::Borrowed(&img.px) };
            let _ = cb.set_image(data);
        }
    }

    fn clipboard_get(&mut self) -> Option<Img> {
        if let Some(cb) = self.clipboard() {
            if let Ok(d) = cb.get_image() {
                return Some(Img::new(d.width as u32, d.height as u32, d.bytes.into_owned()));
            }
        }
        self.clip_internal.clone()
    }

    pub fn copy(&mut self) -> bool {
        let bg = self.colors.color2;
        let Some(Some(img)) = self.with_select(|s, _| s.image(bg)) else { return false };
        self.clipboard_set(&img);
        true
    }

    pub fn cut(&mut self) {
        if self.copy() {
            self.delete_selection();
        }
    }

    pub fn delete_selection(&mut self) {
        let deleted = self.with_select(|s, c| {
            let had = s.has_selection();
            s.delete(c);
            had
        });
        if deleted == Some(true) {
            self.history.commit(&mut self.canvas);
        } else if self.tool.is_busy() {
            // z. B. schwebende Form verwerfen
            self.cancel_action();
        }
    }

    pub fn paste(&mut self) {
        match self.clipboard_get() {
            Some(img) => self.paste_image(img),
            None => self.error = Some("The clipboard does not contain a picture.".into()),
        }
    }

    pub fn paste_from(&mut self) {
        let Some(p) = io::pick_open() else { return };
        match io::load(&p) {
            Ok(c) => self.paste_image(Img::new(c.width(), c.height(), c.pixels().to_vec())),
            Err(e) => self.error = Some(e),
        }
    }

    fn paste_image(&mut self, img: Img) {
        self.ensure_select_tool();
        // Leinwand vergrößern, falls das Bild nicht hineinpasst (eigener Undo-Schritt)
        let (cw, ch) = (self.canvas.width(), self.canvas.height());
        if img.w > cw || img.h > ch {
            self.canvas.resize_canvas(cw.max(img.w), ch.max(img.h), WHITE);
            self.history.commit(&mut self.canvas);
        }
        // oben links im sichtbaren Bereich einfügen
        let (cw, ch) = (self.canvas.width() as i32, self.canvas.height() as i32);
        let vis = (self.last_offset - eframe::egui::Vec2::splat(CANVAS_MARGIN)) / self.zoom;
        let x = (vis.x.max(0.0) as i32).min(cw - img.w as i32).max(0);
        let y = (vis.y.max(0.0) as i32).min(ch - img.h as i32).max(0);
        self.with_select(|s, c| s.set_float(c, img, x, y));
    }

    // ---------- Auswahl ----------

    pub fn select_all(&mut self) {
        self.ensure_select_tool();
        let r = IRect { x: 0, y: 0, w: self.canvas.width(), h: self.canvas.height() };
        self.with_select(|s, c| s.lift(c, r, None));
    }

    pub fn invert_selection(&mut self) {
        let (cw, ch) = (self.canvas.width(), self.canvas.height());
        let mask = self.with_select(|s, _| s.canvas_mask(cw, ch)).flatten();
        self.ensure_select_tool();
        let inv = match mask {
            Some(m) => m.iter().map(|b| !b).collect(),
            None => return,
        };
        let r = IRect { x: 0, y: 0, w: cw, h: ch };
        self.with_select(|s, c| s.lift(c, r, Some(inv)));
    }

    // ---------- Bild ----------

    pub fn crop(&mut self) {
        let Some(Some(img)) = self.with_select(|s, _| s.image(WHITE)) else { return };
        self.cancel_action();
        self.set_whole_image(img);
    }

    pub fn rotate(&mut self, op: RotOp) {
        if self.has_selection() {
            self.with_select(|s, c| s.transform(c, |i| op.apply(i)));
        } else {
            self.finish_tool();
            let img = op.apply(&self.whole_image());
            self.set_whole_image(img);
        }
    }

    pub fn open_resize_dialog(&mut self) {
        let base = match self.with_select(|s, _| s.image(WHITE)).flatten() {
            Some(img) => (img.w, img.h),
            None => (self.canvas.width(), self.canvas.height()),
        };
        self.resize_dlg = Some(ResizeDlg::new(base));
    }

    pub fn apply_resize(&mut self, nw: u32, nh: u32, skew_x: f32, skew_y: f32) {
        let bg = self.colors.color2;
        let f = move |i: &Img| {
            let r = i.resize_bilinear(nw, nh);
            if skew_x != 0.0 || skew_y != 0.0 {
                r.skew(skew_x, skew_y, bg)
            } else {
                r
            }
        };
        if self.has_selection() {
            self.with_select(|s, c| s.transform(c, f));
        } else {
            self.finish_tool();
            let img = f(&self.whole_image());
            self.set_whole_image(img);
        }
    }

    pub fn open_properties(&mut self) {
        self.finish_tool();
        self.props_dlg = Some(PropsDlg { w: self.canvas.width(), h: self.canvas.height() });
    }

    pub fn apply_properties(&mut self, w: u32, h: u32) {
        self.finish_tool();
        self.canvas.resize_canvas(w, h, WHITE);
        self.history.commit(&mut self.canvas);
    }
}
