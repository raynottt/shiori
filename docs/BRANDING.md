# SHIORI Branding & Visual Design Reference

**Status:** Authoritative visual reference for the six-theme system  
**Created:** 2026-11-29

This document is the source of truth for SHIORI's visual identity. Repository inspection for Prompt 04 found no existing `docs/BRANDING.md`. It records the five established Japanese Archive anchors and the complete supporting palettes introduced with the semantic theme system. The five primary anchors are unchanged.

## 1. Visual direction and identity anchors

SHIORI uses a restrained Japanese Archive direction: archival materials, ink, warm graphite, paper, careful hierarchy and compact information density. It is not a generic dark dashboard.

| Identity token | Hex | Meaning |
|---|---:|---|
| Ink | `#111416` | Main background |
| Iron | `#202528` | Primary surface |
| Ash | `#353B3C` | Border and secondary neutral |
| Vermilion | `#B84636` | Restrained accent |
| Washi | `#D6CCB9` | Primary text |

These five values are fixed. Supporting semantic values preserve their character while providing readable interactive and accessibility states.

## 2. Stable theme inventory

| Visible name | Stable ID | Mode | Direction |
|---|---|---|---|
| Japanese Archive | `japanese_archive` | Dark | Ink, iron, ash, vermilion and washi |
| Ink Mono | `ink_mono` | Dark | Monochrome graphite |
| Warm Washi | `warm_washi` | Light | Warm paper, charcoal and red-brown |
| Iron Forge | `iron_forge` | Dark | Industrial graphite and muted copper |
| Midnight Indigo | `midnight_indigo` | Dark | Deep navy and subdued indigo |
| Moss Archive | `moss_archive` | Dark | Dark green archive and earthy neutrals |

Identifiers are stable settings keys. Visible-name changes must not rename an ID.

## 3. Shared semantic tokens

Every theme supplies the same 21 opaque sRGB tokens: the requested 20 plus `selection_foreground`, which keeps selected text independently readable.

| Token | Purpose |
|---|---|
| `background` | Main application canvas |
| `surface` | Standard panels |
| `surface_elevated` | Popups, windows and elevated controls |
| `border` | Panel and window outlines |
| `border_subtle` | Quiet separators and inactive outlines |
| `text_primary` | Primary content |
| `text_secondary` | Secondary descriptions |
| `text_muted` | Captions and metadata; still readable |
| `accent` | Brand emphasis, not default body text |
| `accent_hover` | Hovered interactive outline |
| `accent_active` | Pressed/active control fill |
| `accent_foreground` | Foreground for accent-filled controls |
| `selection` | Selected text/row background |
| `selection_foreground` | Readable foreground on selection |
| `success` | Success status foreground |
| `warning` | Warning status foreground |
| `error` | Error status foreground |
| `focus` | Keyboard focus and selection indicator |
| `disabled_text` | Explicit disabled text |
| `disabled_surface` | Explicit disabled control surface |
| `hyperlink` | Link foreground |

Selection uses a dedicated foreground and a visible focus-coloured outline; it is not communicated by background hue alone.

## 4. Official semantic palettes

All values are canonical opaque sRGB values. These tables are mirrored in `src/theme/definitions.rs`.

### Japanese Archive (default)

| Token | Hex | Token | Hex |
|---|---:|---|---:|
| background | `#111416` | surface | `#202528` |
| surface_elevated | `#282E31` | border | `#353B3C` |
| border_subtle | `#2B3031` | text_primary | `#D6CCB9` |
| text_secondary | `#B5AA96` | text_muted | `#A69A87` |
| accent | `#B84636` | accent_hover | `#C65B49` |
| accent_active | `#983B2E` | accent_foreground | `#FFF3E8` |
| selection | `#563027` | selection_foreground | `#F3E8D6` |
| success | `#82B69A` | warning | `#D9B36F` |
| error | `#E38D80` | focus | `#E0A08E` |
| disabled_text | `#B0A795` | disabled_surface | `#303536` |
| hyperlink | `#E2A18E` | | |

### Ink Mono

| Token | Hex | Token | Hex |
|---|---:|---|---:|
| background | `#151515` | surface | `#202020` |
| surface_elevated | `#2A2A2A` | border | `#494949` |
| border_subtle | `#363636` | text_primary | `#E5E5E5` |
| text_secondary | `#C0C0C0` | text_muted | `#AFAFAF` |
| accent | `#B7B7B7` | accent_hover | `#D0D0D0` |
| accent_active | `#9C9C9C` | accent_foreground | `#141414` |
| selection | `#454545` | selection_foreground | `#F1F1F1` |
| success | `#9BC0A7` | warning | `#D5BD88` |
| error | `#DB9A92` | focus | `#D4D4D4` |
| disabled_text | `#B8B8B8` | disabled_surface | `#303030` |
| hyperlink | `#D0D0D0` | | |

### Warm Washi

| Token | Hex | Token | Hex |
|---|---:|---|---:|
| background | `#E9E0D1` | surface | `#F1E9DD` |
| surface_elevated | `#F6EFE4` | border | `#B6A994` |
| border_subtle | `#D6CBBB` | text_primary | `#292722` |
| text_secondary | `#49443B` | text_muted | `#5F584D` |
| accent | `#8D4033` | accent_hover | `#773329` |
| accent_active | `#64271F` | accent_foreground | `#FFF4E8` |
| selection | `#DCC0AE` | selection_foreground | `#30251F` |
| success | `#3F684F` | warning | `#79551F` |
| error | `#8B332D` | focus | `#71382D` |
| disabled_text | `#615B50` | disabled_surface | `#DED4C4` |
| hyperlink | `#743B31` | | |

