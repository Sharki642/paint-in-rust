//! Ribbon im Stil von Paint (Windows 7/10): Schnellzugriff, Tabs File/Home/View(/Text),
//! Gruppen mit großen und kleinen Icon-Knöpfen. Alle Icons sind selbst gezeichnet (`icons.rs`).

use eframe::egui::{self, Align2, Color32, FontId, Id, PopupCloseBehavior, Rect, Response, RichText, Sense, Stroke, StrokeKind, Vec2};

use crate::app::{Cmd, PaintApp, RibbonTab, RotOp};
use crate::fonts;
use crate::io;
use crate::tools::{shapes, text, BrushKind, ShapeKind, ToolKind};
use crate::ui::icons::{self, Icon};
use crate::ui::palette;

const BODY_H: f32 = 86.0;
const TITLE_H: f32 = 15.0;
const FILE_BLUE: Color32 = Color32::from_rgb(25, 121, 202);
const BODY_BG: Color32 = Color32::from_rgb(245, 246, 247);
const LINE: Color32 = Color32::from_rgb(218, 219, 220);
const TITLE: Color32 = Color32::from_rgb(110, 110, 110);
pub const HOVER_BG: Color32 = Color32::from_rgb(229, 241, 251);
pub const HOVER_LINE: Color32 = Color32::from_rgb(204, 228, 247);
pub const SEL_BG: Color32 = Color32::from_rgb(204, 232, 255);
pub const SEL_LINE: Color32 = Color32::from_rgb(153, 209, 255);

pub fn show(app: &mut PaintApp, ctx: &egui::Context) {
    // Tab-Leiste mit Schnellzugriff
    egui::TopBottomPanel::top("ribbon_tabs")
        .exact_height(26.0)
        .frame(egui::Frame::default().fill(Color32::WHITE).inner_margin(egui::Margin { left: 0, right: 6, top: 2, bottom: 0 }))
        .show(ctx, |ui| tab_row(app, ui));

    egui::TopBottomPanel::top("ribbon_body")
        .exact_height(BODY_H + 8.0)
        .frame(
            egui::Frame::default()
                .fill(BODY_BG)
                .stroke(Stroke::new(1.0_f32, LINE))
                .inner_margin(egui::Margin { left: 4, right: 4, top: 3, bottom: 3 }),
        )
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                match app.ribbon_tab {
                    RibbonTab::Home => home_tab(app, ui),
                    RibbonTab::View => view_tab(app, ui),
                    RibbonTab::Text => text_tab(app, ui),
                }
            });
        });
}

// ---------------------------------------------------------------------------
// Tabs & Schnellzugriff
// ---------------------------------------------------------------------------

fn tab_row(app: &mut PaintApp, ui: &mut egui::Ui) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;

        // File: blauer Tab mit Menü
        let (r, resp) = ui.allocate_exact_size(Vec2::new(56.0, 24.0), Sense::click());
        let fill = if resp.hovered() { Color32::from_rgb(41, 140, 225) } else { FILE_BLUE };
        ui.painter().rect_filled(r, 0.0, fill);
        ui.painter().text(r.center(), Align2::CENTER_CENTER, "File", FontId::proportional(13.0), Color32::WHITE);
        let id = Id::new("file_menu");
        if resp.clicked() {
            ui.memory_mut(|m| m.toggle_popup(id));
        }
        egui::popup_below_widget(ui, id, &resp, PopupCloseBehavior::CloseOnClick, |ui| file_menu(app, ui));

        ui.add_space(4.0);
        tab(ui, &mut app.ribbon_tab, RibbonTab::Home, "Home", None);
        tab(ui, &mut app.ribbon_tab, RibbonTab::View, "View", None);
        if app.tool_kind == ToolKind::Text {
            tab(ui, &mut app.ribbon_tab, RibbonTab::Text, "Text", Some(Color32::from_rgb(176, 112, 0)));
        } else if app.ribbon_tab == RibbonTab::Text {
            app.ribbon_tab = RibbonTab::Home;
        }

        // Schnellzugriff rechts: Speichern, Rückgängig, Wiederholen
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            if icon_button(ui, Icon::Redo, "Redo (Ctrl+Y)", false, app.history.can_redo()).clicked() {
                app.pending_cmd = Some(Cmd::Redo);
            }
            if icon_button(ui, Icon::Undo, "Undo (Ctrl+Z)", false, app.history.can_undo()).clicked() {
                app.pending_cmd = Some(Cmd::Undo);
            }
            if icon_button(ui, Icon::Save, "Save (Ctrl+S)", false, true).clicked() {
                app.pending_cmd = Some(Cmd::Save);
            }
        });
    });
}

