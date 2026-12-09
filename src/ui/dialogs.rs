//! Modale Dialoge: „Änderungen speichern?“ und Fehlermeldungen.

use eframe::egui::{self, RichText};

use crate::app::PaintApp;

pub fn show(app: &mut PaintApp, ctx: &egui::Context) {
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
