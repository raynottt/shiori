use eframe::egui;

use crate::theme::{ThemeId, apply_theme, theme_definition};

pub struct ShioriApp {
    /// Runtime-only preference until the SQLite settings stage.
    theme_id: ThemeId,
}

impl ShioriApp {
    pub fn new(creation_context: &eframe::CreationContext<'_>) -> Self {
        let theme_id = ThemeId::default();
        apply_theme(&creation_context.egui_ctx, theme_definition(theme_id));
        Self { theme_id }
    }
}

impl eframe::App for ShioriApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        if crate::ui::shell::show(ui, &mut self.theme_id) {
            apply_theme(ui.ctx(), theme_definition(self.theme_id));
        }
    }
}
