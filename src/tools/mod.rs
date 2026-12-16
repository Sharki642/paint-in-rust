//! Werkzeuge. Jedes Tool bekommt Maus-Ereignisse in Bildkoordinaten.
//! Linke Maustaste = Color 1, rechte = Color 2 (wie im Original).

use eframe::egui::{Color32, CursorIcon, Painter, Pos2, Rect, Stroke, StrokeKind, Vec2};

use crate::canvas::{Canvas, Rgba};
use crate::history::History;

pub mod brushes;
mod curve;
mod eraser;
mod fill;
mod magnifier;
mod pencil;
mod picker;
mod polygon;
pub mod select;
pub mod shapes;
pub mod text;

pub use brushes::BrushKind;
pub use shapes::ShapeKind;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Btn {
    Primary,
    Secondary,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pos {
    pub x: i32,
    pub y: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToolKind {
    Pencil,
    Fill,
    Eraser,
    Picker,
    /// Welche Form, steht in `ToolSettings::shape`.
    Shape,
    /// Rechteck oder Freiform, steht in `ToolSettings::select_freeform`.
    Select,
    /// Welcher Pinsel, steht in `ToolSettings::brush`.
    Brush,
    Text,
    Magnifier,
}

impl ToolKind {
    pub fn label(self) -> &'static str {
        match self {
            ToolKind::Pencil => "Pencil",
            ToolKind::Fill => "Fill with color",
            ToolKind::Eraser => "Eraser",
            ToolKind::Picker => "Color picker",
            ToolKind::Shape => "Shapes",
            ToolKind::Select => "Select",
            ToolKind::Brush => "Brushes",
            ToolKind::Text => "Text",
            ToolKind::Magnifier => "Magnifier",
        }
    }

    /// Wählbare Strichstärken im „Size“-Menü (leer = nicht verfügbar).
    pub fn sizes(self) -> &'static [u32] {
        match self {
            ToolKind::Pencil => &[1, 2, 3, 4],
            ToolKind::Eraser => &[4, 6, 8, 10],
            ToolKind::Shape => &[1, 3, 5, 8],
            ToolKind::Fill | ToolKind::Picker | ToolKind::Select | ToolKind::Brush | ToolKind::Text | ToolKind::Magnifier => &[],
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Colors {
    pub color1: Rgba,
    pub color2: Rgba,
}

impl Colors {
    /// Farbe zum Malen mit dieser Maustaste.
    pub fn for_btn(&self, b: Btn) -> Rgba {
        match b {
            Btn::Primary => self.color1,
            Btn::Secondary => self.color2,
        }
    }

    /// Die jeweils andere Farbe (z. B. Füllung bei Formen).
    pub fn other(&self, b: Btn) -> Rgba {
        match b {
            Btn::Primary => self.color2,
            Btn::Secondary => self.color1,
        }
    }

    pub fn set_for_btn(&mut self, b: Btn, c: Rgba) {
        match b {
            Btn::Primary => self.color1 = c,
            Btn::Secondary => self.color2 = c,
        }
    }
}

pub struct ToolSettings {
    pub pencil_size: u32,
    pub eraser_size: u32,
    pub shape_size: u32,
    pub shape: ShapeKind,
    pub outline: bool,
    pub fill: bool,
    pub select_freeform: bool,
    pub transparent_selection: bool,
    pub brush: BrushKind,
    /// gewählte Größe je Pinsel (Index = `BrushKind::index`)
    pub brush_sizes: [u32; 9],
    pub text: text::TextStyle,
}

impl Default for ToolSettings {
    fn default() -> Self {
        Self { pencil_size: 1, eraser_size: 8, shape_size: 1, shape: ShapeKind::Rect, outline: true, fill: false, select_freeform: false,
            transparent_selection: false,
            brush: BrushKind::Brush,
            brush_sizes: BrushKind::ALL.map(|k| k.sizes()[1]),
            text: text::TextStyle::default(),
        }
    }
}

impl ToolSettings {
    pub fn size_mut(&mut self, kind: ToolKind) -> Option<&mut u32> {
        match kind {
            ToolKind::Pencil => Some(&mut self.pencil_size),
            ToolKind::Eraser => Some(&mut self.eraser_size),
            ToolKind::Shape => Some(&mut self.shape_size),
            ToolKind::Brush => Some(&mut self.brush_sizes[self.brush.index()]),
            _ => None,
        }
    }

    /// Wählbare Größen für das Tool (Pinsel haben je eigene Listen).
    pub fn sizes_for(&self, kind: ToolKind) -> &'static [u32] {
        match kind {
            ToolKind::Brush => self.brush.sizes(),
            k => k.sizes(),
        }
    }

    pub fn brush_size(&self, kind: BrushKind) -> u32 {
        self.brush_sizes[kind.index()]
    }
}

/// Alles, was ein Tool während eines Ereignisses lesen/ändern darf.
pub struct ToolCtx<'a> {
    pub canvas: &'a mut Canvas,
    /// Für Vorschauen: `revert_uncommitted` stellt das Bild vor der Aktion wieder her.
    pub history: &'a mut History,
    pub colors: &'a mut Colors,
    pub settings: &'a ToolSettings,
    pub zoom: f32,
    pub shift: bool,
    pub double_click: bool,
    /// Sekunden seit dem letzten Frame (Airbrush)
    pub dt: f32,
    /// Lupe: (vergrößern?, Mittelpunkt in Bildkoordinaten)
    pub zoom_request: Option<(bool, Pos)>,
    /// Tool möchte zum vorherigen Tool zurück (z. B. Pipette nach dem Klick).
    pub back_to_previous_tool: bool,
}

impl ToolCtx<'_> {
    /// Trefferradius für Anfasser in Bildpixeln (≈ 5 Bildschirmpixel).
    pub fn grab_radius(&self) -> f32 {
        (5.0 / self.zoom).max(1.0)
    }

    /// Bild wieder auf den Stand vor der laufenden Aktion setzen.
    pub fn revert(&mut self) {
        self.history.revert_uncommitted(self.canvas);
    }

    /// Laufende Aktion als Undo-Schritt festschreiben.
    pub fn commit(&mut self) {
        self.history.commit(self.canvas);
    }
}

