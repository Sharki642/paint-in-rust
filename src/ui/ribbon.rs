//! Ribbon mit Tabs File / Home / View.

use eframe::egui::{self, Color32, RichText};

use crate::app::{PaintApp, RibbonTab};
use crate::tools::ToolKind;
use crate::ui::palette;

const RIBBON_HEIGHT: f32 = 78.0;
const FILE_BLUE: Color32 = Color32::from_rgb(25, 121, 202);

pub fn show(app: &mut PaintApp, ctx: &egui::Context) {
    egui::TopBottomPanel::top("ribbon")
        .frame(egui::Frame::default().fill(Color32::from_rgb(245, 246, 247)).inner_margin(egui::Margin::symmetric(4, 2)))
        .show(ctx, |ui| {
            // Tab-Leiste
            ui.horizontal(|ui| {
                let file = egui::Button::new(RichText::new("  File  ").color(Color32::WHITE)).fill(FILE_BLUE);
                ui.add(file).on_hover_text("Kommt in Meilenstein 3");
                ui.selectable_value(&mut app.ribbon_tab, RibbonTab::Home, "Home");
                ui.selectable_value(&mut app.ribbon_tab, RibbonTab::View, "View");
            });
            ui.separator();

            ui.horizontal(|ui| {
                ui.set_height(RIBBON_HEIGHT);
                match app.ribbon_tab {
                    RibbonTab::Home => home_tab(app, ui),
                    RibbonTab::View => view_tab(app, ui),
                }
            });
        });
}

/// Eine Ribbon-Gruppe: Inhalt oben, grauer Titel unten, Trennlinie rechts.
fn group(ui: &mut egui::Ui, title: &str, body: impl FnOnce(&mut egui::Ui)) {
    ui.vertical(|ui| {
        ui.set_height(RIBBON_HEIGHT);
        ui.horizontal(|ui| body(ui));
        let rest = ui.available_height() - 18.0;
        if rest > 0.0 {
            ui.add_space(rest);
        }
        ui.label(RichText::new(title).small().color(Color32::from_gray(110)));
    });
    ui.separator();
}

fn placeholder(ui: &mut egui::Ui, name: &str) {
    group(ui, name, |ui| {
        ui.add_enabled(false, egui::Label::new("…"));
    });
}

fn home_tab(app: &mut PaintApp, ui: &mut egui::Ui) {
    placeholder(ui, "Clipboard");
    placeholder(ui, "Image");

    group(ui, "Tools", |ui| {
        egui::Grid::new("tools_grid").spacing([2.0, 2.0]).show(ui, |ui| {
            tool_button(app, ui, ToolKind::Pencil, "Pencil");
            tool_button(app, ui, ToolKind::Fill, "Fill");
            ui.add_enabled(false, egui::Button::new("A"));
            ui.end_row();
            tool_button(app, ui, ToolKind::Eraser, "Eraser");
            tool_button(app, ui, ToolKind::Picker, "Picker");
            ui.add_enabled(false, egui::Button::new("🔍"));
            ui.end_row();
        });
    });

    placeholder(ui, "Brushes");
    placeholder(ui, "Shapes");

    group(ui, "Size", |ui| {
        let kind = app.tool_kind;
        match app.settings.size_mut(kind) {
            Some(size) => {
                egui::ComboBox::from_id_salt("size")
                    .width(60.0)
                    .selected_text(format!("{size}px"))
                    .show_ui(ui, |ui| {
                        for &v in kind.sizes() {
                            ui.selectable_value(size, v, format!("{v}px"));
                        }
                    });
            }
            None => {
                ui.add_enabled(false, egui::Button::new("Size"));
            }
        }
    });

    group(ui, "Colors", |ui| palette::colors_group(ui, &mut app.colors, &mut app.palette));
}

fn tool_button(app: &mut PaintApp, ui: &mut egui::Ui, kind: ToolKind, text: &str) {
    if ui.selectable_label(app.tool_kind == kind, text).on_hover_text(kind.label()).clicked() {
        app.select_tool(kind);
    }
}

fn view_tab(app: &mut PaintApp, ui: &mut egui::Ui) {
    group(ui, "Zoom", |ui| {
        if ui.button("Zoom in").clicked() {
            app.zoom_in();
        }
        if ui.button("Zoom out").clicked() {
            app.zoom_out();
        }
        if ui.button("100%").clicked() {
            app.set_zoom(1.0);
        }
    });
    group(ui, "Show or hide", |ui| {
        ui.vertical(|ui| {
            ui.add_enabled(false, egui::Checkbox::new(&mut false, "Rulers"));
            ui.add_enabled(false, egui::Checkbox::new(&mut false, "Gridlines"));
            ui.checkbox(&mut app.show_statusbar, "Status bar");
        });
    });
}
