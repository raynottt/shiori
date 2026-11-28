use eframe::egui::{self, Color32, Stroke};

use crate::theme::ThemeDefinition;

/// Builds a restrained panel frame from the active semantic theme.
pub(crate) fn panel_frame(theme: &ThemeDefinition, fill: Color32) -> egui::Frame {
    egui::Frame::new()
        .fill(fill)
        .stroke(Stroke::new(1.0, theme.colors.border))
}