/// Abbildung Bild → Bildschirm.
#[derive(Clone, Copy)]
pub struct CanvasView {
    pub rect: Rect,
    pub zoom: f32,
}

impl CanvasView {
    pub fn pixel_rect(&self, x: i32, y: i32, w: i32, h: i32) -> Rect {
        let min = self.rect.min + Vec2::new(x as f32, y as f32) * self.zoom;
        Rect::from_min_size(min, Vec2::new(w as f32, h as f32) * self.zoom)
    }

    pub fn to_screen(&self, x: f32, y: f32) -> Pos2 {
        self.rect.min + Vec2::new(x, y) * self.zoom
    }
}

pub struct OverlayCtx<'a> {
    pub view: CanvasView,
    /// Sichtbarer Bereich der Arbeitsfläche (Bildschirm)
    pub viewport: Rect,
    pub hover: Option<Pos>,
    pub settings: &'a ToolSettings,
    pub colors: &'a Colors,
}

pub trait Tool {
    fn on_press(&mut self, ctx: &mut ToolCtx, pos: Pos, btn: Btn);
    fn on_drag(&mut self, ctx: &mut ToolCtx, pos: Pos);
    fn on_release(&mut self, ctx: &mut ToolCtx, pos: Pos);

    /// Wird jeden Frame aufgerufen – z. B. um eine schwebende Form neu zu zeichnen,
    /// wenn sich Farbe, Strichstärke oder Füllung geändert haben.
    fn refresh(&mut self, _ctx: &mut ToolCtx) {}

    /// Schwebende Form / offenes Polygon fixieren (Tool-Wechsel, Speichern, Enter …).
    /// Der Aufrufer schreibt danach den Undo-Schritt.
    fn finish(&mut self, _ctx: &mut ToolCtx) {}

    /// true, solange das Tool unbestätigte Pixel auf der Leinwand hat.
    fn is_busy(&self) -> bool {
        false
    }

    /// Größe der aktuellen Form für die Statusleiste.
    fn status_size(&self) -> Option<(u32, u32)> {
        None
    }

    /// Vorschau, Anfasser, eigener Cursor …
    fn draw_overlay(&self, _painter: &Painter, _ov: &OverlayCtx) {}

    fn cursor(&self, _hover: Option<Pos>, _zoom: f32) -> CursorIcon {
        CursorIcon::Crosshair
    }

    /// true = Tool bekommt alle Tastatur-Ereignisse (Text-Tool beim Tippen).
    fn wants_keyboard(&self) -> bool {
        false
    }

    /// Tastatur-/Text-Ereignisse dieses Frames (nur wenn `wants_keyboard`).
    fn on_events(&mut self, _ctx: &mut ToolCtx, _events: &[eframe::egui::Event]) {}

    /// true = App soll laufend neu zeichnen (z. B. Airbrush bei gedrückter Taste).
    fn animating(&self) -> bool {
        false
    }

    /// Zugriff auf das Auswahl-Tool (Zwischenablage, Zuschneiden, Drehen …).
    fn as_select(&mut self) -> Option<&mut select::SelectTool> {
        None
    }
}

pub fn make_tool(kind: ToolKind, settings: &ToolSettings) -> Box<dyn Tool> {
    match kind {
        ToolKind::Pencil => Box::new(pencil::Pencil::default()),
        ToolKind::Fill => Box::new(fill::Fill),
        ToolKind::Eraser => Box::new(eraser::Eraser::default()),
        ToolKind::Picker => Box::new(picker::Picker::default()),
        ToolKind::Magnifier => Box::new(magnifier::Magnifier),
        ToolKind::Text => Box::new(text::TextTool::default()),
        ToolKind::Brush => Box::new(brushes::BrushTool::new(settings.brush)),
        ToolKind::Select => Box::new(select::SelectTool::new(settings.select_freeform)),
        ToolKind::Shape => match settings.shape {
            ShapeKind::Curve => Box::new(curve::Curve::default()),
            ShapeKind::Polygon => Box::new(polygon::PolygonTool::default()),
            k => Box::new(shapes::BoxShape::new(k)),
        },
    }
}

/// Linke obere Ecke eines quadratischen Stempels der Größe `size`, zentriert auf `p`.
pub fn square_origin(p: Pos, size: u32) -> (i32, i32) {
    let off = (size as i32 - 1) / 2;
    (p.x - off, p.y - off)
}

/// Kleines Anfasser-Quadrat in Bildschirmkoordinaten zeichnen.
pub fn draw_handle(painter: &Painter, center: Pos2) {
    let r = Rect::from_center_size(center, Vec2::splat(6.0));
    painter.rect(r, 0.0, Color32::WHITE, Stroke::new(1.0_f32, Color32::from_gray(60)), StrokeKind::Inside);
}
