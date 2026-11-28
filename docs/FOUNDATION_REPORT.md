# SHIORI Foundation Report

**Task:** Prompt 03 — Application Foundation  
**Date:** 2026-11-28  
**Repository:** https://github.com/raynottt/shiori  
**Branch:** main  
**Status:** Source committed; Stage 0 validation is incomplete.

## 1. Summary

A minimal native SHIORI application source foundation has been added. It contains:

- A Cargo package manifest.
- A stable Rust toolchain selection.
- A library crate root and native binary entry point.
- eframe 0.37.0 with glow explicitly selected.
- A small application type using the eframe 0.37 App API.
- A three-zone UI shell: left navigation, central workspace and right inspector.
- A centralized temporary Japanese Archive bootstrap palette.
- A README with build and renderer-verification commands.

The source has **not** been compiled or launched in the available execution environment. This is not yet a verified runnable build.

## 2. Repository inspection

Before implementation, the GitHub repository tree was inspected. It contained the six Prompt 02 design documents and no Cargo manifest, lockfile, Rust source, tests, assets or build configuration. The six architecture/design documents were preserved. The ROADMAP was updated only to reflect the user's explicit scheduling decision: physical asset storage-engine implementation is Stage 10, not an early prerequisite.

No existing Rust implementation was replaced.

## 3. Files created

| File | Purpose |
|---|---|
| Cargo.toml | Minimal package manifest and explicit eframe features |
| rust-toolchain.toml | Selects stable Rust and rustfmt |
| .gitignore | Ignores Cargo build output under /target |
| README.md | Project summary, prerequisites and build/renderer commands |
| src/main.rs | Native entry point, window options and explicit renderer |
| src/lib.rs | Library crate root and application name constant |
| src/app/mod.rs | Application module boundary |
| src/app/state.rs | Minimal eframe App implementation |
| src/ui/mod.rs | UI module boundary |
| src/ui/shell.rs | Initial three-zone shell |
| src/ui/style.rs | Centralized temporary colors and egui visuals |
| docs/FOUNDATION_REPORT.md | This implementation and validation report |

### Existing documentation

The six Prompt 02 documents remain present:

- docs/ARCHITECTURE.md
- docs/DATABASE_SCHEMA.md
- docs/STORAGE_DESIGN.md
- docs/PERFORMANCE_PLAN.md
- docs/DEPENDENCY_AUDIT.md
- docs/ROADMAP.md

Only ROADMAP.md was updated to move physical storage-engine implementation to Stage 10. The other five design documents were preserved.

## 4. Technology configuration

### Rust

- Edition: 2024.
- Declared minimum Rust: 1.95, matching eframe 0.37.0's published MSRV.
- Toolchain channel: stable.
- Rust 1.100.1 was the latest stable release on the report date, according to the official Rust release announcement. It is not installed in the execution environment.

### eframe / egui / glow

The manifest pins eframe exactly to 0.37.0 and disables default features. It enables:

- default_fonts
- glow
- x11

There is no separate direct egui dependency. Application code uses eframe::egui to avoid version mismatch.

The x11 feature is enabled to permit Linux/X11 development builds. Windows remains the primary target. No wayland feature is enabled.

### Explicit renderer selection

The native options set eframe::Renderer::Glow. The eframe source for 0.37.0 was inspected to verify the current API, including NativeOptions.renderer, run_native, App::ui and the egui Panel composition API.

The published eframe 0.37.0 manifest shows wgpu is part of eframe's default features. This project sets default-features = false and does not request wgpu or wgpu_no_default_features. The selected feature list is explicit.

**Important verification limitation:** The manifest does not request wgpu, but Cargo is unavailable, so cargo tree -e features could not be executed. The resolved dependency graph has not been inspected. Therefore the requirement that wgpu is absent from the resolved graph remains unverified, even though the manifest is configured to avoid enabling it.

Release/API references inspected:

- https://docs.rs/crate/eframe/0.37.0
- https://docs.rs/eframe/0.37.0/eframe/trait.App.html
- https://docs.rs/crate/eframe/0.37.0/source/Cargo.toml
- https://github.com/emilk/egui/blob/0.37.0/crates/egui/src/containers/panel.rs
- https://doc.rust-lang.org/releases.html

## 5. Window and shell

| Setting | Configured value |
|---|---|
| Window title | SHIORI |
| Initial logical size | 1280 × 800 |
| Minimum logical size | 900 × 600 |
| Resizable | Yes; native viewport default |
| Renderer | Glow, explicitly selected |
| Navigation | Library, Games, Collections, Storage |
| Center | Library placeholder |
| Inspector | Placeholder, 256-point initial width, 220–340-point range |