/// Ein Tab-Reiter; der aktive ist hell hinterlegt und mit dem Ribbon verbunden.
fn tab(ui: &mut egui::Ui, current: &mut RibbonTab, value: RibbonTab, label: &str, accent: Option<Color32>) {
    let font = FontId::proportional(13.0);
    let w = ui.painter().layout_no_wrap(label.into(), font.clone(), Color32::BLACK).size().x + 26.0;
    let (r, resp) = ui.allocate_exact_size(Vec2::new(w, 24.0), Sense::click());
    let p = ui.painter();
    let active = *current == value;
    if active {
        p.rect_filled(r, 0.0, BODY_BG);
        p.line_segment([r.left_bottom(), r.left_top()], Stroke::new(1.0_f32, LINE));
        p.line_segment([r.left_top(), r.right_top()], Stroke::new(1.0_f32, LINE));
        p.line_segment([r.right_top(), r.right_bottom()], Stroke::new(1.0_f32, LINE));
    } else if resp.hovered() {
        p.rect_filled(r.shrink(1.0), 0.0, HOVER_BG);
    }
    if let Some(c) = accent {
        p.rect_filled(Rect::from_min_size(r.left_top(), Vec2::new(r.width(), 3.0)), 0.0, c);
    }
    let col = accent.unwrap_or(if active { Color32::from_gray(20) } else { Color32::from_gray(70) });
    p.text(r.center(), Align2::CENTER_CENTER, label, font, col);
    if resp.clicked() {
        *current = value;
    }
}

fn file_menu(app: &mut PaintApp, ui: &mut egui::Ui) {
    ui.set_min_width(210.0);
    let mut item = |ui: &mut egui::Ui, text: &str, shortcut: &str, cmd: Cmd| {
        if ui.add(egui::Button::new(text).shortcut_text(shortcut)).clicked() {
            app.pending_cmd = Some(cmd);
        }
    };
    item(ui, "New", "Ctrl+N", Cmd::New);
    item(ui, "Open…", "Ctrl+O", Cmd::Open);
    item(ui, "Save", "Ctrl+S", Cmd::Save);
    ui.separator();
    ui.label(RichText::new("Save as").small().color(TITLE));
    for (i, (name, _)) in io::SAVE_FORMATS.iter().enumerate() {
        item(ui, &format!("   {name}"), "", Cmd::SaveAs(Some(i)));
    }
    item(ui, "   Other formats…", "F12", Cmd::SaveAs(None));
    ui.separator();
    item(ui, "Properties", "Ctrl+E", Cmd::Properties);
    item(ui, "Keyboard shortcuts", "F1", Cmd::Help);
    ui.separator();
    item(ui, "Exit", "Alt+F4", Cmd::Exit);
}

// ---------------------------------------------------------------------------
// Bausteine: Gruppe, Knöpfe, Aufklapp-Menüs
// ---------------------------------------------------------------------------

/// Ribbon-Gruppe: Inhalt oben, Titel zentriert unten, Trennlinie rechts.
fn group(ui: &mut egui::Ui, title: &str, body: impl FnOnce(&mut egui::Ui)) {
    let resp = ui.vertical(|ui| {
        ui.set_height(BODY_H);
        let top = ui.horizontal_top(|ui| {
            ui.set_min_height(BODY_H - TITLE_H - 2.0);
            body(ui);
        });
        let title_w = ui.painter().layout_no_wrap(title.into(), FontId::proportional(11.0), TITLE).size().x;
        let w = top.response.rect.width().max(title_w + 8.0);
        let (r, _) = ui.allocate_exact_size(Vec2::new(w, TITLE_H), Sense::hover());
        ui.painter().text(r.center(), Align2::CENTER_CENTER, title, FontId::proportional(11.0), TITLE);
    });
    let r = resp.response.rect;
    ui.add_space(3.0);
    let x = ui.cursor().left();
    ui.painter().line_segment(
        [egui::pos2(x, r.top() + 2.0), egui::pos2(x, r.bottom() - 2.0)],
        Stroke::new(1.0_f32, LINE),
    );
    ui.add_space(4.0);
}

