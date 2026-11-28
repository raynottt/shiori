use eframe::egui::{self, Color32, Stroke};

pub(crate) const INK: Color32 = Color32::from_rgb(0x11, 0x14, 0x16);
pub(crate) const IRON: Color32 = Color32::from_rgb(0x20, 0x25, 0x28);
pub(crate) const ASH: Color32 = Color32::from_rgb(0x35, 0x3B, 0x3C);
pub(crate) const VERMILION: Color32 = Color32::from_rgb(0xB8, 0x46, 0x36);
pub(crate) const WASHI: Color32 = Color32::from_rgb(0xD6, 0xCC, 0xB9);
pub(crate) const MUTED_TEXT: Color32 = Color32::from_rgb(0x9C, 0x95, 0x88);

pub(crate) fn apply_bootstrap_style(context: &egui::Context) {
    let mut visuals = egui::Visuals::dark();

    visuals.panel_fill = INK;
    visuals.window_fill = IRON;
    visuals.extreme_bg_color = INK;
    visuals.faint_bg_color = IRON;

    visuals.selection.bg_fill = VERMILION;
    visuals.selection.stroke = Stroke::new(1.0, WASHI);

    visuals.widgets.noninteractive.bg_fill = IRON;
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, WASHI);

    visuals.widgets.inactive.bg_fill = IRON;
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, WASHI);

    visuals.widgets.hovered.bg_fill = ASH;
    visuals.widgets.active.bg_fill = VERMILION;

    context.set_visuals(visuals);

    let mut style = (*context.style()).clone();
    style.spacing.item_spacing = egui::vec2(8.0, 8.0);
    context.set_style(style);
}
