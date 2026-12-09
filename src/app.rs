//! Globaler App-State und Haupt-Layout.

use eframe::egui::{self, Color32, CursorIcon, Pos2, Rect, Sense, Stroke, Vec2};

use crate::canvas::{Canvas, Dirty, WHITE};
use crate::ui;

pub const MIN_ZOOM: f32 = 0.125;
pub const MAX_ZOOM: f32 = 8.0;
/// Zoomstufen wie im Original (für +/−, Strg+Bild↑/↓).
const ZOOM_LEVELS: &[f32] = &[0.125, 0.25, 0.5, 0.75, 1.0, 1.5, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0];

/// Abstand der Leinwand zum Rand der Arbeitsfläche (in Punkten).
const CANVAS_MARGIN: f32 = 5.0;
const HANDLE_SIZE: f32 = 7.0;

pub const WORKSPACE_BG: Color32 = Color32::from_rgb(201, 211, 226);

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum RibbonTab {
    Home,
    View,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Handle {
    Right,
    Bottom,
    Corner,
}

pub struct PaintApp {
    pub canvas: Canvas,
    texture: Option<egui::TextureHandle>,

    pub zoom: f32,
    pub cursor_pos: Option<(i32, i32)>,
    pub show_statusbar: bool,
    pub ribbon_tab: RibbonTab,

    /// Neue Leinwandgröße während des Ziehens an einem Anfasser.
    pub resize_preview: Option<(u32, u32)>,

    // Für Zoom um den Mauszeiger herum: Zustand der ScrollArea im letzten Frame.
    drawn_zoom: f32,
    last_offset: Vec2,
    last_viewport: Rect,
    pending_scroll: Option<Vec2>,
}

impl PaintApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        cc.egui_ctx.set_theme(egui::ThemePreference::Light);
        // Strg+/Strg− zoomen die Leinwand, nicht die ganze Oberfläche.
        cc.egui_ctx.options_mut(|o| o.zoom_with_keyboard = false);

        Self {
            canvas: Canvas::new(512, 342, WHITE),
            texture: None,
            zoom: 1.0,
            cursor_pos: None,
            show_statusbar: true,
            ribbon_tab: RibbonTab::Home,
            resize_preview: None,
            drawn_zoom: 1.0,
            last_offset: Vec2::ZERO,
            last_viewport: Rect::NOTHING,
            pending_scroll: None,
        }
    }

    // ---------- Zoom ----------

    pub fn set_zoom(&mut self, z: f32) {
        self.zoom = z.clamp(MIN_ZOOM, MAX_ZOOM);
    }

    pub fn zoom_in(&mut self) {
        let z = ZOOM_LEVELS.iter().copied().find(|&l| l > self.zoom + 1e-3).unwrap_or(MAX_ZOOM);
        self.set_zoom(z);
    }

    pub fn zoom_out(&mut self) {
        let z = ZOOM_LEVELS.iter().rev().copied().find(|&l| l < self.zoom - 1e-3).unwrap_or(MIN_ZOOM);
        self.set_zoom(z);
    }

    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        let (zin, zout, zoom_delta) = ctx.input(|i| {
            let cmd = i.modifiers.command;
            (
                cmd && (i.key_pressed(egui::Key::PageUp) || i.key_pressed(egui::Key::Plus) || i.key_pressed(egui::Key::Equals)),
                cmd && (i.key_pressed(egui::Key::PageDown) || i.key_pressed(egui::Key::Minus)),
                i.zoom_delta(), // Strg + Mausrad / Pinch
            )
        });
        if zin {
            self.zoom_in();
        }
        if zout {
            self.zoom_out();
        }
        if zoom_delta != 1.0 {
            self.set_zoom(self.zoom * zoom_delta);
        }
    }

    // ---------- Textur ----------

    /// Lädt nur den geänderten Bereich der Leinwand in die GPU-Textur hoch.
    fn sync_texture(&mut self, ctx: &egui::Context) {
        let opts = egui::TextureOptions::NEAREST;
        let dirty = self.canvas.take_dirty();
        let size = [self.canvas.width() as usize, self.canvas.height() as usize];

        if self.texture.is_none() || dirty == Dirty::Full {
            let img = egui::ColorImage::from_rgba_unmultiplied(size, self.canvas.pixels());
            match &mut self.texture {
                Some(t) => t.set(img, opts),
                None => self.texture = Some(ctx.load_texture("canvas", img, opts)),
            }
        } else if let (Some(tex), Dirty::Rect(r)) = (&mut self.texture, dirty) {
            let bytes = self.canvas.region_rgba(r);
            let img = egui::ColorImage::from_rgba_unmultiplied([r.w as usize, r.h as usize], &bytes);
            tex.set_partial([r.x as usize, r.y as usize], img, opts);
        }
    }

    // ---------- Arbeitsfläche ----------

    fn canvas_view(&mut self, ui: &mut egui::Ui) {
        // Bei Zoomänderung den Scroll-Offset so anpassen, dass der Punkt unter
        // dem Mauszeiger (bzw. die Mitte) an derselben Stelle bleibt.
        if self.zoom != self.drawn_zoom && self.last_viewport.is_positive() {
            let anchor = ui
                .ctx()
                .pointer_hover_pos()
                .filter(|p| self.last_viewport.contains(*p))
                .unwrap_or(self.last_viewport.center());
            let in_view = anchor - self.last_viewport.min;
            let img = (in_view + self.last_offset - Vec2::splat(CANVAS_MARGIN)) / self.drawn_zoom;
            let new_off = img * self.zoom + Vec2::splat(CANVAS_MARGIN) - in_view;
            self.pending_scroll = Some(new_off.max(Vec2::ZERO));
        }
        self.drawn_zoom = self.zoom;

        let mut area = egui::ScrollArea::both().auto_shrink([false, false]);
        if let Some(off) = self.pending_scroll.take() {
            area = area.scroll_offset(off);
        }
        let out = area.show(ui, |ui| self.canvas_contents(ui));
        self.last_offset = out.state.offset;
        self.last_viewport = out.inner_rect;
    }

    fn canvas_contents(&mut self, ui: &mut egui::Ui) {
        let zoom = self.zoom;
        let img_size = Vec2::new(self.canvas.width() as f32, self.canvas.height() as f32);
        let size = img_size * zoom;
        let preview = self
            .resize_preview
            .map(|(w, h)| Vec2::new(w as f32, h as f32) * zoom)
            .unwrap_or(size);

        let alloc = size.max(preview) + Vec2::splat(CANVAS_MARGIN * 2.0 + HANDLE_SIZE + 20.0);
        let (area, _) = ui.allocate_exact_size(alloc, Sense::hover());
        let canvas_rect = Rect::from_min_size(area.min + Vec2::splat(CANVAS_MARGIN), size);
        let painter = ui.painter_at(ui.clip_rect());

        // Schatten + Bild
        painter.rect_filled(canvas_rect.translate(Vec2::splat(2.0)), 0.0, Color32::from_black_alpha(40));
        if let Some(tex) = &self.texture {
            let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
            painter.image(tex.id(), canvas_rect, uv, Color32::WHITE);
        }

        // Leinwand-Interaktion (Tools kommen in Meilenstein 2)
        let resp = ui.interact(canvas_rect, ui.id().with("canvas"), Sense::click_and_drag());
        self.cursor_pos = resp.hover_pos().map(|p| {
            let v = (p - canvas_rect.min) / zoom;
            (v.x.floor() as i32, v.y.floor() as i32)
        });
        if resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::Crosshair);
        }

        // Anfasser zum Ändern der Leinwandgröße
        let hs = HANDLE_SIZE;
        for handle in [Handle::Right, Handle::Bottom, Handle::Corner] {
            let center = match handle {
                Handle::Right => Pos2::new(canvas_rect.max.x + hs / 2.0, canvas_rect.center().y),
                Handle::Bottom => Pos2::new(canvas_rect.center().x, canvas_rect.max.y + hs / 2.0),
                Handle::Corner => canvas_rect.max + Vec2::splat(hs / 2.0),
            };
            let r = Rect::from_center_size(center, Vec2::splat(hs));
            let hr = ui.interact(r.expand(2.0), ui.id().with(handle), Sense::drag());
            painter.rect(r, 0.0, Color32::WHITE, Stroke::new(1.0_f32, Color32::from_gray(85)), egui::StrokeKind::Inside);

            let icon = match handle {
                Handle::Right => CursorIcon::ResizeHorizontal,
                Handle::Bottom => CursorIcon::ResizeVertical,
                Handle::Corner => CursorIcon::ResizeNwSe,
            };
            if hr.hovered() || hr.dragged() {
                ui.ctx().set_cursor_icon(icon);
            }
            if hr.dragged() {
                if let Some(p) = hr.interact_pointer_pos() {
                    let v = ((p - canvas_rect.min) / zoom).round();
                    let (cw, ch) = (self.canvas.width(), self.canvas.height());
                    let nw = v.x.max(1.0) as u32;
                    let nh = v.y.max(1.0) as u32;
                    self.resize_preview = Some(match handle {
                        Handle::Right => (nw, ch),
                        Handle::Bottom => (cw, nh),
                        Handle::Corner => (nw, nh),
                    });
                }
            }
            if hr.drag_stopped() {
                if let Some((w, h)) = self.resize_preview.take() {
                    self.canvas.resize_canvas(w, h, WHITE);
                }
            }
        }

        // Gestrichelter Rahmen der neuen Größe
        if let Some((w, h)) = self.resize_preview {
            let r = Rect::from_min_size(canvas_rect.min, Vec2::new(w as f32, h as f32) * zoom);
            let pts = [r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom(), r.left_top()];
            painter.extend(egui::Shape::dashed_line(&pts, Stroke::new(1.0_f32, Color32::BLACK), 3.0, 3.0));
        }
    }
}

impl eframe::App for PaintApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.handle_shortcuts(ctx);
        self.sync_texture(ctx);

        ui::ribbon::show(self, ctx);
        if self.show_statusbar {
            ui::statusbar::show(self, ctx);
        }
        egui::CentralPanel::default()
            .frame(egui::Frame::default().fill(WORKSPACE_BG))
            .show(ctx, |ui| self.canvas_view(ui));
    }
}