/// Hintergrund für Hover/Auswahl wie im Original (hellblau).
fn paint_state(ui: &egui::Ui, r: Rect, hovered: bool, selected: bool) {
    let p = ui.painter();
    if selected {
        p.rect(r, 0.0, SEL_BG, Stroke::new(1.0_f32, SEL_LINE), StrokeKind::Inside);
    } else if hovered {
        p.rect(r, 0.0, HOVER_BG, Stroke::new(1.0_f32, HOVER_LINE), StrokeKind::Inside);
    }
}

/// Ausgegraute Darstellung: halbtransparent übermalen.
fn paint_disabled(ui: &egui::Ui, r: Rect) {
    ui.painter().rect_filled(r, 0.0, Color32::from_rgba_unmultiplied(245, 246, 247, 170));
}

/// Kleiner Icon-Knopf (22×22).
fn icon_button(ui: &mut egui::Ui, icon: Icon, tip: &str, selected: bool, enabled: bool) -> Response {
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (r, resp) = ui.allocate_exact_size(Vec2::splat(22.0), sense);
    paint_state(ui, r, resp.hovered() && enabled, selected);
    icons::paint(ui.painter(), icon, r.shrink(3.0));
    if !enabled {
        paint_disabled(ui, r);
    }
    resp.on_hover_text(tip)
}

/// Kleiner Knopf mit Icon und Text (eine Zeile).
fn small_button(ui: &mut egui::Ui, icon: Icon, label: &str, selected: bool, enabled: bool) -> Response {
    let font = FontId::proportional(12.0);
    let tw = ui.painter().layout_no_wrap(label.into(), font.clone(), Color32::BLACK).size().x;
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (r, resp) = ui.allocate_exact_size(Vec2::new(tw + 28.0, 22.0), sense);
    paint_state(ui, r, resp.hovered() && enabled, selected);
    let ir = Rect::from_min_size(r.min + Vec2::new(3.0, 3.0), Vec2::splat(16.0));
    icons::paint(ui.painter(), icon, ir);
    ui.painter().text(egui::pos2(ir.right() + 5.0, r.center().y), Align2::LEFT_CENTER, label, font, Color32::from_gray(30));
    if !enabled {
        paint_disabled(ui, r);
    }
    resp
}

/// Großer Knopf: Icon 32×32 oben, Beschriftung darunter. Mit `split` ist der untere Teil
/// ein eigener Klickbereich (für das Aufklapp-Menü „⏷“). Rückgabe: (oben, unten).
fn big_button(ui: &mut egui::Ui, icon: Icon, label: &str, selected: bool, split: bool) -> (Response, Response) {
    let font = FontId::proportional(12.0);
    let text = if split { format!("{label} ⏷") } else { label.to_string() };
    let tw = ui.painter().layout_no_wrap(text.clone(), font.clone(), Color32::BLACK).size().x;
    let size = Vec2::new((tw + 10.0).max(46.0), BODY_H - TITLE_H - 4.0);
    let (r, _) = ui.allocate_exact_size(size, Sense::hover());
    let top_r = Rect::from_min_max(r.min, egui::pos2(r.right(), r.top() + 42.0));
    let bottom_r = Rect::from_min_max(egui::pos2(r.left(), top_r.bottom()), r.max);
    let id = ui.id().with(("big", label));
    let top = ui.interact(top_r, id.with("top"), Sense::click());
    let bottom = ui.interact(bottom_r, id.with("bottom"), Sense::click());
    let hovered = top.hovered() || bottom.hovered();
    paint_state(ui, r, hovered && !split, selected);
    if split && hovered {
        // geteilter Knopf: beide Hälften getrennt hervorheben
        paint_state(ui, top_r, top.hovered(), false);
        paint_state(ui, bottom_r, bottom.hovered(), false);
        ui.painter().rect_stroke(r, 0.0, Stroke::new(1.0_f32, HOVER_LINE), StrokeKind::Inside);
    }
    let ir = Rect::from_center_size(top_r.center() + Vec2::new(0.0, 2.0), Vec2::splat(32.0));
    icons::paint(ui.painter(), icon, ir);
    ui.painter().text(
        egui::pos2(bottom_r.center().x, bottom_r.top() + 9.0),
        Align2::CENTER_CENTER,
        text,
        font,
        Color32::from_gray(30),
    );
    let (top, bottom) = (top.on_hover_text(label), bottom.on_hover_text(label));
    if split {
        (top, bottom)
    } else {
        (top.clone().union(bottom.clone()), bottom)
    }
}

