//! Ribbon mit Tabs File / Home / View.

use eframe::egui::{self, Color32, RichText};

use crate::app::{FileCmd, PaintApp, RibbonTab};
use crate::io;
use crate::tools::{shapes, ShapeKind, ToolKind};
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
                egui::menu::menu_custom_button(ui, file, |ui| file_menu(app, ui));
                ui.selectable_value(&mut app.ribbon_tab, RibbonTab::Home, "Home");
                ui.selectable_value(&mut app.ribbon_tab, RibbonTab::View, "View");

                // Schnellzugriff: Undo / Redo
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let redo = ui.add_enabled(app.history.can_redo(), egui::Button::new("Redo").small());
                    if redo.on_hover_text("Redo (Ctrl+Y)").clicked() {
                        app.pending_cmd = Some(FileCmd::Redo);
                    }
                    let undo = ui.add_enabled(app.history.can_undo(), egui::Button::new("Undo").small());
                    if undo.on_hover_text("Undo (Ctrl+Z)").clicked() {
                        app.pending_cmd = Some(FileCmd::Undo);
                    }
                });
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

fn file_menu(app: &mut PaintApp, ui: &mut egui::Ui) {
    ui.set_min_width(190.0);
    let mut item = |ui: &mut egui::Ui, text: &str, shortcut: &str, cmd: FileCmd| {
        if ui.add(egui::Button::new(text).shortcut_text(shortcut)).clicked() {
            app.pending_cmd = Some(cmd);
            ui.close_menu();
        }
    };
    item(ui, "New", "Ctrl+N", FileCmd::New);
    item(ui, "Open…", "Ctrl+O", FileCmd::Open);
    item(ui, "Save", "Ctrl+S", FileCmd::Save);
    ui.menu_button("Save as", |ui| {
        ui.set_min_width(160.0);
        for (i, (name, _)) in io::SAVE_FORMATS.iter().enumerate() {
            item(ui, name, "", FileCmd::SaveAs(Some(i)));
        }
        ui.separator();
        item(ui, "Other formats…", "F12", FileCmd::SaveAs(None));
    });
    ui.separator();
    item(ui, "Exit", "", FileCmd::Exit);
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

    group(ui, "Shapes", |ui| shapes_group(app, ui));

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

fn shapes_group(app: &mut PaintApp, ui: &mut egui::Ui) {
    // Galerie: 3 Zeilen à 8 Formen, Symbole selbst gezeichnet
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(1.0, 1.0);
        for row in ShapeKind::ALL.chunks(8) {
            ui.horizontal(|ui| {
                for &k in row {
                    let selected = app.tool_kind == ToolKind::Shape && app.settings.shape == k;
                    let (rect, resp) = ui.allocate_exact_size(egui::vec2(20.0, 20.0), egui::Sense::click());
                    let p = ui.painter();
                    if selected {
                        p.rect(rect, 0.0, Color32::from_rgb(201, 224, 247), egui::Stroke::new(1.0_f32, Color32::from_rgb(98, 162, 228)), egui::StrokeKind::Inside);
                    } else if resp.hovered() {
                        p.rect_filled(rect, 0.0, Color32::from_rgb(229, 241, 251));
                    }
                    shapes::paint_icon(p, k, rect, Color32::from_gray(40));
                    if resp.on_hover_text(k.label()).clicked() {
                        app.select_shape(k);
                    }
                }
            });
        }
    });

    // Outline / Fill
    let enabled = app.tool_kind == ToolKind::Shape;
    ui.vertical(|ui| {
        ui.add_enabled_ui(enabled, |ui| {
            let s = &mut app.settings;
            egui::ComboBox::from_id_salt("outline")
                .width(90.0)
                .selected_text(if s.outline { "Outline: Solid" } else { "Outline: None" })
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut s.outline, false, "No outline");
                    ui.selectable_value(&mut s.outline, true, "Solid color");
                });
            egui::ComboBox::from_id_salt("fill")
                .width(90.0)
                .selected_text(if s.fill { "Fill: Solid" } else { "Fill: None" })
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut s.fill, false, "No fill");
                    ui.selectable_value(&mut s.fill, true, "Solid color");
                });
        });
    });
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
