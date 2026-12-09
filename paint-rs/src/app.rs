//! Globaler App-State und Haupt-Layout.

use eframe::egui::{self, Color32, CursorIcon, Pos2, Rect, Sense, Stroke, Vec2};

use crate::canvas::{Canvas, Dirty, WHITE};
use crate::tools::{self, Btn, CanvasView, Colors, OverlayCtx, Pos, Tool, ToolCtx, ToolKind, ToolSettings};
use crate::ui;
use crate::ui::palette::PaletteUi;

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

    // Werkzeuge & Farben
    pub colors: Colors,
    pub palette: PaletteUi,
    pub settings: ToolSettings,
    pub tool_kind: ToolKind,
    prev_tool: ToolKind,
    tool: Box<dyn Tool>,
    /// Maustaste, mit der gerade auf der Leinwand gezeichnet wird.
    active_btn: Option<Btn>,
    last_tool_pos: Pos,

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
            colors: Colors { color1: [0, 0, 0, 255], color2: WHITE },
            palette: PaletteUi::default(),
            settings: ToolSettings::default(),
            tool_kind: ToolKind::Pencil,
            prev_tool: ToolKind::Pencil,
            tool: tools::make_tool(ToolKind::Pencil),
            active_btn: None,
            last_tool_pos: Pos { x: 0, y: 0 },
            resize_preview: None,
            drawn_zoom: 1.0,
            last_offset: Vec2::ZERO,
            last_viewport: Rect::NOTHING,
            pending_scroll: None,
        }
    }

    // ---------- Werkzeuge ----------

    pub fn select_tool(&mut self, kind: ToolKind) {
        if kind == self.tool_kind {
            return;
        }
        if kind == ToolKind::Picker {
            self.prev_tool = self.tool_kind;
        }
        self.tool_kind = kind;
        self.tool = tools::make_tool(kind);
        self.active_btn = None;
    }

    /// Führt ein Tool-Ereignis mit frisch gebautem `ToolCtx` aus.
    fn run_tool(&mut self, f: impl FnOnce(&mut dyn Tool, &mut ToolCtx)) {
        let mut ctx = ToolCtx {
            canvas: &mut self.canvas,
            colors: &mut self.colors,
            settings: &self.settings,
            back_to_previous_tool: false,
        };
        f(self.tool.as_mut(), &mut ctx);
        if ctx.back_to_previous_tool {
            self.select_tool(self.prev_tool);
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

        let mut area = egui::ScrollArea::both().auto_shrink([false, false]).drag_to_scroll(false);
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

        // Leinwand-Interaktion
        let resp = ui.interact(canvas_rect, ui.id().with("canvas"), Sense::click_and_drag());
        let to_img = |p: Pos2| {
            let v = (p - canvas_rect.min) / zoom;
            Pos { x: v.x.floor() as i32, y: v.y.floor() as i32 }
        };
        let hover = resp.hover_pos().map(to_img);
        self.cursor_pos = hover.map(|p| (p.x, p.y));
        if resp.hovered() || self.active_btn.is_some() {
            ui.ctx().set_cursor_icon(self.tool.cursor());
        }
        self.handle_tool_input(ui, &resp, to_img);

        // Tool-Overlay (z. B. Radierer-Quadrat), auf die Leinwand beschnitten
        let overlay_painter = ui.painter_at(canvas_rect.intersect(ui.clip_rect()));
        let ov = OverlayCtx {
            view: CanvasView { rect: canvas_rect, zoom },
            hover,
            settings: &self.settings,
            colors: &self.colors,
        };
        self.tool.draw_overlay(&overlay_painter, &ov);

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

impl PaintApp {
    /// Übersetzt Maus-Ereignisse in on_press / on_drag / on_release.
    fn handle_tool_input(&mut self, ui: &egui::Ui, resp: &egui::Response, to_img: impl Fn(Pos2) -> Pos) {
        let (latest, p_pressed, s_pressed, p_down, s_down) = ui.input(|i| {
            (
                i.pointer.latest_pos(),
                i.pointer.primary_pressed(),
                i.pointer.secondary_pressed(),
                i.pointer.primary_down(),
                i.pointer.secondary_down(),
            )
        });

        match self.active_btn {
            None => {
                if !resp.hovered() || self.resize_preview.is_some() {
                    return;
                }
                let btn = if p_pressed {
                    Btn::Primary
                } else if s_pressed {
                    Btn::Secondary
                } else {
                    return;
                };
                let Some(p) = latest else { return };
                let pos = to_img(p);
                self.active_btn = Some(btn);
                self.last_tool_pos = pos;
                self.run_tool(|t, c| t.on_press(c, pos, btn));
            }
            Some(btn) => {
                let down = match btn {
                    Btn::Primary => p_down,
                    Btn::Secondary => s_down,
                };
                let pos = latest.map(&to_img).unwrap_or(self.last_tool_pos);
                if down {
                    if pos != self.last_tool_pos {
                        self.last_tool_pos = pos;
                        self.run_tool(|t, c| t.on_drag(c, pos));
                    }
                } else {
                    self.active_btn = None;
                    self.run_tool(|t, c| t.on_release(c, pos));
                }
            }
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
        ui::palette::edit_colors_window(ctx, &mut self.colors, &mut self.palette);

        // Änderungen aus diesem Frame sofort hochladen (nur Dirty Rect)
        self.sync_texture(ctx);
    }
}
