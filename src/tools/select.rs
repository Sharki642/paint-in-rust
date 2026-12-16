//! Auswahl: Rechteck oder Freiform. Die Auswahl wird „angehoben“ und schwebt mit
//! Anfassern über der Leinwand (verschieben, strecken), bis sie fixiert wird.
//! An der alten Stelle bleibt ein Loch in Color 2 zurück – wie im Original.

use eframe::egui::{Color32, CursorIcon, Painter, Pos2, Shape, Stroke};

use super::{draw_handle, Btn, OverlayCtx, Pos, Tool, ToolCtx};
use crate::canvas::{Canvas, IRect, Rgba};
use crate::raster::polygon::polygon_mask;
use crate::raster::transform::Img;

const SEL_BLUE: Color32 = Color32::from_rgb(0, 120, 215);

/// Herkunft einer angehobenen Auswahl (wird mit Color 2 gefüllt).
#[derive(Clone)]
struct Hole {
    rect: IRect,
    mask: Option<Vec<bool>>,
}

struct Float {
    img: Img,
    x: i32,
    y: i32,
    /// Angezeigte Größe (Strecken über Anfasser)
    dw: u32,
    dh: u32,
    hole: Option<Hole>,
}

impl Float {
    fn display_img(&self) -> Img {
        self.img.scale_nearest(self.dw, self.dh)
    }

    fn rect(&self) -> (i32, i32, i32, i32) {
        (self.x, self.y, self.x + self.dw as i32 - 1, self.y + self.dh as i32 - 1)
    }
}

#[derive(Clone, PartialEq)]
enum State {
    Idle,
    DrawRect { a: Pos, b: Pos },
    DrawFree { pts: Vec<Pos> },
    Floating,
    Moving { grab: Pos },
    Resizing { handle: usize },
}

pub struct SelectTool {
    freeform: bool,
    state: State,
    float: Option<Float>,
    /// (Color 2, transparent) beim letzten Zeichnen – für `refresh`
    key: Option<(Rgba, bool)>,
}

impl SelectTool {
    pub fn new(freeform: bool) -> Self {
        Self { freeform, state: State::Idle, float: None, key: None }
    }

    // ---------- Zeichnen ----------

    fn render(&mut self, ctx: &mut ToolCtx) {
        ctx.revert();
        let bg = ctx.colors.color2;
        let transparent = ctx.settings.transparent_selection;
        self.key = Some((bg, transparent));
        let Some(f) = &self.float else { return };
        if let Some(h) = &f.hole {
            fill_masked(ctx.canvas, h.rect, h.mask.as_deref(), bg);
        }
        let img = f.display_img();
        blit(ctx.canvas, &img, f.x, f.y, |c| transparent && c == bg);
    }

    /// Hebt einen Bereich der (bestätigten) Leinwand als schwebende Auswahl an.
    pub fn lift(&mut self, ctx: &mut ToolCtx, rect: IRect, mask: Option<Vec<bool>>) {
        if mask.as_ref().is_some_and(|m| !m.iter().any(|&b| b)) {
            self.state = State::Idle;
            return;
        }
        let mut img = Img::new(rect.w, rect.h, ctx.canvas.region_rgba(rect));
        img.mask = mask.clone();
        self.float = Some(Float {
            img,
            x: rect.x as i32,
            y: rect.y as i32,
            dw: rect.w,
            dh: rect.h,
            hole: Some(Hole { rect, mask }),
        });
        self.state = State::Floating;
        self.render(ctx);
    }

    // ---------- Schnittstelle für die App (Zwischenablage, Bild-Menü) ----------

    pub fn has_selection(&self) -> bool {
        self.float.is_some()
    }

    /// Inhalt der Auswahl; Pixel außerhalb einer Freiform werden zu `bg`.
    pub fn image(&self, bg: Rgba) -> Option<Img> {
        self.float.as_ref().map(|f| f.display_img().flatten(bg))
    }

    /// Auswahl-Maske in Leinwand-Koordinaten (für „Auswahl umkehren“).
    pub fn canvas_mask(&self, cw: u32, ch: u32) -> Option<Vec<bool>> {
        let f = self.float.as_ref()?;
        let img = f.display_img();
        let mut m = vec![false; (cw * ch) as usize];
        for y in 0..img.h {
            for x in 0..img.w {
                let (cx, cy) = (f.x + x as i32, f.y + y as i32);
                if cx >= 0 && cy >= 0 && (cx as u32) < cw && (cy as u32) < ch && img.masked(x, y) {
                    m[(cy as u32 * cw + cx as u32) as usize] = true;
                }
            }
        }
        Some(m)
    }

