//! Werkzeuge. Jedes Tool bekommt Maus-Ereignisse in Bildkoordinaten.
//! Linke Maustaste = Color 1, rechte = Color 2 (wie im Original).

use eframe::egui::{CursorIcon, Painter, Pos2, Rect, Vec2};

use crate::canvas::{Canvas, Rgba};

mod eraser;
mod fill;
mod pencil;
mod picker;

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
}

impl ToolKind {
    pub fn label(self) -> &'static str {
        match self {
            ToolKind::Pencil => "Pencil",
            ToolKind::Fill => "Fill with color",
            ToolKind::Eraser => "Eraser",
            ToolKind::Picker => "Color picker",
        }
    }

    /// Wählbare Strichstärken im „Size“-Menü (leer = nicht verfügbar).
    pub fn sizes(self) -> &'static [u32] {
        match self {
            ToolKind::Pencil => &[1, 2, 3, 4],
            ToolKind::Eraser => &[4, 6, 8, 10],
            ToolKind::Fill | ToolKind::Picker => &[],
        }
    }
}

#[derive(Clone, Copy, Debug)]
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
}

impl Default for ToolSettings {
    fn default() -> Self {
        Self { pencil_size: 1, eraser_size: 8 }
    }
}

impl ToolSettings {
    pub fn size_mut(&mut self, kind: ToolKind) -> Option<&mut u32> {
        match kind {
            ToolKind::Pencil => Some(&mut self.pencil_size),
            ToolKind::Eraser => Some(&mut self.eraser_size),
            _ => None,
        }
    }
}

/// Alles, was ein Tool während eines Maus-Ereignisses ändern darf.
pub struct ToolCtx<'a> {
    pub canvas: &'a mut Canvas,
    pub colors: &'a mut Colors,
    pub settings: &'a ToolSettings,
    /// Tool möchte zum vorherigen Tool zurück (z. B. Pipette nach dem Klick).
    pub back_to_previous_tool: bool,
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

    #[allow(dead_code)]
    pub fn to_screen(&self, x: f32, y: f32) -> Pos2 {
        self.rect.min + Vec2::new(x, y) * self.zoom
    }
}

pub struct OverlayCtx<'a> {
    pub view: CanvasView,
    pub hover: Option<Pos>,
    pub settings: &'a ToolSettings,
    pub colors: &'a Colors,
}

pub trait Tool {
    fn on_press(&mut self, ctx: &mut ToolCtx, pos: Pos, btn: Btn);
    fn on_drag(&mut self, ctx: &mut ToolCtx, pos: Pos);
    fn on_release(&mut self, ctx: &mut ToolCtx, pos: Pos);
    /// Vorschau, Anfasser, eigener Cursor …
    fn draw_overlay(&self, _painter: &Painter, _ov: &OverlayCtx) {}
    fn cursor(&self) -> CursorIcon {
        CursorIcon::Crosshair
    }
}

pub fn make_tool(kind: ToolKind) -> Box<dyn Tool> {
    match kind {
        ToolKind::Pencil => Box::new(pencil::Pencil::default()),
        ToolKind::Fill => Box::new(fill::Fill),
        ToolKind::Eraser => Box::new(eraser::Eraser::default()),
        ToolKind::Picker => Box::new(picker::Picker::default()),
    }
}

/// Linke obere Ecke eines quadratischen Stempels der Größe `size`, zentriert auf `p`.
pub fn square_origin(p: Pos, size: u32) -> (i32, i32) {
    let off = (size as i32 - 1) / 2;
    (p.x - off, p.y - off)
}