/// Aufklapp-Menü unter `anchor`, geöffnet über `toggle`.
fn dropdown<R>(ui: &mut egui::Ui, name: &str, toggle: &Response, anchor: &Response, body: impl FnOnce(&mut egui::Ui) -> R) -> Option<R> {
    let id = Id::new(("dropdown", name));
    if toggle.clicked() {
        ui.memory_mut(|m| m.toggle_popup(id));
    }
    egui::popup_below_widget(ui, id, anchor, PopupCloseBehavior::CloseOnClickOutside, body)
}

fn close_popups(ui: &mut egui::Ui) {
    ui.memory_mut(|m| m.close_popup());
}

/// Menüeintrag, der einen Befehl auslöst und das Menü schließt.
fn cmd_item(app: &mut PaintApp, ui: &mut egui::Ui, text: &str, shortcut: &str, cmd: Cmd) {
    if ui.add(egui::Button::new(text).shortcut_text(shortcut)).clicked() {
        app.pending_cmd = Some(cmd);
        close_popups(ui);
    }
}

// ---------------------------------------------------------------------------
// Home
// ---------------------------------------------------------------------------

fn home_tab(app: &mut PaintApp, ui: &mut egui::Ui) {
    group(ui, "Clipboard", |ui| clipboard_group(app, ui));
    group(ui, "Image", |ui| image_group(app, ui));
    group(ui, "Tools", |ui| tools_group(app, ui));
    group(ui, "Brushes", |ui| brushes_group(app, ui));
    group(ui, "Shapes", |ui| shapes_group(app, ui));
    group(ui, "Size", |ui| size_group(app, ui));
    group(ui, "Colors", |ui| colors_group(app, ui));
}

fn clipboard_group(app: &mut PaintApp, ui: &mut egui::Ui) {
    let (top, bottom) = big_button(ui, Icon::Paste, "Paste", false, true);
    if top.clicked() {
        app.pending_cmd = Some(Cmd::Paste);
    }
    dropdown(ui, "paste", &bottom, &bottom, |ui| {
        ui.set_min_width(150.0);
        cmd_item(app, ui, "Paste", "Ctrl+V", Cmd::Paste);
        cmd_item(app, ui, "Paste from…", "", Cmd::PasteFrom);
    });
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 2.0;
        let sel = app.has_selection();
        if small_button(ui, Icon::Cut, "Cut", false, sel).on_hover_text("Cut (Ctrl+X)").clicked() {
            app.pending_cmd = Some(Cmd::Cut);
        }
        if small_button(ui, Icon::Copy, "Copy", false, sel).on_hover_text("Copy (Ctrl+C)").clicked() {
            app.pending_cmd = Some(Cmd::Copy);
        }
    });
}