    /// Eingefügtes Bild als schwebende Auswahl (ohne Loch).
    pub fn set_float(&mut self, ctx: &mut ToolCtx, img: Img, x: i32, y: i32) {
        self.float = Some(Float { dw: img.w, dh: img.h, img, x, y, hole: None });
        self.state = State::Floating;
        self.render(ctx);
    }

    /// Drehen/Spiegeln/Skalieren/Verzerren der Auswahl.
    pub fn transform(&mut self, ctx: &mut ToolCtx, f: impl FnOnce(&Img) -> Img) {
        let Some(fl) = &mut self.float else { return };
        let img = f(&fl.display_img());
        fl.dw = img.w;
        fl.dh = img.h;
        fl.img = img;
        self.render(ctx);
    }

    /// Auswahl löschen: Loch bleibt, Inhalt verschwindet.
    pub fn delete(&mut self, ctx: &mut ToolCtx) {
        if let Some(f) = &mut self.float {
            f.img = Img::new(1, 1, vec![0; 4]);
            f.img.mask = Some(vec![false]);
            f.dw = 1;
            f.dh = 1;
            self.render(ctx);
        }
        self.float = None;
        self.state = State::Idle;
    }

    // ---------- Anfasser ----------

    fn handles(&self) -> Vec<(f32, f32)> {
        let Some(f) = &self.float else { return vec![] };
        let (l, t) = (f.x as f32, f.y as f32);
        let (r, b) = (l + f.dw as f32, t + f.dh as f32);
        let (mx, my) = ((l + r) / 2.0, (t + b) / 2.0);
        vec![(l, t), (mx, t), (r, t), (r, my), (r, b), (mx, b), (l, b), (l, my)]
    }

    /// Kleine Formen/Auswahlen: Radius begrenzen, damit man sie noch verschieben kann.
    fn hit_handle(&self, p: Pos, radius: f32) -> Option<usize> {
        let Some(f) = &self.float else { return None };
        let radius = radius.min((f.dw.min(f.dh) as f32 / 4.0).max(1.0));
        let (px, py) = (p.x as f32 + 0.5, p.y as f32 + 0.5);
        self.handles()
            .iter()
            .position(|&(hx, hy)| (hx - px).abs() <= radius && (hy - py).abs() <= radius)
    }

    fn inside(&self, p: Pos) -> bool {
        self.float.as_ref().is_some_and(|f| {
            let (l, t, r, b) = f.rect();
            p.x >= l && p.x <= r && p.y >= t && p.y <= b
        })
    }

    fn floating(&self) -> bool {
        matches!(self.state, State::Floating | State::Moving { .. } | State::Resizing { .. })
    }
}

/// Füllt die Pixel eines Rechtecks (optional nur innerhalb der Maske).
fn fill_masked(canvas: &mut Canvas, r: IRect, mask: Option<&[bool]>, c: Rgba) {
    for y in 0..r.h {
        for x in 0..r.w {
            if mask.is_none_or(|m| m[(y * r.w + x) as usize]) {
                canvas.put_raw(r.x + x, r.y + y, c);
            }
        }
    }
    canvas.mark_dirty(r);
}

/// Kopiert ein Bild an (x,y); maskierte bzw. `skip`-Pixel bleiben unverändert.
fn blit(canvas: &mut Canvas, img: &Img, x: i32, y: i32, skip: impl Fn(Rgba) -> bool) {
    let Some(clip) = canvas.clip_rect(x, y, img.w as i32, img.h as i32) else { return };
    for cy in clip.y..clip.y + clip.h {
        for cx in clip.x..clip.x + clip.w {
            let (sx, sy) = ((cx as i32 - x) as u32, (cy as i32 - y) as u32);
            if !img.masked(sx, sy) {
                continue;
            }
            let c = img.get(sx, sy);
            if !skip(c) {
                canvas.put_raw(cx, cy, c);
            }
        }
    }
    canvas.mark_dirty(clip);
}

fn norm(a: Pos, b: Pos) -> (i32, i32, i32, i32) {
    (a.x.min(b.x), a.y.min(b.y), a.x.max(b.x), a.y.max(b.y))
}

