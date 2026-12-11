//! Statusleiste: Cursorposition, Bildgröße, Zoom.

use eframe::egui::{self, Align, Color32, Layout, Pos2, Rect, Sense, Stroke, Vec2};

use crate::app::{PaintApp, MAX_ZOOM, MIN_ZOOM};

const ICON: f32 = 14.0;
const ICON_COLOR: Color32 = Color32::from_gray(70);

pub fn show(app: &mut PaintApp, ctx: &egui::Context) {
    egui::TopBottomPanel::bottom("statusbar")
        .exact_height(24.0)
        .frame(egui::Frame::default().fill(Color32::from_gray(240)).inner_margin(egui::Margin::symmetric(8, 2)))
        .show(ctx, |ui| {
            ui.horizontal_centered(|ui| {
                // Cursorposition
                cursor_icon(ui);
                let pos = app.cursor_pos.map(|(x, y)| format!("{x}, {y}px")).unwrap_or_default();
                ui.add_sized([110.0, 18.0], egui::Label::new(pos).halign(Align::Min));
                ui.separator();

                // Größe der aktuellen Form / Auswahl
                selection_icon(ui);
                let sel = app.selection_size.map(|(w, h)| format!("{w} × {h}px")).unwrap_or_default();
                ui.add_sized([110.0, 18.0], egui::Label::new(sel).halign(Align::Min));
                ui.separator();

                // Bildgröße (während des Ziehens die neue Größe)
                size_icon(ui);
                let (w, h) = app
                    .resize_preview
                    .unwrap_or((app.canvas.width(), app.canvas.height()));
                ui.label(format!("{w} × {h}px"));

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.small_button("+").on_hover_text("Zoom in").clicked() {
                        app.zoom_in();
                    }
                    let mut z = app.zoom;
                    let slider = egui::Slider::new(&mut z, MIN_ZOOM..=MAX_ZOOM)
                        .logarithmic(true)
                        .show_value(false);
                    if ui.add(slider).changed() {
                        app.set_zoom(z);
                    }
                    if ui.small_button("−").on_hover_text("Zoom out").clicked() {
                        app.zoom_out();
                    }
                    ui.add_sized([52.0, 18.0], egui::Label::new(format_zoom(app.zoom)));
                    ui.separator();
                });
            });
        });
}

pub fn format_zoom(z: f32) -> String {
    let pct = z * 100.0;
    if (pct - pct.round()).abs() < 0.05 {
        format!("{:.0}%", pct)
    } else {
        format!("{:.1}%", pct)
    }
}

fn icon_rect(ui: &mut egui::Ui) -> Rect {
    let (r, _) = ui.allocate_exact_size(Vec2::splat(ICON), Sense::hover());
    r
}

/// Fadenkreuz-Symbol (selbst gezeichnet).
fn cursor_icon(ui: &mut egui::Ui) {
    let r = icon_rect(ui).shrink(1.0);
    let p = ui.painter();
    let s = Stroke::new(1.0_f32, ICON_COLOR);
    let c = r.center();
    p.line_segment([Pos2::new(r.left(), c.y), Pos2::new(c.x - 2.0, c.y)], s);
    p.line_segment([Pos2::new(c.x + 2.0, c.y), Pos2::new(r.right(), c.y)], s);
    p.line_segment([Pos2::new(c.x, r.top()), Pos2::new(c.x, c.y - 2.0)], s);
    p.line_segment([Pos2::new(c.x, c.y + 2.0), Pos2::new(c.x, r.bottom())], s);
}

/// Rahmen-mit-Ecke-Symbol für die Bildgröße.
fn size_icon(ui: &mut egui::Ui) {
    let r = icon_rect(ui).shrink(2.0);
    let p = ui.painter();
    p.rect_stroke(r, 0.0, Stroke::new(1.0_f32, ICON_COLOR), egui::StrokeKind::Inside);
    p.rect_filled(Rect::from_min_size(r.max - Vec2::splat(4.0), Vec2::splat(4.0)), 0.0, ICON_COLOR);
}

/// Gestricheltes Rechteck für die Auswahl-/Formgröße.
fn selection_icon(ui: &mut egui::Ui) {
    let r = icon_rect(ui).shrink(2.0);
    let pts = [r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom(), r.left_top()];
    ui.painter().extend(egui::Shape::dashed_line(&pts, Stroke::new(1.0_f32, ICON_COLOR), 2.0, 2.0));
}
