//! Globaler App-State und Haupt-Layout.

use std::path::PathBuf;

use eframe::egui::{self, Color32, CursorIcon, Pos2, Rect, Sense, Stroke, Vec2};

use crate::canvas::{Canvas, Dirty, WHITE};
use crate::history::History;
use crate::io;
use crate::tools::{self, Btn, BrushKind, CanvasView, Colors, OverlayCtx, Pos, ShapeKind, Tool, ToolCtx, ToolKind, ToolSettings};
use crate::ui;
use crate::raster::transform::Img;
use crate::ui::dialogs::{PropsDlg, ResizeDlg};
use crate::ui::palette::PaletteUi;

mod image_ops;
mod view;
pub use image_ops::RotOp;

pub const MIN_ZOOM: f32 = 0.125;
pub const MAX_ZOOM: f32 = 8.0;
/// Zoomstufen wie im Original (für +/−, Strg+Bild↑/↓).
const ZOOM_LEVELS: &[f32] = &[0.125, 0.25, 0.5, 0.75, 1.0, 1.5, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0];

/// Nächste Zoomstufe nach oben (`up`) bzw. unten.
pub fn zoom_step(z: f32, up: bool) -> f32 {
    if up {
        ZOOM_LEVELS.iter().copied().find(|&l| l > z + 1e-3).unwrap_or(MAX_ZOOM)
    } else {
        ZOOM_LEVELS.iter().rev().copied().find(|&l| l < z - 1e-3).unwrap_or(MIN_ZOOM)
    }
}

/// Abstand der Leinwand zum Rand der Arbeitsfläche (in Punkten).
const CANVAS_MARGIN: f32 = 5.0;
const HANDLE_SIZE: f32 = 7.0;

pub const WORKSPACE_BG: Color32 = Color32::from_rgb(201, 211, 226);

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum RibbonTab {
    Home,
    View,
    /// Kontext-Tab, nur sichtbar solange das Text-Tool aktiv ist
    Text,
}

/// Befehle aus Menü, Schnellzugriff und Tastenkürzeln. Werden erst am Frame-Ende ausgeführt,
/// weil die Datei-Dialoge blockieren.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cmd {
    New,
    Open,
    Save,
    /// Index in `io::SAVE_FORMATS`, None = alle Formate anbieten
    SaveAs(Option<usize>),
    Exit,
    Undo,
    Redo,
    Cut,
    Copy,
    Paste,
    PasteFrom,
    SelectAll,
    InvertSelection,
    DeleteSelection,
    /// true = Freiform
    SelectMode(bool),
    Crop,
    Rotate(RotOp),
    ResizeDialog,
    Properties,
    Help,
}

/// Aktion, die auf die Antwort von „Änderungen speichern?“ wartet.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PendingAction {
    New,
    Open,
    /// Per Drag & Drop abgelegte Datei
    OpenPath(PathBuf),
    Exit,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Handle {
    Right,
    Bottom,
    Corner,
}

pub struct PaintApp {
    pub canvas: Canvas,
    pub history: History,
    texture: Option<egui::TextureHandle>,

    pub zoom: f32,
    pub cursor_pos: Option<(i32, i32)>,
    pub show_statusbar: bool,
    pub show_rulers: bool,
    pub show_grid: bool,
    pub show_thumbnail: bool,
    /// „Full screen“: nur das Bild, beliebiger Klick/Taste beendet
    pub fullscreen: bool,
    fullscreen_just_entered: bool,
    /// Lupe: dieser Bildpunkt soll nach dem Zoomen in der Mitte stehen
    zoom_center: Option<Pos2>,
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
    shift: bool,
    double_click: bool,
    dt: f32,
    /// Fläche der Leinwand inkl. Rand (für Klicks neben eine schwebende Form)
    last_area: Rect,
    /// Größe der aktuellen Form/Auswahl für die Statusleiste
    pub selection_size: Option<(u32, u32)>,

