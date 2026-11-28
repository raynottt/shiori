use eframe::egui::{self, Align, Layout, RichText, Stroke};

use crate::theme::{design::DESIGN, theme_definition, ThemeId};

use super::style::panel_frame;

/// Renders the existing foundation shell and returns whether its theme changed.
pub(crate) fn show(ui: &mut egui::Ui, selected_theme: &mut ThemeId) -> bool {
    let previous_theme = *selected_theme;
    let active_theme = theme_definition(*selected_theme);
    let colors = &active_theme.colors;

    egui::Panel::top("top_toolbar")
        .exact_size(DESIGN.layout.toolbar_height)
        .resizable(false)
        .frame(panel_frame(active_theme, colors.surface))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.add_space(DESIGN.spacing.sm);
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    ui.label(
                        RichText::new("SHIORI")
                            .size(DESIGN.typography.title)
                            .strong()
                            .color(colors.text_primary),
                    );
                    ui.add_space(DESIGN.spacing.sm);
                    ui.separator();
                    ui.label(
                        RichText::new("LIBRARY")
                            .size(DESIGN.typography.caption)
                            .strong()
                            .color(colors.text_muted),
                    );
                });

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    egui::ComboBox::from_label("THEME")
                        .selected_text(theme_definition(*selected_theme).name)
                        .show_ui(ui, |ui| {
                            for theme_id in ThemeId::ALL {
                                ui.selectable_value(
                                    selected_theme,
                                    theme_id,
                                    theme_definition(theme_id).name,
                                );
                            }
                        });
                });
            });
        });

    egui::Panel::left("navigation")
        .exact_size(DESIGN.layout.sidebar_width)
        .resizable(false)
        .frame(panel_frame(active_theme, colors.surface))
        .show(ui, |ui| {
            ui.add_space(DESIGN.spacing.sm);
            ui.label(
                RichText::new("NAVIGATION")
                    .size(DESIGN.typography.caption)
                    .strong()
                    .color(colors.text_muted),
            );
            ui.add_space(DESIGN.spacing.md);

            egui::Frame::new()
                .fill(colors.selection)
                .stroke(Stroke::new(1.0, colors.focus))
                .corner_radius(egui::CornerRadius::same(DESIGN.radii.compact_card))
                .inner_margin(egui::Margin::same(DESIGN.spacing.sm as i8))
                .show(ui, |ui| {
                    ui.label(
                        RichText::new("Library")
                            .strong()
                            .color(colors.selection_foreground),
                    );
                });

            ui.add_space(DESIGN.spacing.sm);
            ui.label(RichText::new("Games").color(colors.text_primary));
            ui.add_space(DESIGN.spacing.sm);
            ui.label(RichText::new("Collections").color(colors.text_primary));
            ui.add_space(DESIGN.spacing.sm);
            ui.label(RichText::new("Storage").color(colors.text_primary));
        });

    egui::Panel::right("inspector")
        .default_size(DESIGN.layout.inspector_default_width)
        .min_size(DESIGN.layout.inspector_min_width)
        .max_size(DESIGN.layout.inspector_max_width)
        .resizable(true)
        .frame(panel_frame(active_theme, colors.surface))
        .show(ui, |ui| {
            ui.add_space(DESIGN.spacing.sm);
            ui.heading(RichText::new("Inspector").color(colors.text_primary));
            ui.separator();
            ui.add_space(DESIGN.spacing.xs);
            ui.label(
                RichText::new("Select an item to view its details.")
                    .color(colors.text_secondary),
            );
        });

    egui::CentralPanel::default()
        .frame(panel_frame(active_theme, colors.background))
        .show(ui, |ui| {
            ui.add_space(DESIGN.spacing.xl);
            ui.heading(
                RichText::new("Library")
                    .size(DESIGN.typography.heading)
                    .color(colors.text_primary),
            );
            ui.add_space(DESIGN.spacing.sm);
            ui.label(
                RichText::new("Application foundation is running.")
                    .color(colors.text_secondary),
            );
        });

    *selected_theme != previous_theme
}