fn image_group(app: &mut PaintApp, ui: &mut egui::Ui) {
    let active = app.tool_kind == ToolKind::Select;
    let free = app.settings.select_freeform;
    let (top, bottom) = big_button(ui, Icon::Select, "Select", active, true);
    if top.clicked() {
        app.pending_cmd = Some(Cmd::SelectMode(free));
    }
    dropdown(ui, "select", &bottom, &bottom, |ui| {
        ui.set_min_width(200.0);
        ui.label(RichText::new("Selection shapes").small().color(TITLE));
        if ui.radio(active && !free, "Rectangular selection").clicked() {
            app.pending_cmd = Some(Cmd::SelectMode(false));
            close_popups(ui);
        }
        if ui.radio(active && free, "Free-form selection").clicked() {
            app.pending_cmd = Some(Cmd::SelectMode(true));
            close_popups(ui);
        }
        ui.separator();
        ui.label(RichText::new("Selection options").small().color(TITLE));
        cmd_item(app, ui, "Select all", "Ctrl+A", Cmd::SelectAll);
        cmd_item(app, ui, "Invert selection", "", Cmd::InvertSelection);
        cmd_item(app, ui, "Delete", "Del", Cmd::DeleteSelection);
        ui.checkbox(&mut app.settings.transparent_selection, "Transparent selection");
    });
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 2.0;
        let sel = app.has_selection();
        if small_button(ui, Icon::Crop, "Crop", false, sel).on_hover_text("Crop (Ctrl+Shift+X)").clicked() {
            app.pending_cmd = Some(Cmd::Crop);
        }
        if small_button(ui, Icon::Resize, "Resize", false, true).on_hover_text("Resize and skew (Ctrl+W)").clicked() {
            app.pending_cmd = Some(Cmd::ResizeDialog);
        }
        let rot = small_button(ui, Icon::Rotate, "Rotate ⏷", false, true);
        dropdown(ui, "rotate", &rot, &rot, |ui| {
            ui.set_min_width(170.0);
            for op in RotOp::ALL {
                if ui.button(op.label()).clicked() {
                    app.pending_cmd = Some(Cmd::Rotate(op));
                    close_popups(ui);
                }
            }
        });
    });
}

fn tools_group(app: &mut PaintApp, ui: &mut egui::Ui) {
    egui::Grid::new("tools_grid").spacing([1.0, 1.0]).show(ui, |ui| {
        for (i, (kind, icon)) in [
            (ToolKind::Pencil, Icon::Pencil),
            (ToolKind::Fill, Icon::Fill),
            (ToolKind::Text, Icon::Text),
            (ToolKind::Eraser, Icon::Eraser),
            (ToolKind::Picker, Icon::Picker),
            (ToolKind::Magnifier, Icon::Magnifier),
        ]
        .into_iter()
        .enumerate()
        {
            if icon_button(ui, icon, kind.label(), app.tool_kind == kind, true).clicked() {
                app.select_tool(kind);
            }
            if i == 2 {
                ui.end_row();
            }
        }
    });
}

fn brushes_group(app: &mut PaintApp, ui: &mut egui::Ui) {
    let active = app.tool_kind == ToolKind::Brush;
    let (top, bottom) = big_button(ui, Icon::Brush, "Brushes", active, true);
    if top.clicked() {
        let b = app.settings.brush;
        app.select_brush(b);
    }
    dropdown(ui, "brushes", &bottom, &bottom, |ui| {
        ui.set_min_width(180.0);
        for k in BrushKind::ALL {
            if ui.radio(active && app.settings.brush == k, k.label()).clicked() {
                app.select_brush(k);
                close_popups(ui);
            }
        }
    });
}

