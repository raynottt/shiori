use eframe::egui::{self, Color32, Stroke};

use super::{design::DESIGN, ThemeDefinition, ThemeMode};

fn widget_visuals(
    background: Color32,
    weak_background: Color32,
    border: Color32,
    foreground: Color32,
    radius: u8,
    expansion: f32,
) -> egui::style::WidgetVisuals {
    egui::style::WidgetVisuals {
        bg_fill: background,
        weak_bg_fill: weak_background,
        bg_stroke: Stroke::new(1.0, border),
        corner_radius: egui::CornerRadius::same(radius),
        fg_stroke: Stroke::new(1.0, foreground),
        expansion,
    }
}

/// Converts the semantic SHIORI tokens to the installed egui 0.37 visuals model.
pub fn visuals_for(theme: &ThemeDefinition) -> egui::Visuals {
    let colors = theme.colors;
    let mut visuals = match theme.mode {
        ThemeMode::Dark => egui::Visuals::dark(),
        ThemeMode::Light => egui::Visuals::light(),
    };

    visuals.override_text_color = None;
    visuals.weak_text_color = Some(colors.text_secondary);

    visuals.panel_fill = colors.background;
    visuals.window_fill = colors.surface_elevated;
    visuals.window_stroke = Stroke::new(1.0, colors.border);
    visuals.window_corner_radius = egui::CornerRadius::same(DESIGN.radii.dialog);
    visuals.menu_corner_radius = egui::CornerRadius::same(DESIGN.radii.compact_card);
    visuals.extreme_bg_color = colors.background;
    visuals.faint_bg_color = colors.surface;
    visuals.text_edit_bg_color = Some(colors.background);
    visuals.code_bg_color = colors.surface;
    visuals.hyperlink_color = colors.hyperlink;
    visuals.warn_fg_color = colors.warning;
    visuals.error_fg_color = colors.error;
    visuals.text_cursor.stroke = Stroke::new(2.0, colors.focus);
    visuals.ime_composition.active_underline_stroke = Stroke::new(1.5, colors.focus);
    visuals.ime_composition.inactive_underline_stroke =
        Stroke::new(1.0, colors.border_subtle);
    visuals.selection.bg_fill = colors.selection;
    visuals.selection.stroke = Stroke::new(1.5, colors.focus);

    let radius = DESIGN.radii.button;
    visuals.widgets.noninteractive = widget_visuals(
        colors.surface,
        colors.disabled_surface,
        colors.border,
        colors.text_primary,
        DESIGN.radii.compact_card,
        0.0,
    );
    visuals.widgets.inactive = widget_visuals(
        colors.surface_elevated,
        colors.surface_elevated,
        colors.border_subtle,
        colors.text_primary,
        radius,
        0.0,
    );
    visuals.widgets.hovered = widget_visuals(
        colors.surface_elevated,
        colors.surface_elevated,
        colors.accent_hover,
        colors.text_primary,
        radius,
        1.0,
    );
    visuals.widgets.active = widget_visuals(
        colors.accent_active,
        colors.accent_active,
        colors.focus,
        colors.accent_foreground,
        radius,
        1.0,
    );
    visuals.widgets.open = widget_visuals(
        colors.selection,
        colors.selection,
        colors.focus,
        colors.selection_foreground,
        radius,
        0.0,
    );

    // egui 0.37 applies this alpha to its native disabled state. Keep it high enough
    // that disabled text remains legible, while SHIORI-specific controls can use the
    // explicit disabled tokens from disabled_widget_visuals().
    visuals.disabled_alpha = 0.75;
    visuals.button_frame = true;
    visuals.slider_trailing_fill = true;
    visuals
}

/// A complete disabled-state style for controls that need explicit SHIORI disabled tokens.
pub fn disabled_widget_visuals(
    theme: &ThemeDefinition,
) -> egui::style::WidgetVisuals {
    widget_visuals(
        theme.colors.disabled_surface,
        theme.colors.disabled_surface,
        theme.colors.border_subtle,
        theme.colors.disabled_text,
        DESIGN.radii.button,
        0.0,
    )
}

/// Applies a theme once at startup or immediately after the selected ThemeId changes.
/// Existing fonts and application/domain state are retained.
pub fn apply_theme(context: &egui::Context, theme: &ThemeDefinition) {
    // egui 0.37 stores light and dark styles separately. Select the matching slot
    // before reading it so spacing and other existing style settings are preserved.
    let egui_theme = match theme.mode {
        ThemeMode::Dark => egui::Theme::Dark,
        ThemeMode::Light => egui::Theme::Light,
    };
    context.set_theme(egui_theme);

    let mut style = (*context.style_of(egui_theme)).clone();
    style.spacing.item_spacing =
        egui::vec2(DESIGN.spacing.standard, DESIGN.spacing.standard);
    style.spacing.button_padding = egui::vec2(8.0, 4.0);
    style.spacing.interact_size =
        egui::vec2(28.0, DESIGN.layout.standard_control_height);
    style.spacing.indent = DESIGN.spacing.lg;
    style.compact_menu_style = true;
    style.visuals = visuals_for(theme);

    context.set_style_of(egui_theme, style);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn apply_theme_updates_the_matching_egui_style_slot() {
        let context = egui::Context::default();

        for theme in crate::theme::all_themes() {
            let expected_mode = match theme.mode {
                ThemeMode::Dark => egui::Theme::Dark,
                ThemeMode::Light => egui::Theme::Light,
            };

            apply_theme(&context, theme);

            assert_eq!(context.theme(), expected_mode);
            let style = context.style_of(expected_mode);
            assert_eq!(style.visuals.panel_fill, theme.colors.background);
            assert_eq!(style.visuals.dark_mode, theme.mode == ThemeMode::Dark);
            assert_eq!(
                style.spacing.item_spacing,
                egui::vec2(DESIGN.spacing.standard, DESIGN.spacing.standard)
            );
        }
    }
}
