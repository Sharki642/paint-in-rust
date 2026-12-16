mod app;
mod canvas;
mod fonts;
mod history;
mod io;
mod raster;
mod tools;
mod ui;

use eframe::egui;

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Untitled - Paint")
            .with_inner_size([1240.0, 800.0])
            .with_min_inner_size([420.0, 300.0])
            .with_icon(std::sync::Arc::new(ui::icons::app_icon())),
        ..Default::default()
    };
    eframe::run_native(
        "Paint",
        options,
        Box::new(|cc| Ok(Box::new(app::PaintApp::new(cc)))),
    )
}
