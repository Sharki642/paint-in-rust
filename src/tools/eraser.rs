//! Radierer: links malt mit Color 2 (Hintergrund),
//! rechts ersetzt nur Pixel in Color 1 durch Color 2 (Farb-Radierer).

use eframe::egui::{Color32, CursorIcon, Painter, Stroke, StrokeKind};

use super::{square_origin, Btn, OverlayCtx, Pos, Tool, ToolCtx};
use crate::raster::line::line;

#[derive(Default)]
pub struct Eraser {
    btn: Option<Btn>,
    last: Option<Pos>,
}

impl Eraser {
    fn stroke_to(&mut self, ctx: &mut ToolCtx, pos: Pos) {
        let (Some(btn), Some(last)) = (self.btn, self.last) else { return };
        let size = ctx.settings.eraser_size;
        let (c1, c2) = (ctx.colors.color1, ctx.colors.color2);
        let canvas = &mut *ctx.canvas;
        line(last.x, last.y, pos.x, pos.y, |x, y| {
            let (ox, oy) = square_origin(Pos { x, y }, size);
            let s = size as i32;
            match btn {
                Btn::Primary => canvas.fill_rect(ox, oy, s, s, c2),
                Btn::Secondary => canvas.replace_in_rect(ox, oy, s, s, c1, c2),
            }
        });
        self.last = Some(pos);
    }
}

impl Tool for Eraser {
    fn on_press(&mut self, ctx: &mut ToolCtx, pos: Pos, btn: Btn) {
        self.btn = Some(btn);
        self.last = Some(pos);
        self.stroke_to(ctx, pos);
    }

    fn on_drag(&mut self, ctx: &mut ToolCtx, pos: Pos) {
        self.stroke_to(ctx, pos);
    }

    fn on_release(&mut self, ctx: &mut ToolCtx, pos: Pos) {
        self.stroke_to(ctx, pos);
        self.btn = None;
        self.last = None;
    }

    fn draw_overlay(&self, painter: &Painter, ov: &OverlayCtx) {
        let Some(p) = ov.hover else { return };
        let size = ov.settings.eraser_size;
        let (x, y) = square_origin(p, size);
        let r = ov.view.pixel_rect(x, y, size as i32, size as i32);
        let [cr, cg, cb, _] = ov.colors.color2;
        painter.rect(r, 0.0, Color32::from_rgb(cr, cg, cb), Stroke::new(1.0_f32, Color32::BLACK), StrokeKind::Outside);
    }

    fn cursor(&self, _hover: Option<Pos>, _zoom: f32) -> CursorIcon {
        CursorIcon::None
    }
}
