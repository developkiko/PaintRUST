//! PaintRUST: точка входа графического приложения.

mod app;
mod canvas;
mod tools;

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1280.0, 800.0])
            .with_min_inner_size([640.0, 480.0])
            .with_title("PaintRUST"),
        ..Default::default()
    };
    eframe::run_native(
        "PaintRUST",
        options,
        Box::new(|cc| Ok(Box::new(app::PaintApp::new(cc)))),
    )
}
