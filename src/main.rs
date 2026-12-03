use eframe::egui;
use shiori::{APP_NAME, app::ShioriApp};

fn main() {
    let native_options = eframe::NativeOptions {
        renderer: eframe::Renderer::Glow,
        viewport: egui::ViewportBuilder::default()
            .with_title(APP_NAME)
            .with_inner_size([1280.0, 800.0])
            .with_min_inner_size([900.0, 600.0]),
        ..Default::default()
    };

    let result = eframe::run_native(
        APP_NAME,
        native_options,
        Box::new(|creation_context| Ok(Box::new(ShioriApp::new(creation_context)))),
    );

    if let Err(error) = result {
        eprintln!("SHIORI failed to start: {error}");
        std::process::exit(1);
    }
}
