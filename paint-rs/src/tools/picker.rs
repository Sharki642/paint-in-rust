//! Pipette: übernimmt die Farbe unter dem Cursor in Color 1 (links) bzw. Color 2 (rechts)
//! und springt danach zum vorherigen Tool zurück.

use super::{Btn, Pos, Tool, ToolCtx};

#[derive(Default)]
pub struct Picker {
    btn: Option<Btn>,
}

impl Picker {
    fn pick(&self, ctx: &mut ToolCtx, pos: Pos) {
        if let (Some(btn), Some(c)) = (self.btn, ctx.canvas.get_pixel(pos.x, pos.y)) {
            ctx.colors.set_for_btn(btn, c);
        }
    }
}

impl Tool for Picker {
    fn on_press(&mut self, ctx: &mut ToolCtx, pos: Pos, btn: Btn) {
        self.btn = Some(btn);
        self.pick(ctx, pos);
    }

    fn on_drag(&mut self, ctx: &mut ToolCtx, pos: Pos) {
        self.pick(ctx, pos);
    }

    fn on_release(&mut self, ctx: &mut ToolCtx, pos: Pos) {
        self.pick(ctx, pos);
        self.btn = None;
        ctx.back_to_previous_tool = true;
    }
}