impl Tool for SelectTool {
    fn on_press(&mut self, ctx: &mut ToolCtx, pos: Pos, _btn: Btn) {
        if self.floating() {
            if let Some(h) = self.hit_handle(pos, ctx.grab_radius()) {
                self.state = State::Resizing { handle: h };
                return;
            }
            if self.inside(pos) {
                self.state = State::Moving { grab: pos };
                return;
            }
            // Klick daneben: Auswahl fixieren
            ctx.commit();
            self.float = None;
        }
        self.state = if self.freeform { State::DrawFree { pts: vec![pos] } } else { State::DrawRect { a: pos, b: pos } };
    }

    fn on_drag(&mut self, ctx: &mut ToolCtx, pos: Pos) {
        match &mut self.state {
            State::DrawRect { b, .. } => *b = pos,
            State::DrawFree { pts } => {
                if pts.last() != Some(&pos) {
                    pts.push(pos);
                }
            }
            State::Moving { grab } => {
                let (dx, dy) = (pos.x - grab.x, pos.y - grab.y);
                *grab = pos;
                if let Some(f) = &mut self.float {
                    f.x += dx;
                    f.y += dy;
                }
                self.render(ctx);
            }
            State::Resizing { handle } => {
                let h = *handle;
                if let Some(f) = &mut self.float {
                    let (mut l, mut t, mut r, mut b) = f.rect();
                    if matches!(h, 0 | 6 | 7) {
                        l = pos.x.min(r);
                    }
                    if matches!(h, 2..=4) {
                        r = pos.x.max(l);
                    }
                    if matches!(h, 0..=2) {
                        t = pos.y.min(b);
                    }
                    if matches!(h, 4..=6) {
                        b = pos.y.max(t);
                    }
                    f.x = l;
                    f.y = t;
                    f.dw = (r - l + 1) as u32;
                    f.dh = (b - t + 1) as u32;
                }
                self.render(ctx);
            }
            State::Idle | State::Floating => {}
        }
    }

    fn on_release(&mut self, ctx: &mut ToolCtx, pos: Pos) {
        self.on_drag(ctx, pos);
        match std::mem::replace(&mut self.state, State::Idle) {
            State::DrawRect { a, b } => {
                if a == b {
                    return; // nur geklickt → keine Auswahl
                }
                let (l, t, r, b) = norm(a, b);
                if let Some(rect) = ctx.canvas.clip_rect(l, t, r - l + 1, b - t + 1) {
                    self.lift(ctx, rect, None);
                }
            }
            State::DrawFree { pts } => {
                if pts.len() < 3 {
                    return;
                }
                let (mut l, mut t, mut r, mut b) = (i32::MAX, i32::MAX, i32::MIN, i32::MIN);
                for p in &pts {
                    l = l.min(p.x);
                    t = t.min(p.y);
                    r = r.max(p.x);
                    b = b.max(p.y);
                }
                let Some(rect) = ctx.canvas.clip_rect(l, t, r - l + 1, b - t + 1) else { return };
                let path: Vec<(f32, f32)> = pts.iter().map(|p| (p.x as f32, p.y as f32)).collect();
                let mask = polygon_mask(&path, rect.x as i32, rect.y as i32, rect.w, rect.h);
                self.lift(ctx, rect, Some(mask));
            }
            State::Moving { .. } | State::Resizing { .. } | State::Floating => self.state = State::Floating,
            State::Idle => {}
        }
    }

    fn refresh(&mut self, ctx: &mut ToolCtx) {
        if self.float.is_some() && self.key != Some((ctx.colors.color2, ctx.settings.transparent_selection)) {
            self.render(ctx);
        }
    }

    fn finish(&mut self, _ctx: &mut ToolCtx) {
        self.state = State::Idle;
        self.float = None;
    }

    fn is_busy(&self) -> bool {
        self.float.is_some() || !matches!(self.state, State::Idle)
    }

    fn status_size(&self) -> Option<(u32, u32)> {
        match &self.state {
            State::DrawRect { a, b } => {
                let (l, t, r, b) = norm(*a, *b);
                Some(((r - l + 1) as u32, (b - t + 1) as u32))
            }
            _ => self.float.as_ref().map(|f| (f.dw, f.dh)),
        }
    }

