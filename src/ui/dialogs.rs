//! Modale Dialoge: „Änderungen speichern?“, Fehlermeldungen, Resize/Skew, Properties.

use eframe::egui::{self, RichText};

use crate::app::PaintApp;

/// Zustand des „Resize and Skew“-Dialogs.
pub struct ResizeDlg {
    base: (u32, u32),
    percent: bool,
    h: f32,
    v: f32,
    keep_aspect: bool,
    skew_h: f32,
    skew_v: f32,
}

impl ResizeDlg {
    pub fn new(base: (u32, u32)) -> Self {
        Self { base, percent: true, h: 100.0, v: 100.0, keep_aspect: true, skew_h: 0.0, skew_v: 0.0 }
    }

    fn target(&self) -> (u32, u32) {
        if self.percent {
            (
                (self.base.0 as f32 * self.h / 100.0).round().max(1.0) as u32,
                (self.base.1 as f32 * self.v / 100.0).round().max(1.0) as u32,
            )
        } else {
            (self.h.round().max(1.0) as u32, self.v.round().max(1.0) as u32)
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui) {
        ui.label(RichText::new("Resize").strong());
        ui.horizontal(|ui| {
            ui.label("By:");
            let (w, h) = self.target();
            if ui.radio(self.percent, "Percentage").clicked() && !self.percent {
                self.percent = true;
                self.h = w as f32 / self.base.0 as f32 * 100.0;
                self.v = h as f32 / self.base.1 as f32 * 100.0;
            }
            if ui.radio(!self.percent, "Pixels").clicked() && self.percent {
                self.percent = false;
                self.h = w as f32;
                self.v = h as f32;
            }
        });
        let max = if self.percent { 500.0 } else { 10000.0 };
        let ratio = self.base.1 as f32 / self.base.0 as f32;
        egui::Grid::new("resize_grid").num_columns(2).show(ui, |ui| {
            ui.label("Horizontal:");
            if ui.add(egui::DragValue::new(&mut self.h).range(1.0..=max).speed(1.0)).changed() && self.keep_aspect {
                self.v = if self.percent { self.h } else { (self.h * ratio).round() };
            }
            ui.end_row();
            ui.label("Vertical:");
            if ui.add(egui::DragValue::new(&mut self.v).range(1.0..=max).speed(1.0)).changed() && self.keep_aspect {
                self.h = if self.percent { self.v } else { (self.v / ratio).round() };
            }
            ui.end_row();
        });
        ui.checkbox(&mut self.keep_aspect, "Maintain aspect ratio");
        ui.add_space(8.0);
        ui.label(RichText::new("Skew (Degrees)").strong());
        egui::Grid::new("skew_grid").num_columns(2).show(ui, |ui| {
            ui.label("Horizontal:");
            ui.add(egui::DragValue::new(&mut self.skew_h).range(-89.0..=89.0).speed(1.0));
            ui.end_row();
            ui.label("Vertical:");
            ui.add(egui::DragValue::new(&mut self.skew_v).range(-89.0..=89.0).speed(1.0));
            ui.end_row();
        });
    }
}

/// Zustand des „Image Properties“-Dialogs.
pub struct PropsDlg {
    pub w: u32,
    pub h: u32,
}

/// OK/Cancel-Zeile. Some(true) = OK, Some(false) = Abbrechen.
fn ok_cancel(ui: &mut egui::Ui) -> Option<bool> {
    ui.add_space(10.0);
    let mut r = None;
    ui.horizontal(|ui| {
        if ui.button("OK").clicked() {
            r = Some(true);
        }
        if ui.button("Cancel").clicked() {
            r = Some(false);
        }
    });
    r
}

/// Tastenkürzel für den Hilfe-Dialog (F1).
const SHORTCUTS: &[(&str, &str)] = &[
    ("Ctrl+N / Ctrl+O / Ctrl+S", "New / Open / Save"),
    ("F12", "Save as"),
    ("Ctrl+E", "Image properties"),
    ("Ctrl+Z / Ctrl+Y", "Undo / Redo"),
    ("Ctrl+A", "Select all"),
    ("Ctrl+X / Ctrl+C / Ctrl+V", "Cut / Copy / Paste"),
    ("Del", "Delete selection"),
    ("Ctrl+Shift+X", "Crop"),
    ("Ctrl+W", "Resize and skew"),
    ("Enter / Esc", "Apply floating shape, selection or text"),
    ("Right click while drawing", "Cancel the stroke"),
    ("Shift + drag", "Square, circle, 45° line"),
    ("Ctrl+B / Ctrl+I / Ctrl+U", "Bold / Italic / Underline (text)"),
    ("Ctrl+PgUp / Ctrl+PgDn", "Zoom in / out"),
    ("Ctrl + mouse wheel", "Zoom"),
    ("Ctrl+R / Ctrl+G", "Rulers / Gridlines"),
    ("F11", "Full screen"),
    ("F1", "This list"),
];

pub fn show(app: &mut PaintApp, ctx: &egui::Context) {
    if app.show_help {
        let m = egui::Modal::new(egui::Id::new("help")).show(ctx, |ui| {
            ui.set_width(420.0);
            ui.heading("Keyboard shortcuts");
            ui.add_space(6.0);
            egui::Grid::new("shortcuts").num_columns(2).striped(true).spacing([16.0, 4.0]).show(ui, |ui| {
                for (k, what) in SHORTCUTS {
                    ui.label(RichText::new(*k).monospace());
                    ui.label(*what);
                    ui.end_row();
                }
            });
            ui.add_space(10.0);
            ui.button("Close").clicked()
        });
        if m.inner || m.should_close() {
            app.show_help = false;
        }
    }

    if let Some(dlg) = &mut app.resize_dlg {
        let m = egui::Modal::new(egui::Id::new("resize_dlg")).show(ctx, |ui| {
            ui.set_width(280.0);
            ui.heading("Resize and Skew");
            ui.add_space(6.0);
            dlg.ui(ui);
            ok_cancel(ui)
        });
        let answer = m.inner.or(m.should_close().then_some(false));
        if let Some(ok) = answer {
            let (w, h) = dlg.target();
            let (sh, sv) = (dlg.skew_h, dlg.skew_v);
            app.resize_dlg = None;
            if ok {
                app.apply_resize(w, h, sh, sv);
            }
        }
    }

    if let Some(dlg) = &mut app.props_dlg {
        let m = egui::Modal::new(egui::Id::new("props_dlg")).show(ctx, |ui| {
            ui.set_width(260.0);
            ui.heading("Image Properties");
            ui.add_space(6.0);
            egui::Grid::new("props_grid").num_columns(2).show(ui, |ui| {
                ui.label("Width (px):");
                ui.add(egui::DragValue::new(&mut dlg.w).range(1..=10000));
                ui.end_row();
                ui.label("Height (px):");
                ui.add(egui::DragValue::new(&mut dlg.h).range(1..=10000));
                ui.end_row();
            });
            ok_cancel(ui)
        });
        let answer = m.inner.or(m.should_close().then_some(false));
        if let Some(ok) = answer {
            let (w, h) = (dlg.w, dlg.h);
            app.props_dlg = None;
            if ok {
                app.apply_properties(w, h);
            }
        }
    }

    if app.confirm.is_some() {
        let name = app.file_name();
        let mut answer: Option<Option<bool>> = None;
        let modal = egui::Modal::new(egui::Id::new("confirm_save")).show(ctx, |ui| {
            ui.set_width(340.0);
            ui.heading("Paint");
            ui.add_space(6.0);
            ui.label(RichText::new(format!("Do you want to save changes to {name}?")).size(15.0));
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                if ui.button("Save").clicked() {
                    answer = Some(Some(true));
                }
                if ui.button("Don't Save").clicked() {
                    answer = Some(Some(false));
                }
                if ui.button("Cancel").clicked() {
                    answer = Some(None);
                }
            });
        });
        if modal.should_close() && answer.is_none() {
            answer = Some(None); // Esc / Klick daneben = Abbrechen
        }
        if let Some(a) = answer {
            app.answer_confirm(a);
        }
    }

    if let Some(msg) = app.error.clone() {
        let modal = egui::Modal::new(egui::Id::new("error")).show(ctx, |ui| {
            ui.set_width(340.0);
            ui.heading("Paint");
            ui.add_space(6.0);
            ui.label(msg);
            ui.add_space(12.0);
            ui.button("OK").clicked()
        });
        if modal.inner || modal.should_close() {
            app.error = None;
        }
    }
}
