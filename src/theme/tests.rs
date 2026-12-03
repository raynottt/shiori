use eframe::egui::Color32;

use super::{
    ThemeId, ThemeMode, all_themes, contrast_ratio, design::DESIGN, disabled_widget_visuals,
    theme_definition, visuals_for,
};

const AA_TEXT: f32 = 4.5;
const NON_TEXT: f32 = 3.0;

fn composite(foreground: Color32, background: Color32, alpha: f32) -> Color32 {
    let channel = |front: u8, back: u8| {
        (f32::from(front) * alpha + f32::from(back) * (1.0 - alpha)).round() as u8
    };

    Color32::from_rgb(
        channel(foreground.r(), background.r()),
        channel(foreground.g(), background.g()),
        channel(foreground.b(), background.b()),
    )
}

#[test]
fn exactly_six_unique_stable_theme_ids_round_trip() {
    assert_eq!(ThemeId::ALL.len(), 6);
    assert_eq!(all_themes().len(), 6);

    for (index, id) in ThemeId::ALL.iter().enumerate() {
        assert_eq!(
            ThemeId::from_stable_id(id.stable_id()),
            Some(*id),
            "stable ID failed to round-trip: {}",
            id.stable_id()
        );
        assert_eq!(all_themes()[index].id, *id);

        for other in ThemeId::ALL.iter().skip(index + 1) {
            assert_ne!(id.stable_id(), other.stable_id());
        }
    }

    assert_eq!(ThemeId::from_stable_id("not_a_theme"), None);
}

#[test]
fn japanese_archive_is_default_and_brand_anchors_are_preserved() {
    assert_eq!(ThemeId::default(), ThemeId::JapaneseArchive);

    let colors = theme_definition(ThemeId::JapaneseArchive).colors;
    assert_eq!(colors.background, Color32::from_rgb(0x11, 0x14, 0x16));
    assert_eq!(colors.surface, Color32::from_rgb(0x20, 0x25, 0x28));
    assert_eq!(colors.border, Color32::from_rgb(0x35, 0x3B, 0x3C));
    assert_eq!(colors.accent, Color32::from_rgb(0xB8, 0x46, 0x36));
    assert_eq!(colors.text_primary, Color32::from_rgb(0xD6, 0xCC, 0xB9));
}

#[test]
fn every_theme_has_complete_opaque_semantic_tokens() {
    for theme in all_themes() {
        let c = theme.colors;
        let tokens = [
            c.background,
            c.surface,
            c.surface_elevated,
            c.border,
            c.border_subtle,
            c.text_primary,
            c.text_secondary,
            c.text_muted,
            c.accent,
            c.accent_hover,
            c.accent_active,
            c.accent_foreground,
            c.selection,
            c.selection_foreground,
            c.success,
            c.warning,
            c.error,
            c.focus,
            c.disabled_text,
            c.disabled_surface,
            c.hyperlink,
        ];

        assert!(
            tokens.iter().all(|token| token.a() == 255),
            "{} contains a non-opaque semantic token",
            theme.id.stable_id()
        );
    }
}

#[test]
fn readable_text_meets_wcag_aa_contrast_baseline() {
    for theme in all_themes() {
        let c = theme.colors;
        assert!(
            contrast_ratio(c.text_primary, c.background) >= AA_TEXT,
            "{} primary text / background",
            theme.id.stable_id()
        );
        assert!(
            contrast_ratio(c.text_primary, c.surface) >= AA_TEXT,
            "{} primary text / surface",
            theme.id.stable_id()
        );
        assert!(
            contrast_ratio(c.text_secondary, c.surface) >= AA_TEXT,
            "{} secondary text / surface",
            theme.id.stable_id()
        );
        assert!(
            contrast_ratio(c.text_muted, c.surface) >= AA_TEXT,
            "{} muted text / surface",
            theme.id.stable_id()
        );
        assert!(
            contrast_ratio(c.hyperlink, c.surface) >= AA_TEXT,
            "{} hyperlink / surface",
            theme.id.stable_id()
        );
        assert!(
            contrast_ratio(c.success, c.surface) >= AA_TEXT,
            "{} success / surface",
            theme.id.stable_id()
        );
        assert!(
            contrast_ratio(c.warning, c.surface) >= AA_TEXT,
            "{} warning / surface",
            theme.id.stable_id()
        );
        assert!(
            contrast_ratio(c.error, c.surface) >= AA_TEXT,
            "{} error / surface",
            theme.id.stable_id()
        );
    }
}