The shell is presentational only. Navigation labels are not fake interactive controls; no game, collection, mod, inspector-selection or storage functionality is implemented.

The window and shell have not been visually checked at the minimum size because no GUI launch was possible.

## 6. Cargo.lock status

**Cargo.lock has not been created.**

The container has git but does not have cargo, rustc or rustup. An attempt to reach the official Rust distribution host from the container also failed because external DNS/network access is unavailable.

A lockfile must be generated by Cargo from the actual manifest and dependency index. It must not be fabricated or copied from an unrelated workspace. Generate it with cargo generate-lockfile (or the first normal Cargo build) once Cargo is available, inspect it, and commit it. This is an explicit outstanding Stage 0 file requirement.

## 7. Build and validation

The following commands were requested but could not run because cargo is not installed (shell exit code 127):

| Command | Actual result |
|---|---|
| cargo fmt --check | Not run — cargo not found |
| cargo check | Not run — cargo not found |
| cargo test | Not run — cargo not found |
| cargo build --release | Not run — cargo not found |
| cargo tree -e features | Not run — cargo not found |
| cargo generate-lockfile | Not run — cargo not found |

No Cargo.lock was generated. No compiler warnings or errors were collected. No release binary or binary-size measurement exists.

The eframe/egui 0.37.0 source and manifest were inspected remotely for API and feature configuration, but this does not replace compilation.

## 8. Runtime and GUI verification

The executable was **not launched**. A native window was not visually verified. The runtime environment is Linux x86_64, but the available container is not configured with Rust tooling, and a graphical display being present would not by itself prove a successful launch.

Windows 10/11 x64 build and GUI verification remain outstanding.

## 9. Performance baseline

No application process was available to measure.

| Metric | Result |
|---|---|
| Build profile | Release build not produced |
| Operating system | Linux x86_64 container; not target Windows |
| Renderer | Glow selected in source; runtime not verified |
| Measurement time | Not available |
| Working set | Not measured |
| Private working set | Not measured |
| Private bytes / committed memory | Not measured |
| Idle CPU | Not measured |
| Startup duration | Not measured |
| Binary size | Not measured |

The 65 MiB idle target remains unverified. No memory or CPU optimization claim is made.

## 10. Scope intentionally deferred

This foundation does not include:

- SQLite implementation or migrations.
- Physical asset storage engine.
- File import, BLAKE3 hashing or deduplication.
- Background workers or channels.
- Network/provider integration.
- Image decoding or thumbnail cache.
- Functional game/collection/mod management.
- The six-theme system.

The physical storage-engine implementation is intentionally deferred to Stage 10, as directed. Its approved design remains documented in STORAGE_DESIGN.md.

## 11. Stage 0 acceptance comparison

| Stage 0 criterion | Status |
|---|---|
| Cargo.toml | Created |
| Cargo.lock | **Outstanding — Cargo unavailable** |
| rust-toolchain.toml | Created |
| .gitignore | Created |
| README.md | Created |
| src/main.rs | Created |
| src/lib.rs | Created |
| Minimal app/UI modules | Created |
| eframe configured | Manifest created with eframe 0.37.0 |
| egui UI source | Created using eframe::egui |
| Glow explicitly selected | Yes in manifest and NativeOptions source |
| wgpu absent from resolved feature tree | **Unverified — cargo tree unavailable** |
| Native resizable SHIORI window source | Created; launch unverified |
| Three-zone UI shell source | Created; visual verification outstanding |
| No database/storage/workers/network/images/six themes | Respected |
| cargo fmt/check/test/release build | **Not run — Cargo unavailable** |
| Windows release GUI launch | **Not performed** |
| Real performance measurements | **Unavailable** |
| Foundation report | Created |

**Stage 0 is not yet fully accepted.** The source files are committed, but Cargo.lock generation, compiler/test validation, resolved feature-tree inspection and actual Windows GUI launch remain required.

## 12. Next actions

To finish Stage 0 on a machine with the stable Rust toolchain:

1. Run cargo generate-lockfile and commit the resulting Cargo.lock.
2. Run cargo fmt --check, cargo check and cargo test.
3. Run cargo tree -e features and verify glow is selected while wgpu and egui-wgpu are absent.
4. Run cargo build --release.
5. Launch the Windows release executable and visually inspect the 1280 × 800 and 900 × 600 layouts.
6. Measure Windows working set, private working set, private bytes and idle CPU separately.

The next product stage remains Stage 1 — Design System. Do not begin Stage 10 storage-engine implementation as part of Prompt 03.
