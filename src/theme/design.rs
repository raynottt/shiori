/// Shared layout and typography scale, intentionally independent of theme colours.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpacingScale {
    pub xs: f32,
    pub sm: f32,
    pub md: f32,
    pub lg: f32,
    pub xl: f32,
    pub xxl: f32,
    pub compact: f32,
    pub standard: f32,
    pub panel: f32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CornerRadii {
    pub button: u8,
    pub input: u8,
    pub compact_card: u8,
    pub dialog: u8,
    pub icon_container: u8,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LayoutGeometry {
    pub toolbar_height: f32,
    pub standard_control_height: f32,
    pub sidebar_width: f32,
    pub inspector_default_width: f32,
    pub inspector_min_width: f32,
    pub inspector_max_width: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TypographyScale {
    pub caption: f32,
    pub small: f32,
    pub body: f32,
    pub title: f32,
    pub heading: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DesignTokens {
    pub spacing: SpacingScale,
    pub radii: CornerRadii,
    pub layout: LayoutGeometry,
    pub typography: TypographyScale,
}

pub const DESIGN: DesignTokens = DesignTokens {
    spacing: SpacingScale {
        xs: 4.0,
        sm: 8.0,
        md: 12.0,
        lg: 16.0,
        xl: 24.0,
        xxl: 32.0,
        compact: 8.0,
        standard: 12.0,
        panel: 16.0,
    },
    radii: CornerRadii {
        button: 5,
        input: 5,
        compact_card: 6,
        dialog: 7,
        icon_container: 5,
    },
    layout: LayoutGeometry {
        toolbar_height: 48.0,
        standard_control_height: 28.0,
        sidebar_width: 168.0,
        inspector_default_width: 256.0,
        inspector_min_width: 220.0,
        inspector_max_width: 340.0,
    },
    typography: TypographyScale {
        caption: 10.0,
        small: 11.0,
        body: 14.0,
        title: 16.0,
        heading: 22.0,
    },
};
