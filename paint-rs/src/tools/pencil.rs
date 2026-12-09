use super::{square_origin, Btn, Pos, Tool, ToolCtx};
use crate::raster::line::line;

#[derive(Default)]
pub struct Pencil {
    btn: Option<Btn>,
    last: Option<Pos>,
}

impl Pencil {
    fn stroke_to(&mut self, ctx: &mut ToolCtx, pos: Pos) {
        let (Some(btn), Some(last)) = (self.btn, self.last) else { return };
        let color = ctx.colors.for_btn(btn);
        let size = ctx.settings.pencil_size;
        let canvas = &mut *ctx.canvas;
        line(last.x, last.y, pos.x, pos.y, |x, y| {
            let (ox, oy) = square_origin(Pos { x, y }, size);
            canvas.fill_rect(ox, oy, size as i32, size as i32, color);
        });
        self.last = Some(pos);
    }
}

impl Tool for Pencil {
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
}