    fn draw_overlay(&self, painter: &Painter, ov: &OverlayCtx) {
        let v = ov.view;
        let dashed = |r: eframe::egui::Rect| {
            let pts = [r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom(), r.left_top()];
            painter.extend(Shape::dashed_line(&pts, Stroke::new(1.0_f32, SEL_BLUE), 4.0, 3.0));
        };
        match &self.state {
            State::DrawRect { a, b } => {
                let (l, t, r, b) = norm(*a, *b);
                dashed(v.pixel_rect(l, t, r - l + 1, b - t + 1));
            }
            State::DrawFree { pts } => {
                let line: Vec<Pos2> = pts.iter().map(|p| v.to_screen(p.x as f32 + 0.5, p.y as f32 + 0.5)).collect();
                painter.add(Shape::line(line, Stroke::new(1.0_f32, SEL_BLUE)));
            }
            _ => {
                if let Some(f) = &self.float {
                    dashed(v.pixel_rect(f.x, f.y, f.dw as i32, f.dh as i32));
                    for (x, y) in self.handles() {
                        draw_handle(painter, v.to_screen(x, y));
                    }
                }
            }
        }
    }

    fn cursor(&self, hover: Option<Pos>, zoom: f32) -> CursorIcon {
        let Some(p) = hover.filter(|_| self.floating()) else { return CursorIcon::Crosshair };
        if let Some(h) = self.hit_handle(p, (5.0 / zoom).max(1.0)) {
            return match h {
                0 | 4 => CursorIcon::ResizeNwSe,
                2 | 6 => CursorIcon::ResizeNeSw,
                1 | 5 => CursorIcon::ResizeVertical,
                _ => CursorIcon::ResizeHorizontal,
            };
        }
        if self.inside(p) {
            return CursorIcon::Move;
        }
        CursorIcon::Crosshair
    }

    fn as_select(&mut self) -> Option<&mut SelectTool> {
        Some(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::canvas::WHITE;
    use crate::history::History;
    use crate::tools::{Colors, ToolSettings};

    const RED: Rgba = [255, 0, 0, 255];

    fn with_ctx<R>(c: &mut Canvas, h: &mut History, f: impl FnOnce(&mut ToolCtx) -> R) -> R {
        let mut colors = Colors { color1: [0, 0, 0, 255], color2: WHITE };
        let settings = ToolSettings::default();
        let mut ctx = ToolCtx {
            canvas: c,
            history: h,
            colors: &mut colors,
            settings: &settings,
            zoom: 1.0,
            shift: false,
            double_click: false,
            dt: 0.0,
            zoom_request: None,
            back_to_previous_tool: false,
        };
        f(&mut ctx)
    }

    #[test]
    fn move_selection_leaves_hole() {
        let mut c = Canvas::new(20, 20, WHITE);
        c.fill_rect(2, 2, 4, 4, RED);
        let mut h = History::new(&mut c);
        let mut t = SelectTool::new(false);
        with_ctx(&mut c, &mut h, |ctx| {
            t.on_press(ctx, Pos { x: 2, y: 2 }, Btn::Primary);
            t.on_release(ctx, Pos { x: 5, y: 5 });
            assert!(t.has_selection());
            t.on_press(ctx, Pos { x: 3, y: 3 }, Btn::Primary);
            t.on_release(ctx, Pos { x: 13, y: 3 });
        });
        assert_eq!(c.get_pixel(3, 3), Some(WHITE)); // Loch
        assert_eq!(c.get_pixel(13, 3), Some(RED)); // verschoben
        // Undo nach Commit stellt alles wieder her
        with_ctx(&mut c, &mut h, |ctx| ctx.commit());
        h.undo(&mut c);
        assert_eq!(c.get_pixel(3, 3), Some(RED));
        assert_eq!(c.get_pixel(13, 3), Some(WHITE));
    }

    #[test]
    fn select_without_move_changes_nothing() {
        let mut c = Canvas::new(10, 10, WHITE);
        c.fill_rect(1, 1, 3, 3, RED);
        let mut h = History::new(&mut c);
        let mut t = SelectTool::new(false);
        with_ctx(&mut c, &mut h, |ctx| {
            t.on_press(ctx, Pos { x: 0, y: 0 }, Btn::Primary);
            t.on_release(ctx, Pos { x: 5, y: 5 });
            assert!(!ctx.history.commit(ctx.canvas));
        });
    }
}
