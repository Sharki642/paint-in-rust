//! Ribbon mit Tabs File / Home / View.

use eframe::egui::{self, Color32, RichText};

use crate::app::{Cmd, PaintApp, RibbonTab, RotOp};
use crate::io;
use crate::fonts;
use crate::tools::{shapes, text, BrushKind, ShapeKind, ToolKind};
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
                if app.tool_kind == ToolKind::Text {
                    let text_tab = RichText::new("Text").color(Color32::from_rgb(160, 100, 0));
                    ui.selectable_value(&mut app.ribbon_tab, RibbonTab::Text, text_tab);
                } else if app.ribbon_tab == RibbonTab::Text {
                    app.ribbon_tab = RibbonTab::Home;
                }

                // Schnellzugriff: Undo / Redo
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let redo = ui.add_enabled(app.history.can_redo(), egui::Button::new("Redo").small());
                    if redo.on_hover_text("Redo (Ctrl+Y)").clicked() {
                        app.pending_cmd = Some(Cmd::Redo);
                    }
                    let undo = ui.add_enabled(app.history.can_undo(), egui::Button::new("Undo").small());
                    if undo.on_hover_text("Undo (Ctrl+Z)").clicked() {
                        app.pending_cmd = Some(Cmd::Undo);
                    }
                });
            });
            ui.separator();

            ui.horizontal(|ui| {
                ui.set_height(RIBBON_HEIGHT);
                match app.ribbon_tab {
                    RibbonTab::Home => home_tab(app, ui),
                    RibbonTab::View => view_tab(app, ui),
                    RibbonTab::Text => text_tab(app, ui),
                }
            });
        });
}