fn shapes_group(app: &mut PaintApp, ui: &mut egui::Ui) {
    // Galerie mit Rahmen: 3 Zeilen à 8 Formen
    egui::Frame::default().fill(Color32::WHITE).stroke(Stroke::new(1.0_f32, LINE)).inner_margin(2.0).show(ui, |ui| {
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing = egui::vec2(0.0, 0.0);
            for row in ShapeKind::ALL.chunks(8) {
                ui.horizontal(|ui| {
                    for &k in row {
                        let selected = app.tool_kind == ToolKind::Shape && app.settings.shape == k;
                        let (rect, resp) = ui.allocate_exact_size(egui::vec2(20.0, 20.0), Sense::click());
                        paint_state(ui, rect, resp.hovered(), selected);
                        shapes::paint_icon(ui.painter(), k, rect, Color32::from_gray(40));
                        if resp.on_hover_text(k.label()).clicked() {
                            app.select_shape(k);
                        }
                    }
                });
            }
        });
    });

    // Outline / Fill
    let enabled = app.tool_kind == ToolKind::Shape;
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 2.0;
        let o = small_button(ui, Icon::Outline, "Outline ⏷", false, enabled);
        dropdown(ui, "outline", &o, &o, |ui| {
            ui.set_min_width(130.0);
            if ui.radio(!app.settings.outline, "No outline").clicked() {
                app.settings.outline = false;
                close_popups(ui);
            }
            if ui.radio(app.settings.outline, "Solid color").clicked() {
                app.settings.outline = true;
                close_popups(ui);
            }
        });
        let f = small_button(ui, Icon::ShapeFill, "Fill ⏷", false, enabled);
        dropdown(ui, "fill", &f, &f, |ui| {
            ui.set_min_width(130.0);
            if ui.radio(!app.settings.fill, "No fill").clicked() {
                app.settings.fill = false;
                close_popups(ui);
            }
            if ui.radio(app.settings.fill, "Solid color").clicked() {
                app.settings.fill = true;
                close_popups(ui);
            }
        });
    });
}

/// „Size“ wie im Original: Menü mit Linien in der jeweiligen Stärke.
fn size_group(app: &mut PaintApp, ui: &mut egui::Ui) {
    let kind = app.tool_kind;
    let sizes = app.settings.sizes_for(kind);
    let (top, _) = big_button(ui, Icon::Size, "Size", false, false);
    if sizes.is_empty() {
        paint_disabled(ui, top.rect);
        return;
    }
    dropdown(ui, "size", &top, &top, |ui| {
        ui.set_width(130.0);
        let Some(size) = app.settings.size_mut(kind) else { return };
        for &v in sizes {
            let (r, resp) = ui.allocate_exact_size(Vec2::new(126.0, (v as f32).max(4.0) + 10.0), Sense::click());
            paint_state(ui, r, resp.hovered(), *size == v);
            let y = r.center().y;
            ui.painter().line_segment(
                [egui::pos2(r.left() + 8.0, y), egui::pos2(r.right() - 34.0, y)],
                Stroke::new(v as f32, Color32::BLACK),
            );
            ui.painter().text(egui::pos2(r.right() - 6.0, y), Align2::RIGHT_CENTER, format!("{v}px"), FontId::proportional(11.0), TITLE);
            if resp.clicked() {
                *size = v;
                close_popups(ui);
            }
        }
    });
}

fn colors_group(app: &mut PaintApp, ui: &mut egui::Ui) {
    palette::colors_group(ui, &mut app.colors, &mut app.palette);
}

// ---------------------------------------------------------------------------
// Text (Kontext-Tab)
// ---------------------------------------------------------------------------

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
                ui.toggle_value(&mut st.bold, RichText::new(" B ").strong()).on_hover_text("Bold (Ctrl+B)");
                ui.toggle_value(&mut st.italic, RichText::new(" I ").italics()).on_hover_text("Italic (Ctrl+I)");
                ui.toggle_value(&mut st.underline, RichText::new(" U ").underline()).on_hover_text("Underline (Ctrl+U)");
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

    group(ui, "Colors", |ui| colors_group(app, ui));
}

// ---------------------------------------------------------------------------
// View
// ---------------------------------------------------------------------------

fn view_tab(app: &mut PaintApp, ui: &mut egui::Ui) {
    group(ui, "Zoom", |ui| {
        if big_button(ui, Icon::ZoomIn, "Zoom in", false, false).0.on_hover_text("Ctrl+PgUp").clicked() {
            app.zoom_in();
        }
        if big_button(ui, Icon::ZoomOut, "Zoom out", false, false).0.on_hover_text("Ctrl+PgDn").clicked() {
            app.zoom_out();
        }
        if big_button(ui, Icon::Zoom100, "100%", false, false).0.clicked() {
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
        let (b, _) = big_button(ui, Icon::FullScreen, "Full screen", false, false);
        if b.on_hover_text("F11 – click or press any key to return").clicked() {
            app.enter_fullscreen(ui.ctx());
        }
        ui.vertical(|ui| {
            ui.checkbox(&mut app.show_thumbnail, "Thumbnail");
        });
    });
}