    // Datei
    pub path: Option<PathBuf>,
    saved_revision: u64,
    pub pending_cmd: Option<Cmd>,
    pub confirm: Option<PendingAction>,
    pub error: Option<String>,
    pub resize_dlg: Option<ResizeDlg>,
    pub props_dlg: Option<PropsDlg>,
    pub show_help: bool,

    // Zwischenablage (System + interne Kopie als Rückfall)
    clipboard: Option<arboard::Clipboard>,
    clip_internal: Option<Img>,
    /// Strg+V-Erkennung, siehe `handle_shortcuts`
    v_press_seen: bool,
    paste_handled: bool,
    allow_close: bool,
    last_title: String,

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
        // Optik wie Windows 10: hellblaue Hover-/Auswahlfarben
        cc.egui_ctx.all_styles_mut(|s| {
            let v = &mut s.visuals;
            v.selection.bg_fill = ui::ribbon::SEL_BG;
            v.selection.stroke = Stroke::new(1.0_f32, Color32::from_rgb(0, 84, 153));
            v.widgets.hovered.weak_bg_fill = ui::ribbon::HOVER_BG;
            v.widgets.hovered.bg_fill = ui::ribbon::HOVER_BG;
            v.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, ui::ribbon::HOVER_LINE);
            v.widgets.active.weak_bg_fill = ui::ribbon::SEL_BG;
            v.widgets.active.bg_stroke = Stroke::new(1.0_f32, ui::ribbon::SEL_LINE);
            v.window_fill = Color32::from_rgb(250, 250, 250);
            s.spacing.button_padding = Vec2::new(6.0, 3.0);
        });

        let mut canvas = Canvas::new(512, 342, WHITE);
        let history = History::new(&mut canvas);
        let mut app = Self {
            canvas,
            history,
            texture: None,
            zoom: 1.0,
            cursor_pos: None,
            show_statusbar: true,
            show_rulers: false,
            show_grid: false,
            show_thumbnail: false,
            fullscreen: false,
            fullscreen_just_entered: false,
            zoom_center: None,
            ribbon_tab: RibbonTab::Home,
            colors: Colors { color1: [0, 0, 0, 255], color2: WHITE },
            palette: PaletteUi::default(),
            settings: ToolSettings::default(),
            tool_kind: ToolKind::Pencil,
            prev_tool: ToolKind::Pencil,
            tool: tools::make_tool(ToolKind::Pencil, &ToolSettings::default()),
            active_btn: None,
            last_tool_pos: Pos { x: 0, y: 0 },
            shift: false,
            double_click: false,
            dt: 0.0,
            last_area: Rect::NOTHING,
            selection_size: None,
            resize_preview: None,
            drawn_zoom: 1.0,
            last_offset: Vec2::ZERO,
            last_viewport: Rect::NOTHING,
            pending_scroll: None,
            path: None,
            saved_revision: 0,
            pending_cmd: None,
            confirm: None,
            error: None,
            resize_dlg: None,
            props_dlg: None,
            show_help: false,
            clipboard: None,
            clip_internal: None,
            v_press_seen: false,
            paste_handled: false,
            allow_close: false,
            last_title: String::new(),
        };
        // `paint-rs bild.png` öffnet direkt eine Datei
        if let Some(arg) = std::env::args_os().nth(1) {
            app.open_path(PathBuf::from(arg));
        }
        app
    }

    // ---------- Datei ----------

    pub fn is_modified(&self) -> bool {
        self.canvas.revision() != self.saved_revision
    }

    pub fn file_name(&self) -> String {
        io::display_name(self.path.as_deref())
    }

    fn set_document(&mut self, canvas: Canvas, path: Option<PathBuf>) {
        self.canvas = canvas;
        self.history.reset(&mut self.canvas);
        self.saved_revision = self.canvas.revision();
        self.path = path;
        self.active_btn = None;
        self.resize_preview = None;
        self.tool = tools::make_tool(self.tool_kind, &self.settings);
        self.set_zoom(1.0);
    }

    pub fn open_path(&mut self, path: PathBuf) {
        match io::load(&path) {
            Ok(c) => self.set_document(c, Some(path)),
            Err(e) => self.error = Some(e),
        }
    }

    /// Speichern; ohne Pfad wird „Speichern unter“ gefragt. true = gespeichert.
    fn save(&mut self) -> bool {
        match self.path.clone() {
            Some(p) => self.save_to(p),
            None => self.save_as(None),
        }
    }

    fn save_as(&mut self, format: Option<usize>) -> bool {
        match io::pick_save(self.path.as_deref(), format) {
            Some(p) => self.save_to(p),
            None => false,
        }
    }

    fn save_to(&mut self, path: PathBuf) -> bool {
        match io::save(&self.canvas, &path) {
            Ok(()) => {
                self.path = Some(path);
                self.saved_revision = self.canvas.revision();
                true
            }
            Err(e) => {
                self.error = Some(e);
                false
            }
        }
    }

    /// Fragt bei ungespeicherten Änderungen nach, sonst sofort ausführen.
    fn request(&mut self, action: PendingAction) {
        if self.is_modified() {
            self.confirm = Some(action);
        } else {
            self.perform(action);
        }
    }

    pub fn perform(&mut self, action: PendingAction) {
        match action {
            PendingAction::New => self.set_document(Canvas::new(512, 342, WHITE), None),
            PendingAction::Open => {
                if let Some(p) = io::pick_open() {
                    self.open_path(p);
                }
            }
            PendingAction::OpenPath(p) => self.open_path(p),
            PendingAction::Exit => self.allow_close = true,
        }
    }

    /// Antwort auf den „Änderungen speichern?“-Dialog.
    pub fn answer_confirm(&mut self, save: Option<bool>) {
        let Some(action) = self.confirm.take() else { return };
        match save {
            Some(true) => {
                if self.save() {
                    self.perform(action);
                }
            }
            Some(false) => self.perform(action),
            None => {} // Abbrechen
        }
    }

    fn run_cmd(&mut self, cmd: Cmd) {
        if matches!(cmd, Cmd::New | Cmd::Open | Cmd::Save | Cmd::SaveAs(_) | Cmd::Exit) {
            // schwebende Form zuerst fixieren, damit sie mitgespeichert wird
            self.finish_tool();
        }
        match cmd {
            Cmd::New => self.request(PendingAction::New),
            Cmd::Open => self.request(PendingAction::Open),
            Cmd::Save => {
                self.save();
            }
            Cmd::SaveAs(f) => {
                self.save_as(f);
            }
            Cmd::Exit => self.request(PendingAction::Exit),
            Cmd::Undo => self.undo(),
            Cmd::Redo => self.redo(),
            Cmd::Cut => self.cut(),
            Cmd::Copy => {
                self.copy();
            }
            Cmd::Paste => self.paste(),
            Cmd::PasteFrom => self.paste_from(),
            Cmd::SelectAll => self.select_all(),
            Cmd::InvertSelection => self.invert_selection(),
            Cmd::DeleteSelection => self.delete_selection(),
            Cmd::SelectMode(free) => self.set_select_mode(free),
            Cmd::Crop => self.crop(),
            Cmd::Rotate(op) => self.rotate(op),
            Cmd::ResizeDialog => self.open_resize_dialog(),
            Cmd::Properties => self.open_properties(),
            Cmd::Help => self.show_help = true,
        }
    }

    fn handle_window(&mut self, ctx: &egui::Context) {
        // Schließen-Knopf des Fensters abfangen
        if ctx.input(|i| i.viewport().close_requested()) && !self.allow_close {
            self.finish_tool();
            if self.is_modified() {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                self.confirm = Some(PendingAction::Exit);
            }
        }
        if self.allow_close {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }

        // Datei per Drag & Drop öffnen
        let dropped = ctx.input(|i| i.raw.dropped_files.first().and_then(|f| f.path.clone()));
        if let Some(p) = dropped {
            self.finish_tool();
            self.request(PendingAction::OpenPath(p));
        }

        let title = format!("{} - Paint", self.file_name());
        if title != self.last_title {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(title.clone()));
            self.last_title = title;
        }
    }

    // ---------- Werkzeuge ----------

    // ---------- Undo/Redo ----------

    pub fn undo(&mut self) {
        self.cancel_action();
        self.history.undo(&mut self.canvas);
    }

    pub fn redo(&mut self) {
        self.cancel_action();
        self.history.redo(&mut self.canvas);
    }

    /// Bricht einen laufenden Strich / eine schwebende Form ab und verwirft deren Pixel.
    fn cancel_action(&mut self) {
        if self.active_btn.take().is_some() || self.tool.is_busy() {
            self.tool = tools::make_tool(self.tool_kind, &self.settings);
        }
        self.history.revert_uncommitted(&mut self.canvas);
    }

    /// Schwebende Form / offenes Polygon fixieren und als Undo-Schritt speichern.
    pub fn finish_tool(&mut self) {
        if self.tool.is_busy() {
            self.active_btn = None;
            self.run_tool(|t, c| t.finish(c));
        }
        self.history.commit(&mut self.canvas);
    }

    pub fn select_tool(&mut self, kind: ToolKind) {
        if kind == self.tool_kind {
            return;
        }
        self.finish_tool();
        if kind == ToolKind::Picker {
            self.prev_tool = self.tool_kind;
        }
        self.tool_kind = kind;
        self.tool = tools::make_tool(kind, &self.settings);
        self.active_btn = None;

        // Text-Tab ein-/ausblenden wie im Original
        if kind == ToolKind::Text {
            if self.settings.text.family.is_empty() {
                self.settings.text.family = crate::fonts::default_family();
            }
            self.ribbon_tab = RibbonTab::Text;
        } else if self.ribbon_tab == RibbonTab::Text {
            self.ribbon_tab = RibbonTab::Home;
        }
    }

    pub fn select_brush(&mut self, brush: BrushKind) {
        if self.tool_kind == ToolKind::Brush && self.settings.brush == brush {
            return;
        }
        self.finish_tool();
        self.settings.brush = brush;
        self.tool_kind = ToolKind::Brush;
        self.tool = tools::make_tool(ToolKind::Brush, &self.settings);
        self.active_btn = None;
    }

    pub fn select_shape(&mut self, shape: ShapeKind) {
        if self.tool_kind == ToolKind::Shape && self.settings.shape == shape {
            return;
        }
        self.finish_tool();
        self.settings.shape = shape;
        self.tool_kind = ToolKind::Shape;
        self.tool = tools::make_tool(ToolKind::Shape, &self.settings);
        self.active_btn = None;
    }

    /// Führt ein Tool-Ereignis mit frisch gebautem `ToolCtx` aus.
    fn run_tool(&mut self, f: impl FnOnce(&mut dyn Tool, &mut ToolCtx)) {
        let mut ctx = ToolCtx {
            canvas: &mut self.canvas,
            history: &mut self.history,
            colors: &mut self.colors,
            settings: &self.settings,
            zoom: self.zoom,
            shift: self.shift,
            double_click: self.double_click,
            dt: self.dt,
            zoom_request: None,
            back_to_previous_tool: false,
        };
        f(self.tool.as_mut(), &mut ctx);
        let (back, zoom_req) = (ctx.back_to_previous_tool, ctx.zoom_request);
        if back {
            self.select_tool(self.prev_tool);
        }
        if let Some((zoom_in, p)) = zoom_req {
            self.magnify(zoom_in, p);
        }
    }

    // ---------- Zoom ----------

    pub fn set_zoom(&mut self, z: f32) {
        self.zoom = z.clamp(MIN_ZOOM, MAX_ZOOM);
    }

    pub fn zoom_in(&mut self) {
        self.set_zoom(zoom_step(self.zoom, true));
    }

    pub fn zoom_out(&mut self) {
        self.set_zoom(zoom_step(self.zoom, false));
    }

    /// Lupe: zoomen und den Bildpunkt `p` in die Mitte holen.
    fn magnify(&mut self, zoom_in: bool, p: Pos) {
        self.zoom_center = Some(Pos2::new(p.x as f32 + 0.5, p.y as f32 + 0.5));
        self.set_zoom(zoom_step(self.zoom, zoom_in));
    }

    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        let file_cmd = ctx.input_mut(|i| {
            use egui::{Key, KeyboardShortcut, Modifiers};
            let c = |k| KeyboardShortcut::new(Modifiers::COMMAND, k);
            let cs = |k| KeyboardShortcut::new(Modifiers::COMMAND | Modifiers::SHIFT, k);
            if i.consume_shortcut(&cs(Key::Z)) || i.consume_shortcut(&c(Key::Y)) {
                Some(Cmd::Redo)
            } else if i.consume_shortcut(&c(Key::Z)) {
                Some(Cmd::Undo)
            } else if i.consume_shortcut(&c(Key::N)) {
                Some(Cmd::New)
            } else if i.consume_shortcut(&c(Key::O)) {
                Some(Cmd::Open)
            } else if i.consume_shortcut(&KeyboardShortcut::new(Modifiers::NONE, Key::F12)) {
                Some(Cmd::SaveAs(None))
            } else if i.consume_shortcut(&c(Key::S)) {
                Some(Cmd::Save)
            } else {
                None
            }
        });
        if file_cmd.is_some() {
            self.pending_cmd = file_cmd;
        }

        // View: Lineale (Strg+R), Gitter (Strg+G), Vollbild (F11), Hilfe (F1)
        let (rulers, grid, full, help) = ctx.input_mut(|i| {
            use egui::{Key, KeyboardShortcut, Modifiers};
            (
                i.consume_shortcut(&KeyboardShortcut::new(Modifiers::COMMAND, Key::R)),
                i.consume_shortcut(&KeyboardShortcut::new(Modifiers::COMMAND, Key::G)),
                i.consume_shortcut(&KeyboardShortcut::new(Modifiers::NONE, Key::F11)),
                i.consume_shortcut(&KeyboardShortcut::new(Modifiers::NONE, Key::F1)),
            )
        });
        self.show_help |= help;

        // Text: Strg+B/I/U schalten Fett/Kursiv/Unterstrichen
        if self.tool_kind == ToolKind::Text {
            let (b, it, u) = ctx.input_mut(|i| {
                use egui::{Key, KeyboardShortcut, Modifiers};
                let c = |k| KeyboardShortcut::new(Modifiers::COMMAND, k);
                (i.consume_shortcut(&c(Key::B)), i.consume_shortcut(&c(Key::I)), i.consume_shortcut(&c(Key::U)))
            });
            let t = &mut self.settings.text;
            t.bold ^= b;
            t.italic ^= it;
            t.underline ^= u;
        }
        self.show_rulers ^= rulers;
        self.show_grid ^= grid;
        if full {
            self.enter_fullscreen(ctx);
        }

        if self.tool.wants_keyboard() {
            // Beim Tippen bekommt das Text-Tool die Tastatur (keine Entf/Strg+A/Enter-Kürzel)
            if !self.modal_open() {
                let events = ctx.input(|i| i.events.clone());
                self.run_tool(|t, c| t.on_events(c, &events));
                if !self.tool.is_busy() {
                    self.history.commit(&mut self.canvas);
                }
            }
        } else {
            self.handle_edit_shortcuts(ctx);

            // Schwebende Form/Auswahl: Enter/Esc fixieren
            if self.tool.is_busy()
                && self.active_btn.is_none()
                && ctx.input(|i| i.key_pressed(egui::Key::Enter) || i.key_pressed(egui::Key::Escape))
            {
                self.finish_tool();
            }
        }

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

    pub fn modal_open(&self) -> bool {
        self.confirm.is_some() || self.error.is_some() || self.resize_dlg.is_some() || self.props_dlg.is_some() || self.show_help
    }

    /// Ausschneiden/Kopieren/Einfügen, Strg+A usw.
    fn handle_edit_shortcuts(&mut self, ctx: &egui::Context) {
        if self.modal_open() {
            return;
        }
        // egui macht aus Strg+C/X eigene Events. Strg+V liefert nur dann ein Event,
        // wenn TEXT in der Zwischenablage liegt – bei einem Bild verschwindet der
        // Tastendruck ganz. Wir erkennen das daran, dass das Loslassen von V ankommt,
        // das Drücken aber nicht.
        let (copy, cut, paste_ev, v_down, v_up) = ctx.input(|i| {
            let (mut copy, mut cut, mut paste, mut down, mut up) = (false, false, false, false, false);
            for e in &i.events {
                match e {
                    egui::Event::Copy => copy = true,
                    egui::Event::Cut => cut = true,
                    egui::Event::Paste(_) => paste = true,
                    egui::Event::Key { key: egui::Key::V, pressed, .. } => {
                        if *pressed {
                            down = true
                        } else {
                            up = true
                        }
                    }
                    _ => {}
                }
            }
            (copy, cut, paste, down, up)
        });
        let mut paste = paste_ev;
        if paste_ev {
            self.paste_handled = true;
        }
        if v_down {
            self.v_press_seen = true;
        }
        if v_up {
            if !self.v_press_seen && !self.paste_handled {
                paste = true;
            }
            self.v_press_seen = false;
            self.paste_handled = false;
        }

        let cmd = ctx.input_mut(|i| {
            use egui::{Key, KeyboardShortcut, Modifiers};
            let c = |k| KeyboardShortcut::new(Modifiers::COMMAND, k);
            if i.consume_shortcut(&c(Key::A)) {
                Some(Cmd::SelectAll)
            } else if i.consume_shortcut(&c(Key::W)) {
                Some(Cmd::ResizeDialog)
            } else if i.consume_shortcut(&c(Key::E)) {
                Some(Cmd::Properties)
            } else if i.key_pressed(Key::Delete) {
                Some(Cmd::DeleteSelection)
            } else {
                None
            }
        });
        // Strg+Shift+X kommt ebenfalls als Cut-Event an → Zuschneiden
        let cmd = if cut {
            Some(if ctx.input(|i| i.modifiers.shift) { Cmd::Crop } else { Cmd::Cut })
        } else if copy {
            Some(Cmd::Copy)
        } else if paste {
            Some(Cmd::Paste)
        } else {
            cmd
        };
        if cmd.is_some() {
            self.pending_cmd = cmd;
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
        if let Some(c) = self.zoom_center.take().filter(|_| self.last_viewport.is_positive()) {
            let half = self.last_viewport.size() / 2.0;
            let new_off = c.to_vec2() * self.zoom + Vec2::splat(CANVAS_MARGIN) - half;
            self.pending_scroll = Some(new_off.max(Vec2::ZERO));
        } else if self.zoom != self.drawn_zoom && self.last_viewport.is_positive() {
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

        // Klick in die leere Arbeitsfläche fixiert eine schwebende Form
        if self.tool.is_busy() && self.active_btn.is_none() {
            let click = ui.input(|i| {
                (i.pointer.primary_pressed() || i.pointer.secondary_pressed())
                    .then(|| i.pointer.latest_pos())
                    .flatten()
            });
            if let Some(p) = click {
                if self.last_viewport.contains(p) && !self.last_area.contains(p) {
                    self.finish_tool();
                }
            }
        }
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
        if self.show_grid {
            view::draw_grid(&painter, canvas_rect, zoom, self.canvas.width(), self.canvas.height());
        }

        // Leinwand-Interaktion. Die Fläche umfasst auch den Rand um die Leinwand,
        // damit Anfasser schwebender Formen am Bildrand greifbar bleiben.
        self.last_area = area;
        let resp = ui.interact(area, ui.id().with("canvas"), Sense::click_and_drag());
        let to_img = |p: Pos2| {
            let v = (p - canvas_rect.min) / zoom;
            Pos { x: v.x.floor() as i32, y: v.y.floor() as i32 }
        };
        let hover_any = resp.hover_pos().map(to_img);
        let in_canvas = resp.hover_pos().is_some_and(|p| canvas_rect.contains(p));
        let hover = hover_any.filter(|_| in_canvas);
        self.cursor_pos = hover.map(|p| (p.x, p.y));
        if (resp.hovered() && (in_canvas || self.tool.is_busy())) || self.active_btn.is_some() {
            ui.ctx().set_cursor_icon(self.tool.cursor(hover_any, zoom));
        }
        self.handle_tool_input(ui, &resp, in_canvas, to_img);
        self.selection_size = self.tool.status_size();

        // Tool-Overlay (z. B. Radierer-Quadrat, Anfasser)
        let overlay_clip = if self.tool.is_busy() { ui.clip_rect() } else { canvas_rect.intersect(ui.clip_rect()) };
        let overlay_painter = ui.painter_at(overlay_clip);
        let ov = OverlayCtx {
            view: CanvasView { rect: canvas_rect, zoom },
            viewport: self.last_viewport,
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
            if hr.drag_started() {
                self.finish_tool();
            }
            if hr.drag_stopped() {
                if let Some((w, h)) = self.resize_preview.take() {
                    self.canvas.resize_canvas(w, h, WHITE);
                    self.history.commit(&mut self.canvas);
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
    fn handle_tool_input(&mut self, ui: &egui::Ui, resp: &egui::Response, in_canvas: bool, to_img: impl Fn(Pos2) -> Pos) {
        let (latest, p_pressed, s_pressed, p_down, s_down) = ui.input(|i| {
            (
                i.pointer.latest_pos(),
                i.pointer.primary_pressed(),
                i.pointer.secondary_pressed(),
                i.pointer.primary_down(),
                i.pointer.secondary_down(),
            )
        });
        ui.input(|i| {
            self.shift = i.modifiers.shift;
            self.double_click = i.pointer.button_double_clicked(egui::PointerButton::Primary);
        });

        match self.active_btn {
            None => {
                // Neben der Leinwand nur reagieren, wenn eine Form schwebt (Anfasser/Fixieren)
                if !resp.hovered() || self.resize_preview.is_some() || !(in_canvas || self.tool.is_busy()) {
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
                let (other_pressed, esc) = ui.input(|i| {
                    let other = match btn {
                        Btn::Primary => i.pointer.secondary_pressed(),
                        Btn::Secondary => i.pointer.primary_pressed(),
                    };
                    (other, i.key_pressed(egui::Key::Escape))
                });
                if other_pressed || esc {
                    self.cancel_action();
                } else if down {
                    if pos != self.last_tool_pos {
                        self.last_tool_pos = pos;
                        self.run_tool(|t, c| t.on_drag(c, pos));
                    }
                } else {
                    self.active_btn = None;
                    self.run_tool(|t, c| t.on_release(c, pos));
                    // Schwebende Formen werden erst beim Fixieren festgeschrieben
                    if !self.tool.is_busy() {
                        self.history.commit(&mut self.canvas);
                    }
                }
            }
        }
    }
}

impl eframe::App for PaintApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.sync_texture(ctx);
        if self.fullscreen {
            self.fullscreen_view(ctx);
            return;
        }
        self.handle_shortcuts(ctx);

        ui::ribbon::show(self, ctx);
        // Schwebende Form an geänderte Farbe/Stärke/Füllung anpassen, Airbrush sprühen
        self.dt = ctx.input(|i| i.stable_dt);
        self.run_tool(|t, c| t.refresh(c));
        if self.tool.animating() {
            ctx.request_repaint();
        }
        if self.show_statusbar {
            ui::statusbar::show(self, ctx);
        }
        egui::CentralPanel::default()
            .frame(egui::Frame::default().fill(WORKSPACE_BG))
            .show(ctx, |ui| {
                if self.show_rulers {
                    self.rulers(ui);
                }
                self.canvas_view(ui)
            });
        self.thumbnail_window(ctx);
        ui::palette::edit_colors_window(ctx, &mut self.colors, &mut self.palette);
        ui::dialogs::show(self, ctx);

        if let Some(cmd) = self.pending_cmd.take() {
            self.run_cmd(cmd);
        }
        self.handle_window(ctx);

        // Änderungen aus diesem Frame sofort hochladen (nur Dirty Rect)
        self.sync_texture(ctx);
    }
}