fn file_menu(app: &mut PaintApp, ui: &mut egui::Ui) {
    ui.set_min_width(190.0);
    let mut item = |ui: &mut egui::Ui, text: &str, shortcut: &str, cmd: Cmd| {
        if ui.add(egui::Button::new(text).shortcut_text(shortcut)).clicked() {
            app.pending_cmd = Some(cmd);
            ui.close_menu();
        }
    };
    item(ui, "New", "Ctrl+N", Cmd::New);
    item(ui, "Open…", "Ctrl+O", Cmd::Open);
    item(ui, "Save", "Ctrl+S", Cmd::Save);
    ui.menu_button("Save as", |ui| {
        ui.set_min_width(160.0);
        for (i, (name, _)) in io::SAVE_FORMATS.iter().enumerate() {
            item(ui, name, "", Cmd::SaveAs(Some(i)));
        }
        ui.separator();
        item(ui, "Other formats…", "F12", Cmd::SaveAs(None));
    });
    ui.separator();
    item(ui, "Properties", "Ctrl+E", Cmd::Properties);
    ui.separator();
    item(ui, "Exit", "", Cmd::Exit);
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

fn home_tab(app: &mut PaintApp, ui: &mut egui::Ui) {
    group(ui, "Clipboard", |ui| clipboard_group(app, ui));
    group(ui, "Image", |ui| image_group(app, ui));

    group(ui, "Tools", |ui| {
        egui::Grid::new("tools_grid").spacing([2.0, 2.0]).show(ui, |ui| {
            tool_button(app, ui, ToolKind::Pencil, "Pencil");
            tool_button(app, ui, ToolKind::Fill, "Fill");
            tool_button(app, ui, ToolKind::Text, "A");
            ui.end_row();
            tool_button(app, ui, ToolKind::Eraser, "Eraser");
            tool_button(app, ui, ToolKind::Picker, "Picker");
            tool_button(app, ui, ToolKind::Magnifier, "🔍");
            ui.end_row();
        });
    });

    group(ui, "Brushes", |ui| brushes_group(app, ui));

    group(ui, "Shapes", |ui| shapes_group(app, ui));

    group(ui, "Size", |ui| {
        let kind = app.tool_kind;
        let sizes = app.settings.sizes_for(kind);
        match app.settings.size_mut(kind) {
            Some(size) => {
                egui::ComboBox::from_id_salt("size")
                    .width(60.0)
                    .selected_text(format!("{size}px"))
                    .show_ui(ui, |ui| {
                        for &v in sizes {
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

/// Menüeintrag, der einen Befehl auslöst und das Menü schließt.
fn cmd_item(app: &mut PaintApp, ui: &mut egui::Ui, text: &str, shortcut: &str, cmd: Cmd) {
    if ui.add(egui::Button::new(text).shortcut_text(shortcut)).clicked() {
        app.pending_cmd = Some(cmd);
        ui.close_menu();
    }
}

fn clipboard_group(app: &mut PaintApp, ui: &mut egui::Ui) {
    ui.menu_button("Paste ⏷", |ui| {
        ui.set_min_width(150.0);
        cmd_item(app, ui, "Paste", "Ctrl+V", Cmd::Paste);
        cmd_item(app, ui, "Paste from…", "", Cmd::PasteFrom);
    });
    ui.vertical(|ui| {
        let sel = app.has_selection();
        if ui.add_enabled(sel, egui::Button::new("Cut")).on_hover_text("Cut (Ctrl+X)").clicked() {
            app.pending_cmd = Some(Cmd::Cut);
        }
        if ui.add_enabled(sel, egui::Button::new("Copy")).on_hover_text("Copy (Ctrl+C)").clicked() {
            app.pending_cmd = Some(Cmd::Copy);
        }
    });
}

fn image_group(app: &mut PaintApp, ui: &mut egui::Ui) {
    let select_active = app.tool_kind == ToolKind::Select;
    let free = app.settings.select_freeform;
    let label = if select_active { "Select ⏷ (active)" } else { "Select ⏷" };
    ui.menu_button(label, |ui| {
        ui.set_min_width(190.0);
        ui.label(RichText::new("Selection shapes").small().color(Color32::GRAY));
        if ui.radio(select_active && !free, "Rectangular selection").clicked() {
            app.pending_cmd = Some(Cmd::SelectMode(false));
            ui.close_menu();
        }
        if ui.radio(select_active && free, "Free-form selection").clicked() {
            app.pending_cmd = Some(Cmd::SelectMode(true));
            ui.close_menu();
        }
        ui.separator();
        ui.label(RichText::new("Selection options").small().color(Color32::GRAY));
        cmd_item(app, ui, "Select all", "Ctrl+A", Cmd::SelectAll);
        cmd_item(app, ui, "Invert selection", "", Cmd::InvertSelection);
        cmd_item(app, ui, "Delete", "Del", Cmd::DeleteSelection);
        ui.checkbox(&mut app.settings.transparent_selection, "Transparent selection");
    });
    ui.vertical(|ui| {
        let sel = app.has_selection();
        if ui.add_enabled(sel, egui::Button::new("Crop")).on_hover_text("Crop (Ctrl+Shift+X)").clicked() {
            app.pending_cmd = Some(Cmd::Crop);
        }
        if ui.button("Resize").on_hover_text("Resize and skew (Ctrl+W)").clicked() {
            app.pending_cmd = Some(Cmd::ResizeDialog);
        }
        ui.menu_button("Rotate ⏷", |ui| {
            ui.set_min_width(160.0);
            for op in RotOp::ALL {
                if ui.button(op.label()).clicked() {
                    app.pending_cmd = Some(Cmd::Rotate(op));
                    ui.close_menu();
                }
            }
        });
    });
}

fn brushes_group(app: &mut PaintApp, ui: &mut egui::Ui) {
    let active = app.tool_kind == ToolKind::Brush;
    let label = format!("{} ⏷", app.settings.brush.label());
    let btn = egui::Button::new(label).selected(active);
    let resp = egui::menu::menu_custom_button(ui, btn, |ui| {
        ui.set_min_width(170.0);
        for k in BrushKind::ALL {
            if ui.radio(active && app.settings.brush == k, k.label()).clicked() {
                app.select_brush(k);
                ui.close_menu();
            }
        }
    });
    // Klick auf den Knopf selbst aktiviert den zuletzt gewählten Pinsel
    if resp.response.clicked() && !active {
        let b = app.settings.brush;
        app.select_brush(b);
    }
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

fn text_tab(app: &mut PaintApp, ui: &mut egui::Ui) {
    group(ui, "Clipboard", |ui| clipboard_group(app, ui));

    group(ui, "Font", |ui| {
        ui.vertical(|ui| {
            let st = &mut app.settings.text;
            ui.horizontal(|ui| {
                egui::ComboBox::from_id_salt("font_family")
                    .width(170.0)
                    .height(400.0)
                    .selected_text(st.family.clone())
                    .show_ui(ui, |ui| {
                        for f in fonts::families() {
                            ui.selectable_value(&mut st.family, f.clone(), f);
                        }
                    });
                egui::ComboBox::from_id_salt("font_size")
                    .width(50.0)
                    .selected_text(format!("{}", st.size_pt))
                    .show_ui(ui, |ui| {
                        for s in text::FONT_SIZES {
                            ui.selectable_value(&mut st.size_pt, s, format!("{s}"));
                        }
                    });
            });
            ui.horizontal(|ui| {
                ui.toggle_value(&mut st.bold, RichText::new(" B ").strong()).on_hover_text("Bold");
                ui.toggle_value(&mut st.italic, RichText::new(" I ").italics()).on_hover_text("Italic");
                ui.toggle_value(&mut st.underline, RichText::new(" U ").underline()).on_hover_text("Underline");
                ui.toggle_value(&mut st.strike, RichText::new(" S ").strikethrough()).on_hover_text("Strikethrough");
            });
        });
    });

    group(ui, "Background", |ui| {
        ui.vertical(|ui| {
            let st = &mut app.settings.text;
            ui.radio_value(&mut st.opaque, false, "Transparent");
            ui.radio_value(&mut st.opaque, true, "Opaque");
        });
    });

    group(ui, "Colors", |ui| palette::colors_group(ui, &mut app.colors, &mut app.palette));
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
            ui.checkbox(&mut app.show_rulers, "Rulers").on_hover_text("Ctrl+R");
            ui.checkbox(&mut app.show_grid, "Gridlines").on_hover_text("Ctrl+G");
            ui.checkbox(&mut app.show_statusbar, "Status bar");
        });
    });
    group(ui, "Display", |ui| {
        if ui.button("Full\nscreen").on_hover_text("Full screen (F11) – click or press any key to return").clicked() {
            app.enter_fullscreen(ui.ctx());
        }
        ui.checkbox(&mut app.show_thumbnail, "Thumbnail");
    });
}
