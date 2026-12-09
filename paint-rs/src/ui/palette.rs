//! Farbgruppe im Ribbon: Color 1/2, 20 Grundfarben, 10 eigene Farben, „Edit colors“.

use eframe::egui::{self, Color32, Response, RichText, Sense, Stroke, StrokeKind, Vec2};

use crate::canvas::Rgba;
use crate::tools::Colors;

const BASIC: [Rgba; 20] = [
    // Zeile 1
    [0, 0, 0, 255],
    [127, 127, 127, 255],
    [136, 0, 21, 255],
    [237, 28, 36, 255],
    [255, 127, 39, 255],
    [255, 242, 0, 255],
    [34, 177, 76, 255],
    [0, 162, 232, 255],
    [63, 72, 204, 255],
    [163, 73, 164, 255],
    // Zeile 2
    [255, 255, 255, 255],
    [195, 195, 195, 255],
    [185, 122, 87, 255],
    [255, 174, 201, 255],
    [255, 201, 14, 255],
    [239, 228, 176, 255],
    [181, 230, 29, 255],
    [153, 217, 234, 255],
    [112, 146, 190, 255],
    [200, 191, 231, 255],
];

const SELECT_BLUE: Color32 = Color32::from_rgb(98, 162, 228);

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Slot {
    One,
    Two,
}

pub struct PaletteUi {
    pub active: Slot,
    custom: [Option<Rgba>; 10],
    next_custom: usize,
    edit_open: bool,
    edit_color: Color32,
}

impl Default for PaletteUi {
    fn default() -> Self {
        Self { active: Slot::One, custom: [None; 10], next_custom: 0, edit_open: false, edit_color: Color32::BLACK }
    }
}

fn to_c32(c: Rgba) -> Color32 {
    Color32::from_rgba_unmultiplied(c[0], c[1], c[2], c[3])
}

fn set_slot(colors: &mut Colors, slot: Slot, c: Rgba) {
    match slot {
        Slot::One => colors.color1 = c,
        Slot::Two => colors.color2 = c,
    }
}

/// Ein Farbfeld. `None` = leeres Feld (eigene Farben).
fn swatch(ui: &mut egui::Ui, color: Option<Rgba>, size: f32, selected: bool) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size), Sense::click());
    let p = ui.painter();
    let border = if selected || resp.hovered() { SELECT_BLUE } else { Color32::from_gray(160) };
    p.rect(rect, 0.0, Color32::WHITE, Stroke::new(1.0_f32, border), StrokeKind::Inside);
    if let Some(c) = color {
        p.rect_filled(rect.shrink(2.0), 0.0, to_c32(c));
    }
    resp
}

/// Großes „Color 1“ / „Color 2“-Feld mit Beschriftung.
fn big_slot(ui: &mut egui::Ui, label: &str, color: Rgba, selected: bool) -> bool {
    let mut clicked = false;
    let frame = egui::Frame::default()
        .fill(if selected { Color32::from_rgb(201, 224, 247) } else { Color32::TRANSPARENT })
        .stroke(Stroke::new(1.0_f32, if selected { SELECT_BLUE } else { Color32::TRANSPARENT }))
        .inner_margin(egui::Margin::same(3));
    let r = frame.show(ui, |ui| {
        ui.vertical_centered(|ui| {
            ui.set_width(40.0);
            clicked |= swatch(ui, Some(color), 30.0, false).clicked();
            ui.label(RichText::new(label).small());
        });
    });
    clicked || r.response.interact(Sense::click()).clicked()
}

pub fn colors_group(ui: &mut egui::Ui, colors: &mut Colors, pal: &mut PaletteUi) {
    if big_slot(ui, "Color 1", colors.color1, pal.active == Slot::One) {
        pal.active = Slot::One;
    }
    if big_slot(ui, "Color 2", colors.color2, pal.active == Slot::Two) {
        pal.active = Slot::Two;
    }

    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing = Vec2::splat(2.0);
        let rows: [Vec<Option<Rgba>>; 3] = [
            BASIC[..10].iter().copied().map(Some).collect(),
            BASIC[10..].iter().copied().map(Some).collect(),
            pal.custom.to_vec(),
        ];
        for row in rows {
            ui.horizontal(|ui| {
                for c in row {
                    let r = swatch(ui, c, 18.0, false);
                    if let Some(c) = c {
                        if r.clicked() {
                            set_slot(colors, pal.active, c);
                        }
                        if r.secondary_clicked() {
                            colors.color2 = c;
                        }
                    }
                }
            });
        }
    });

    if ui.button("Edit\ncolors").clicked() {
        pal.edit_color = to_c32(match pal.active {
            Slot::One => colors.color1,
            Slot::Two => colors.color2,
        });
        pal.edit_open = true;
    }
}

/// „Edit colors“-Dialog. OK übernimmt die Farbe in den aktiven Slot
/// und legt sie in den eigenen Farben ab.
pub fn edit_colors_window(ctx: &egui::Context, colors: &mut Colors, pal: &mut PaletteUi) {
    if !pal.edit_open {
        return;
    }
    let mut open = true;
    let mut close = false;
    egui::Window::new("Edit colors")
        .collapsible(false)
        .resizable(false)
        .open(&mut open)
        .show(ctx, |ui| {
            egui::color_picker::color_picker_color32(ui, &mut pal.edit_color, egui::color_picker::Alpha::Opaque);
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if ui.button("OK").clicked() {
                    let c = pal.edit_color.to_array();
                    let c = [c[0], c[1], c[2], 255];
                    set_slot(colors, pal.active, c);
                    pal.custom[pal.next_custom] = Some(c);
                    pal.next_custom = (pal.next_custom + 1) % pal.custom.len();
                    close = true;
                }
                if ui.button("Cancel").clicked() {
                    close = true;
                }
            });
        });
    if !open || close {
        pal.edit_open = false;
    }
}
