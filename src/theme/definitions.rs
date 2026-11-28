use eframe::egui::Color32;

/// Stable identifiers are part of the future settings-storage contract.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum ThemeId {
    JapaneseArchive,
    InkMono,
    WarmWashi,
    IronForge,
    MidnightIndigo,
    MossArchive,
}

impl ThemeId {
    pub const ALL: [Self; 6] = [
        Self::JapaneseArchive,
        Self::InkMono,
        Self::WarmWashi,
        Self::IronForge,
        Self::MidnightIndigo,
        Self::MossArchive,
    ];

    pub const fn stable_id(self) -> &'static str {
        match self {
            Self::JapaneseArchive => "japanese_archive",
            Self::InkMono => "ink_mono",
            Self::WarmWashi => "warm_washi",
            Self::IronForge => "iron_forge",
            Self::MidnightIndigo => "midnight_indigo",
            Self::MossArchive => "moss_archive",
        }
    }

    pub fn from_stable_id(value: &str) -> Option<Self> {
        match value {
            "japanese_archive" => Some(Self::JapaneseArchive),
            "ink_mono" => Some(Self::InkMono),
            "warm_washi" => Some(Self::WarmWashi),
            "iron_forge" => Some(Self::IronForge),
            "midnight_indigo" => Some(Self::MidnightIndigo),
            "moss_archive" => Some(Self::MossArchive),
            _ => None,
        }
    }
}