### Iron Forge

| Token | Hex | Token | Hex |
|---|---:|---|---:|
| background | `#17191A` | surface | `#242729` |
| surface_elevated | `#303537` | border | `#4A5051` |
| border_subtle | `#363B3D` | text_primary | `#E0DED7` |
| text_secondary | `#BEBBB2` | text_muted | `#A7A49A` |
| accent | `#B77D5D` | accent_hover | `#C99170` |
| accent_active | `#C18763` | accent_foreground | `#191714` |
| selection | `#4A352C` | selection_foreground | `#F4E4D8` |
| success | `#8CAF94` | warning | `#D3AE70` |
| error | `#E18A7F` | focus | `#D6A07F` |
| disabled_text | `#B1AEA5` | disabled_surface | `#33393B` |
| hyperlink | `#D6A07F` | | |

### Midnight Indigo

| Token | Hex | Token | Hex |
|---|---:|---|---:|
| background | `#111522` | surface | `#1B2133` |
| surface_elevated | `#252D43` | border | `#414B66` |
| border_subtle | `#2F3850` | text_primary | `#E0E4F0` |
| text_secondary | `#BEC7DB` | text_muted | `#AAB5CC` |
| accent | `#8798C8` | accent_hover | `#A2B0D8` |
| accent_active | `#9AAAD4` | accent_foreground | `#111827` |
| selection | `#354365` | selection_foreground | `#F0F2FA` |
| success | `#8AB69B` | warning | `#D4B77C` |
| error | `#DF9292` | focus | `#AAB9E4` |
| disabled_text | `#B0B9CE` | disabled_surface | `#2A3248` |
| hyperlink | `#AAB9E4` | | |

### Moss Archive

| Token | Hex | Token | Hex |
|---|---:|---|---:|
| background | `#121916` | surface | `#1E2A23` |
| surface_elevated | `#2A382F` | border | `#435249` |
| border_subtle | `#303D35` | text_primary | `#DDE4D9` |
| text_secondary | `#BBC8B9` | text_muted | `#A8B8A6` |
| accent | `#91A77C` | accent_hover | `#A9BA94` |
| accent_active | `#A1B38B` | accent_foreground | `#172018` |
| selection | `#354A3B` | selection_foreground | `#EFF5E9` |
| success | `#91BA93` | warning | `#D0B77B` |
| error | `#D99182` | focus | `#B8C9A3` |
| disabled_text | `#B1BDAF` | disabled_surface | `#2B3830` |
| hyperlink | `#B8C9A3` | | |

## 5. Shared geometry and typography

Geometry is shared by all six themes; switching colour theme does not change layout density.

### Spacing

| Token | Value (logical points) |
|---|---:|
| xs | 4 |
| sm | 8 |
| md | 12 |
| lg | 16 |
| xl | 24 |
| 2xl | 32 |
| compact | 8 |
| standard | 12 |
| panel | 16 |

### Corner radii

| Element | Value (logical points) |
|---|---:|
| Buttons | 5 |
| Inputs | 5 |
| Compact cards | 6 |
| Dialogs | 7 |
| Icon containers | 5 |

### Desktop geometry

| Token | Value (logical points) |
|---|---:|
| Toolbar height | 48 |
| Standard control height | 28 |
| Sidebar width | 168 |
| Inspector default width | 256 |
| Inspector minimum width | 220 |
| Inspector maximum width | 340 |

These retain the existing Prompt 03 shell dimensions where present and use the compact scale requested for Prompt 04.

### Typography scale

| Token | Size (logical points) |
|---|---:|
| Caption | 10 |
| Small | 11 |
| Body | 14 |
| Title | 16 |
| Heading | 22 |

The system keeps egui's existing default font families. It adds no font asset and does not rebuild fonts during theme changes.

## 6. Usage rules

- Use semantic tokens, not ad-hoc RGB values, in screens and widgets.
- Use `accent` for restrained emphasis; do not assume it is suitable for body text.
- Use `accent_foreground` only on an accent-filled control.
- Use `selection` with `selection_foreground` and a visible indicator.
- Keep muted text readable.
- Use explicit disabled tokens for custom disabled controls. egui 0.37 native disabled visuals are alpha-based; the theme mapping retains readable native alpha and provides a complete explicit disabled widget style.
- Status colours must be accompanied by visible text or an icon/label, not colour alone.
- Keep semantic roles identical across all themes. Do not branch UI behavior on theme identity.

## 7. Accessibility baseline

Contrast tests use the WCAG relative-luminance formula:

- Normal readable text: at least 4.5:1.
- Focus and meaningful non-text indicators: at least 3:1.
- Selection text: at least 4.5:1, plus a focus-coloured outline.
- Disabled text: at least 4.5:1 against its disabled surface; the native egui alpha treatment is tested separately.
- Hyperlink and success/warning/error foregrounds: at least 4.5:1 against the standard surface.

These are engineering contrast checks, not a claim of WCAG certification. Manual keyboard, screen-reader and platform testing remains necessary.
