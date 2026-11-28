use eframe::egui;

pub(crate) struct ShioriApp;

impl ShioriApp {
    pub(crate) fn new(creation_context: &eframe::CreationContext<'_>) -> Self {
        crate::ui::style::apply_bootstrap_style(&creation_context.egui_ctx);
        Self
    }
}

impl eframe::App for ShioriApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        crate::ui::shell::show(ui.ctx());
    }
}
