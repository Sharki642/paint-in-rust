//! Lupe: Linksklick vergrößert, Rechtsklick verkleinert – zentriert auf den Klickpunkt.
//! Ein Rahmen zeigt vorab, welcher Bereich nach dem Vergrößern sichtbar ist.

use eframe::egui::{Color32, CursorIcon, Painter, Rect, Stroke, StrokeKind, Vec2};

use super::{Btn, OverlayCtx, Pos, Tool, ToolCtx};
use crate::app::zoom_step;

pub struct Magnifier;

impl Tool for Magnifier {
    fn on_press(&mut self, ctx: &mut ToolCtx, pos: Pos, btn: Btn) {
        ctx.zoom_request = Some((btn == Btn::Primary, pos));
    }

    fn on_drag(&mut self, _ctx: &mut ToolCtx, _pos: Pos) {}

    fn on_release(&mut self, _ctx: &mut ToolCtx, _pos: Pos) {}

    fn draw_overlay(&self, painter: &Painter, ov: &OverlayCtx) {
        let Some(p) = ov.hover else { return };
        let z = ov.view.zoom;
        let next = zoom_step(z, true);
        if next <= z || !ov.viewport.is_positive() {
            return;
        }
        // Größe des Ausschnitts nach dem Zoomen, in Bildschirmpunkten bei aktuellem Zoom
        let size = ov.viewport.size() / next * z;
        let center = ov.view.to_screen(p.x as f32 + 0.5, p.y as f32 + 0.5);
        let r = Rect::from_center_size(center, size.min(ov.viewport.size()) - Vec2::splat(1.0));
        painter.rect_stroke(r, 0.0, Stroke::new(1.0_f32, Color32::BLACK), StrokeKind::Inside);
        painter.rect_stroke(r.shrink(1.0), 0.0, Stroke::new(1.0_f32, Color32::WHITE), StrokeKind::Inside);
    }

    fn cursor(&self, _hover: Option<Pos>, _zoom: f32) -> CursorIcon {
        CursorIcon::ZoomIn
    }
}
