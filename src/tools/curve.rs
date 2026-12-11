//! Kurven-Tool: erst eine Linie ziehen, dann biegen zwei weitere Klicks/Ziehvorgänge
//! die Kurve (kubische Bézier-Kurve). Nach dem zweiten Biegen ist sie fertig.

use super::shapes::{ShapeKind, Style};
use super::{Btn, Pos, Tool, ToolCtx};
use crate::raster::{bezier, stroke};

#[derive(Clone, Copy, PartialEq, Eq, Default)]
enum Stage {
    #[default]
    Idle,
    Line,
    Bend1,
    Bend2,
}

#[derive(Default)]
pub struct Curve {
    stage: Stage,
    p0: (f32, f32),
    c1: (f32, f32),
    c2: (f32, f32),
    p3: (f32, f32),
    btn: Option<Btn>,
    style: Option<Style>,
}

fn f(p: Pos) -> (f32, f32) {
    (p.x as f32, p.y as f32)
}

impl Curve {
    fn render(&mut self, ctx: &mut ToolCtx) {
        let Some(btn) = self.btn else { return };
        ctx.revert();
        let style = Style::from_ctx(ctx, ShapeKind::Curve, btn);
        self.style = Some(style);
        let pts = bezier::flatten(self.p0, self.c1, self.c2, self.p3);
        if let Some(c) = style.outline {
            stroke::thick_polyline(ctx.canvas, &pts, false, style.size, c);
        }
    }

    fn set(&mut self, pos: Pos) {
        let p = f(pos);
        match self.stage {
            Stage::Line => {
                self.p3 = p;
                self.c1 = self.p0;
                self.c2 = p;
            }
            // erster Biegepunkt zieht beide Kontrollpunkte (einfacher Bogen)
            Stage::Bend1 => {
                self.c1 = p;
                self.c2 = p;
            }
            Stage::Bend2 => self.c2 = p,
            Stage::Idle => {}
        }
    }
}

impl Tool for Curve {
    fn on_press(&mut self, ctx: &mut ToolCtx, pos: Pos, btn: Btn) {
        if self.stage == Stage::Idle {
            self.btn = Some(btn);
            self.p0 = f(pos);
            self.stage = Stage::Line;
        }
        self.set(pos);
        self.render(ctx);
    }

    fn on_drag(&mut self, ctx: &mut ToolCtx, pos: Pos) {
        self.set(pos);
        self.render(ctx);
    }

    fn on_release(&mut self, ctx: &mut ToolCtx, pos: Pos) {
        self.set(pos);
        self.render(ctx);
        self.stage = match self.stage {
            Stage::Line if self.p0 == self.p3 => {
                ctx.revert();
                Stage::Idle
            }
            Stage::Line => Stage::Bend1,
            Stage::Bend1 => Stage::Bend2,
            // fertig → App schreibt den Undo-Schritt
            Stage::Bend2 | Stage::Idle => Stage::Idle,
        };
        if self.stage == Stage::Idle {
            self.btn = None;
        }
    }

    fn refresh(&mut self, ctx: &mut ToolCtx) {
        if let Some(btn) = self.btn {
            if self.stage != Stage::Idle && self.style != Some(Style::from_ctx(ctx, ShapeKind::Curve, btn)) {
                self.render(ctx);
            }
        }
    }

    fn finish(&mut self, _ctx: &mut ToolCtx) {
        self.stage = Stage::Idle;
        self.btn = None;
    }

    fn is_busy(&self) -> bool {
        self.stage != Stage::Idle
    }
}
