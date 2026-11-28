use eframe::egui::{self, Align, Layout, RichText, Stroke};

use super::style;

pub(crate) fn show(context: &egui::Context) {
    egui::Panel::top("top_toolbar")
        .exact_size(48.0)
        .resizable(false)
        .frame(panel_frame(style::IRON))
        .show(context, |ui| {
            ui.horizontal(|ui| {
                ui.add_space(8.0);
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    ui.label(
                        RichText::new("SHIORI")
                            .size(16.0)
                            .strong()
                            .color(style::WASHI),
                    );
                    ui.add_space(10.0);
                    ui.separator();
                    ui.label(
                        RichText::new("LIBRARY")
                            .size(11.0)
                            .strong()
                            .color(style::MUTED_TEXT),
                    );
                });
            });
        });

    egui::Panel::left("navigation")
        .exact_size(168.0)
        .resizable(false)
        .frame(panel_frame(style::IRON))
        .show(context, |ui| {
            ui.add_space(10.0);
            ui.label(
                RichText::new("NAVIGATION")
                    .size(10.0)
                    .strong()
                    .color(style::MUTED_TEXT),
            );
            ui.add_space(14.0);

            ui.label(RichText::new("Library").strong().color(style::VERMILION));
            ui.add_space(8.0);
            ui.label(RichText::new("Games").color(style::WASHI));
            ui.add_space(8.0);
            ui.label(RichText::new("Collections").color(style::WASHI));
            ui.add_space(8.0);
            ui.label(RichText::new("Storage").color(style::WASHI));
        });

    egui::Panel::right("inspector")
        .default_size(256.0)
        .min_size(220.0)
        .max_size(340.0)
        .resizable(true)
        .frame(panel_frame(style::IRON))
        .show(context, |ui| {
            ui.add_space(8.0);
            ui.heading(RichText::new("Inspector").color(style::WASHI));
            ui.separator();
            ui.add_space(4.0);
            ui.label(
                RichText::new("Select an item to view its details.")
                    .color(style::MUTED_TEXT),
            );
        });

    egui::CentralPanel::default()
        .frame(panel_frame(style::INK))
        .show(context, |ui| {
            ui.add_space(20.0);
            ui.heading(
                RichText::new("Library")
                    .size(22.0)
                    .color(style::WASHI),
            );
            ui.add_space(8.0);
            ui.label(
                RichText::new("Application foundation is running.")
                    .color(style::MUTED_TEXT),
            );
        });
}

fn panel_frame(fill: egui::Color32) -> egui::Frame {
    egui::Frame::new()
        .fill(fill)
        .stroke(Stroke::new(1.0, style::ASH))
}