#[test]
fn focus_and_selection_have_visible_non_text_and_text_contrast() {
    for theme in all_themes() {
        let c = theme.colors;
        assert!(
            contrast_ratio(c.focus, c.background) >= NON_TEXT,
            "{} focus / background",
            theme.id.stable_id()
        );
        assert!(
            contrast_ratio(c.focus, c.surface) >= NON_TEXT,
            "{} focus / surface",
            theme.id.stable_id()
        );
        assert!(
            contrast_ratio(c.selection_foreground, c.selection) >= AA_TEXT,
            "{} selected text / selection",
            theme.id.stable_id()
        );
        // The selection stroke is the focus token, so selection is not communicated
        // by fill colour alone.
        assert!(
            contrast_ratio(c.focus, c.surface) >= NON_TEXT,
            "{} selection indicator / surface",
            theme.id.stable_id()
        );
    }
}

#[test]
fn accent_and_disabled_states_remain_readable() {
    for theme in all_themes() {
        let c = theme.colors;
        assert!(
            contrast_ratio(c.accent_foreground, c.accent) >= AA_TEXT,
            "{} accent foreground / accent",
            theme.id.stable_id()
        );
        assert!(
            contrast_ratio(c.accent_foreground, c.accent_active) >= AA_TEXT,
            "{} accent foreground / active accent",
            theme.id.stable_id()
        );
        assert!(
            contrast_ratio(c.disabled_text, c.disabled_surface) >= AA_TEXT,
            "{} disabled text / disabled surface",
            theme.id.stable_id()
        );

        let egui_disabled = composite(c.text_primary, c.surface, 0.75);
        assert!(
            contrast_ratio(egui_disabled, c.surface) >= AA_TEXT,
            "{} native egui disabled text remains readable",
            theme.id.stable_id()
        );

        let disabled = disabled_widget_visuals(theme);
        assert_eq!(disabled.bg_fill, c.disabled_surface);
        assert_eq!(disabled.fg_stroke.color, c.disabled_text);
    }
}

#[test]
fn each_theme_maps_every_egui_widget_state_and_surface() {
    for theme in all_themes() {
        let c = theme.colors;
        let visuals = visuals_for(theme);

        assert_eq!(visuals.dark_mode, theme.mode == ThemeMode::Dark);
        assert_eq!(visuals.panel_fill, c.background);
        assert_eq!(visuals.window_fill, c.surface_elevated);
        assert_eq!(visuals.window_stroke.color, c.border);
        assert_eq!(visuals.hyperlink_color, c.hyperlink);
        assert_eq!(visuals.selection.bg_fill, c.selection);
        assert_eq!(visuals.selection.stroke.color, c.focus);
        assert_eq!(visuals.widgets.noninteractive.bg_fill, c.surface);
        assert_eq!(visuals.widgets.inactive.bg_fill, c.surface_elevated);
        assert_eq!(visuals.widgets.hovered.bg_stroke.color, c.accent_hover);
        assert_eq!(visuals.widgets.active.bg_fill, c.accent_active);
        assert_eq!(visuals.widgets.active.fg_stroke.color, c.accent_foreground);
        assert_eq!(visuals.widgets.open.bg_fill, c.selection);
        assert_eq!(visuals.widgets.open.fg_stroke.color, c.selection_foreground);
        assert_eq!(visuals.warn_fg_color, c.warning);
        assert_eq!(visuals.error_fg_color, c.error);
        assert_eq!(visuals.text_cursor.stroke.color, c.focus);
    }
}

#[test]
fn design_scale_uses_the_shared_compact_desktop_values() {
    assert_eq!(
        [
            DESIGN.spacing.xs,
            DESIGN.spacing.sm,
            DESIGN.spacing.md,
            DESIGN.spacing.lg,
            DESIGN.spacing.xl,
            DESIGN.spacing.xxl
        ],
        [4.0, 8.0, 12.0, 16.0, 24.0, 32.0]
    );
    assert_eq!(DESIGN.layout.standard_control_height, 28.0);
    assert_eq!(DESIGN.layout.sidebar_width, 168.0);
    assert_eq!(DESIGN.layout.inspector_default_width, 256.0);
    assert_eq!(DESIGN.layout.inspector_min_width, 220.0);
    assert_eq!(DESIGN.layout.inspector_max_width, 340.0);
}
