# SHIORI Theme System Report

**Task:** Prompt 04 — Semantic Design System & Six Official Themes  
**Date:** 2026-11-29  
**Repository:** https://github.com/raynottt/shiori  
**Branch:** main  
**Status:** Source implementation committed; Cargo and GUI validation outstanding.

## 1. Summary

The temporary Prompt 03 palette has been replaced with a static semantic theme architecture. Six complete themes share one token model. Japanese Archive remains the default. A compact theme selector in the existing toolbar switches the active theme in memory and applies the new egui style without reconstructing the application.

The implementation adds no dependency, persistent settings, database, file storage, workers, image loading, theme animation or new application shell. The existing shell remains a minimal placeholder and now consumes semantic colours and shared geometry tokens.

## 2. Repository and documentation audit

Inspected before editing:

- `docs/ARCHITECTURE.md`
- `docs/ROADMAP.md`
- `docs/PERFORMANCE_PLAN.md`
- `docs/DEPENDENCY_AUDIT.md`
- `src/main.rs`
- `src/lib.rs`
- `src/app/state.rs`
- `src/ui/mod.rs`
- `src/ui/style.rs`
- `src/ui/shell.rs`
- `Cargo.toml`
- `docs/FOUNDATION_REPORT.md`

The requested `docs/BRANDING.md` did not exist in the repository (GitHub contents API returned 404). The architecture document defines the five Japanese Archive identity anchors and all six theme names, but not complete supporting palettes or the full geometry scale. This task created `docs/BRANDING.md` as the authoritative reference, preserving the five anchors exactly and recording the complete palettes and design scale introduced here.

The current app has no catalogue/database state. Its application state now owns one runtime `ThemeId`; there is no library data to reload or recreate during switching.

## 3. Architecture

### Theme identifiers and static registry

`src/theme/definitions.rs` owns the six `ThemeId` variants, stable snake-case identifiers, reverse ID resolution, a fixed six-ID list, an immutable static array of complete `ThemeDefinition` values and static-reference lookup.

### Semantic tokens

Every theme provides the same 21 fields: the 20 requested colour tokens plus `selection_foreground`, so selected text does not depend on the accent or body-text token.

### Shared design scale

`src/theme/design.rs` separates geometry and typography from colours. It centralizes the 4/8/12/16/24/32 spacing scale, compact/standard/panel spacing, corner radii, shell dimensions, a 28-point control height and compact typography sizes.

### egui mapping

`src/theme/egui.rs` is the single conversion point for egui 0.37. It maps panel/window/popup surfaces, text, links, selection, input backgrounds, IME/text-cursor focus, borders and all five widget states: noninteractive, inactive, hovered, active and open.

Dark themes start from `Visuals::dark()`; Warm Washi starts from `Visuals::light()`. The mapping then replaces relevant visual fields with SHIORI tokens. egui 0.37 does not expose independent success or disabled colour slots in `Visuals`; status colours remain accessible in the semantic model, and `disabled_widget_visuals()` supplies explicit disabled styles to custom controls. Native disabled widgets retain egui's alpha treatment with a readable alpha value.

Selection uses a dedicated foreground and a high-contrast outline. It is not communicated by fill colour alone.

### Runtime state and switching

`ShioriApp` owns the selected `ThemeId`. Japanese Archive is selected at construction and its style is applied once. The toolbar selector changes this ID; after a change, the app applies the new `Style` once. It does not reconstruct `ShioriApp`, reload application state, change the renderer or touch image state.

The ID is runtime-only. The future SQLite settings stage can persist `ThemeId::stable_id()` and resolve it through `ThemeId::from_stable_id()`. No fake persistence was added.

## 4. Theme inventory

| Theme | Stable identifier | Mode |
|---|---|---|
| Japanese Archive (default) | `japanese_archive` | Dark |
| Ink Mono | `ink_mono` | Dark |
| Warm Washi | `warm_washi` | Light |
| Iron Forge | `iron_forge` | Dark |
| Midnight Indigo | `midnight_indigo` | Dark |
| Moss Archive | `moss_archive` | Dark |

All token values are recorded in `docs/BRANDING.md`.

## 5. Contrast and accessibility

A testable WCAG relative-luminance contrast helper is in `src/theme/contrast.rs`. Unit tests cover:

- Primary text against background and standard surface.
- Secondary and muted text against standard surface.
- Hyperlink and success/warning/error foregrounds against standard surface.
- Focus against background and surface at the 3:1 non-text baseline.
- Selected text against selection fill at 4.5:1.
- Accent foreground against base and active accent fills at 4.5:1.
- Explicit disabled text/surface and a simulated native egui disabled alpha.
- Theme completeness and mapping of the selected/focused states.

The tests are present in source but have **not been executed**, because Cargo is unavailable in the current environment. No WCAG certification is claimed. Manual keyboard, assistive-technology and platform verification remains outstanding.

## 6. Performance characteristics

- Theme definitions are held in an immutable static array.
- Theme lookup returns a static reference and does not allocate.
- The render loop reads the current static definition; it does not rebuild palettes.
- egui style is cloned and applied only at startup or after a selection change.
- Existing font definitions are retained; no fonts or font atlases are loaded by SHIORI.
- No worker, timer, animation, image, database operation, renderer restart or catalogue reload is involved.

These are source-level design properties, not measured results. Theme-switch latency, allocations and process memory have not been benchmarked. Application memory targets remain unmeasured.

## 7. Tests and validation

The requested checks could not run because `cargo`, `rustc` and `rustup` are not installed in the execution environment:

| Command | Result |
|---|---|
| `cargo fmt --all -- --check` | Not run — Cargo unavailable |
| `cargo check --locked` | Not run — Cargo unavailable |
| `cargo test --locked` | Not run — Cargo unavailable |

`Cargo.lock` remains absent from the Prompt 03 foundation. It must be generated by Cargo from the manifest and committed before `--locked` validation can succeed. No lockfile was fabricated.

No compiler or test pass is claimed.

## 8. Visual verification

The executable could not be built or launched. None of the six themes has been visually inspected in a running window. The 900 × 600 minimum layout, high-DPI behavior, keyboard focus, hover/disabled states and light-theme rendering still require a graphical Windows test machine.

## 9. Files changed

New:

- `src/theme/mod.rs`
- `src/theme/definitions.rs`
- `src/theme/design.rs`
- `src/theme/contrast.rs`
- `src/theme/egui.rs`
- `src/theme/tests.rs`
- `docs/BRANDING.md`
- `docs/THEME_SYSTEM_REPORT.md`

Modified:

- `src/lib.rs`
- `src/app/state.rs`
- `src/ui/style.rs`
- `src/ui/shell.rs`
- `docs/ROADMAP.md`

No files were removed. No dependency or font asset was added.

## 10. Known limitations and deferred work

- Stage 0 still lacks a Cargo-generated lockfile and compiler/runtime validation.
- Theme contrast tests exist but remain unexecuted.
- The theme system has not been launched/visually reviewed on Windows or high-DPI displays.
- Theme selection is not persisted; the integration point is the future SQLite settings table.
- The current UI shell remains a placeholder; full navigation and reusable components belong to Prompt 05 / Stage 2.
- Physical asset storage remains Stage 10; image preview infrastructure remains Stage 11.
- Theme performance has not been measured against a release build.

## 11. Next stage

Recommend **Prompt 05 — Application Shell, Navigation & Reusable UI Components** (Stage 2). Do not automatically begin the next stage.
