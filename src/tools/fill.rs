use super::{Btn, Pos, Tool, ToolCtx};
use crate::raster::fill::flood_fill;

pub struct Fill;

impl Tool for Fill {
    fn on_press(&mut self, ctx: &mut ToolCtx, pos: Pos, btn: Btn) {
        let color = ctx.colors.for_btn(btn);
        flood_fill(ctx.canvas, pos.x, pos.y, color);
    }

    fn on_drag(&mut self, _ctx: &mut ToolCtx, _pos: Pos) {}

    fn on_release(&mut self, _ctx: &mut ToolCtx, _pos: Pos) {}
}
