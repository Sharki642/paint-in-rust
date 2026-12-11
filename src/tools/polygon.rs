//! Polygon-Tool: erste Kante ziehen, dann jeder Klick fügt eine Ecke hinzu.
//! Doppelklick oder Klick auf den Startpunkt schließt das Polygon.

use super::shapes::{ShapeKind, Style};
use super::{Btn, Pos, Tool, ToolCtx};
use crate::raster::{polygon, stroke};

#[derive(Default)]
pub struct PolygonTool {
    pts: Vec<Pos>,
    btn: Option<Btn>,
    style: Option<Style>,
}

impl PolygonTool {
    fn active(&self) -> bool {
        self.btn.is_some()
    }

    fn render(&mut self, ctx: &mut ToolCtx, closed: bool) {
        let Some(btn) = self.btn else { return };
        ctx.revert();
        let style = Style::from_ctx(ctx, ShapeKind::Polygon, btn);
        self.style = Some(style);
        let pts: Vec<(f32, f32)> = self.pts.iter().map(|p| (p.x as f32, p.y as f32)).collect();
        if closed {
            if let Some(c) = style.fill {
                polygon::fill_polygons(ctx.canvas, &[pts.clone()], c);
            }
        }
        if let Some(c) = style.outline {
            stroke::thick_polyline(ctx.canvas, &pts, closed, style.size, c);
        }
    }

    fn close(&mut self, ctx: &mut ToolCtx) {
        if self.pts.len() >= 2 {
            self.render(ctx, true);
        } else {
            ctx.revert();
        }
        self.pts.clear();
        self.btn = None; // nicht mehr busy → App schreibt den Undo-Schritt
    }

    fn near_start(&self, p: Pos, r: f32) -> bool {
        let s = self.pts[0];
        ((p.x - s.x) as f32).abs() <= r && ((p.y - s.y) as f32).abs() <= r
    }
}

impl Tool for PolygonTool {
    fn on_press(&mut self, ctx: &mut ToolCtx, pos: Pos, btn: Btn) {
        if !self.active() {
            self.btn = Some(btn);
            self.pts = vec![pos, pos];
        } else if ctx.double_click {
            self.close(ctx);
            return;
        } else {
            self.pts.push(pos);
        }
        self.render(ctx, false);
    }

    fn on_drag(&mut self, ctx: &mut ToolCtx, pos: Pos) {
        if let Some(last) = self.pts.last_mut() {
            *last = pos;
            self.render(ctx, false);
        }
    }

    fn on_release(&mut self, ctx: &mut ToolCtx, pos: Pos) {
        if !self.active() {
            return;
        }
        if let Some(last) = self.pts.last_mut() {
            *last = pos;
        }
        // Zurück am Startpunkt → schließen
        if self.pts.len() >= 4 && self.near_start(pos, ctx.grab_radius()) {
            self.pts.pop();
            self.close(ctx);
            return;
        }
        self.render(ctx, false);
    }

    fn refresh(&mut self, ctx: &mut ToolCtx) {
        if let Some(btn) = self.btn {
            if self.style != Some(Style::from_ctx(ctx, ShapeKind::Polygon, btn)) {
                self.render(ctx, false);
            }
        }
    }

    fn finish(&mut self, ctx: &mut ToolCtx) {
        if self.active() {
            self.close(ctx);
        }
    }

    fn is_busy(&self) -> bool {
        self.active()
    }
}