impl Default for ThemeId {
    fn default() -> Self {
        Self::JapaneseArchive
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ThemeMode {
    Dark,
    Light,
}

/// Shared semantic colour contract. Every official theme supplies every field.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SemanticColors {
    pub background: Color32,
    pub surface: Color32,
    pub surface_elevated: Color32,
    pub border: Color32,
    pub border_subtle: Color32,
    pub text_primary: Color32,
    pub text_secondary: Color32,
    pub text_muted: Color32,
    pub accent: Color32,
    pub accent_hover: Color32,
    pub accent_active: Color32,
    pub accent_foreground: Color32,
    pub selection: Color32,
    /// Explicit foreground for selected rows and selected navigation items.
    pub selection_foreground: Color32,
    pub success: Color32,
    pub warning: Color32,
    pub error: Color32,
    pub focus: Color32,
    pub disabled_text: Color32,
    pub disabled_surface: Color32,
    pub hyperlink: Color32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ThemeDefinition {
    pub id: ThemeId,
    pub name: &'static str,
    pub mode: ThemeMode,
    pub colors: SemanticColors,
}

const fn color(value: u32) -> Color32 {
    Color32::from_rgb(
        ((value >> 16) & 0xFF) as u8,
        ((value >> 8) & 0xFF) as u8,
        (value & 0xFF) as u8,
    )
}

/// Static theme registry. Definitions are immutable and require no heap allocation.
pub static THEMES: [ThemeDefinition; 6] = [
    ThemeDefinition {
        id: ThemeId::JapaneseArchive,
        name: "Japanese Archive",
        mode: ThemeMode::Dark,
        colors: SemanticColors {
            background: color(0x111416),
            surface: color(0x202528),
            surface_elevated: color(0x282E31),
            border: color(0x353B3C),
            border_subtle: color(0x2B3031),
            text_primary: color(0xD6CCB9),
            text_secondary: color(0xB5AA96),
            text_muted: color(0xA69A87),
            accent: color(0xB84636),
            accent_hover: color(0xC65B49),
            accent_active: color(0x983B2E),
            accent_foreground: color(0xFFF3E8),
            selection: color(0x563027),
            selection_foreground: color(0xF3E8D6),
            success: color(0x82B69A),
            warning: color(0xD9B36F),
            error: color(0xE38D80),
            focus: color(0xE0A08E),
            disabled_text: color(0xB0A795),
            disabled_surface: color(0x303536),
            hyperlink: color(0xE2A18E),
        },
    },
    ThemeDefinition {
        id: ThemeId::InkMono,
        name: "Ink Mono",
        mode: ThemeMode::Dark,
        colors: SemanticColors {
            background: color(0x151515),
            surface: color(0x202020),
            surface_elevated: color(0x2A2A2A),
            border: color(0x494949),
            border_subtle: color(0x363636),
            text_primary: color(0xE5E5E5),
            text_secondary: color(0xC0C0C0),
            text_muted: color(0xAFAFAF),
            accent: color(0xB7B7B7),
            accent_hover: color(0xD0D0D0),
            accent_active: color(0x9C9C9C),
            accent_foreground: color(0x141414),
            selection: color(0x454545),
            selection_foreground: color(0xF1F1F1),
            success: color(0x9BC0A7),
            warning: color(0xD5BD88),
            error: color(0xDB9A92),
            focus: color(0xD4D4D4),
            disabled_text: color(0xB8B8B8),
            disabled_surface: color(0x303030),
            hyperlink: color(0xD0D0D0),
        },
    },
    ThemeDefinition {
        id: ThemeId::WarmWashi,
        name: "Warm Washi",
        mode: ThemeMode::Light,
        colors: SemanticColors {
            background: color(0xE9E0D1),
            surface: color(0xF1E9DD),
            surface_elevated: color(0xF6EFE4),
            border: color(0xB6A994),
            border_subtle: color(0xD6CBBB),
            text_primary: color(0x292722),
            text_secondary: color(0x49443B),
            text_muted: color(0x5F584D),
            accent: color(0x8D4033),
            accent_hover: color(0x773329),
            accent_active: color(0x64271F),
            accent_foreground: color(0xFFF4E8),
            selection: color(0xDCC0AE),
            selection_foreground: color(0x30251F),
            success: color(0x3F684F),
            warning: color(0x79551F),
            error: color(0x8B332D),
            focus: color(0x71382D),
            disabled_text: color(0x615B50),
            disabled_surface: color(0xDED4C4),
            hyperlink: color(0x743B31),
        },
    },
    ThemeDefinition {
        id: ThemeId::IronForge,
        name: "Iron Forge",
        mode: ThemeMode::Dark,
        colors: SemanticColors {
            background: color(0x17191A),
            surface: color(0x242729),
            surface_elevated: color(0x303537),
            border: color(0x4A5051),
            border_subtle: color(0x363B3D),
            text_primary: color(0xE0DED7),
            text_secondary: color(0xBEBBB2),
            text_muted: color(0xA7A49A),
            accent: color(0xB77D5D),
            accent_hover: color(0xC99170),
            accent_active: color(0xC18763),
            accent_foreground: color(0x191714),
            selection: color(0x4A352C),
            selection_foreground: color(0xF4E4D8),
            success: color(0x8CAF94),
            warning: color(0xD3AE70),
            error: color(0xE18A7F),
            focus: color(0xD6A07F),
            disabled_text: color(0xB1AEA5),
            disabled_surface: color(0x33393B),
            hyperlink: color(0xD6A07F),
        },
    },
    ThemeDefinition {
        id: ThemeId::MidnightIndigo,
        name: "Midnight Indigo",
        mode: ThemeMode::Dark,
        colors: SemanticColors {
            background: color(0x111522),
            surface: color(0x1B2133),
            surface_elevated: color(0x252D43),
            border: color(0x414B66),
            border_subtle: color(0x2F3850),
            text_primary: color(0xE0E4F0),
            text_secondary: color(0xBEC7DB),
            text_muted: color(0xAAB5CC),
            accent: color(0x8798C8),
            accent_hover: color(0xA2B0D8),
            accent_active: color(0x9AAAD4),
            accent_foreground: color(0x111827),
            selection: color(0x354365),
            selection_foreground: color(0xF0F2FA),
            success: color(0x8AB69B),
            warning: color(0xD4B77C),
            error: color(0xDF9292),
            focus: color(0xAAB9E4),
            disabled_text: color(0xB0B9CE),
            disabled_surface: color(0x2A3248),
            hyperlink: color(0xAAB9E4),
        },
    },
    ThemeDefinition {
        id: ThemeId::MossArchive,
        name: "Moss Archive",
        mode: ThemeMode::Dark,
        colors: SemanticColors {
            background: color(0x121916),
            surface: color(0x1E2A23),
            surface_elevated: color(0x2A382F),
            border: color(0x435249),
            border_subtle: color(0x303D35),
            text_primary: color(0xDDE4D9),
            text_secondary: color(0xBBC8B9),
            text_muted: color(0xA8B8A6),
            accent: color(0x91A77C),
            accent_hover: color(0xA9BA94),
            accent_active: color(0xA1B38B),
            accent_foreground: color(0x172018),
            selection: color(0x354A3B),
            selection_foreground: color(0xEFF5E9),
            success: color(0x91BA93),
            warning: color(0xD0B77B),
            error: color(0xD99182),
            focus: color(0xB8C9A3),
            disabled_text: color(0xB1BDAF),
            disabled_surface: color(0x2B3830),
            hyperlink: color(0xB8C9A3),
        },
    },
];

pub fn all_themes() -> &'static [ThemeDefinition; 6] {
    &THEMES
}

pub fn theme_definition(id: ThemeId) -> &'static ThemeDefinition {
    match id {
        ThemeId::JapaneseArchive => &THEMES[0],
        ThemeId::InkMono => &THEMES[1],
        ThemeId::WarmWashi => &THEMES[2],
        ThemeId::IronForge => &THEMES[3],
        ThemeId::MidnightIndigo => &THEMES[4],
        ThemeId::MossArchive => &THEMES[5],
    }
}
