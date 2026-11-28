# SHIORI

SHIORI is a local-first desktop archive for cataloguing and organizing video game modifications. It is built with stable Rust, eframe, egui and the glow renderer.

This repository currently contains the Prompt 03 application foundation: a native window and minimal three-zone UI shell. Catalog persistence, mod management, physical file storage, image handling, networking and the six-theme design system are intentionally not implemented at this stage.

## Requirements

- Rust stable via rustup.
- Rust 1.95 or newer (the declared minimum required by eframe 0.37.0).
- Windows 10/11 x64 is the primary target.
- Linux development builds use the X11 backend feature. The host needs the corresponding X11 development libraries.

## Build and run

From the repository root:

```sh
rustup update stable
cargo fmt --check
cargo check
cargo test
cargo tree -e features
cargo build --release
cargo run --release
```

On the first Cargo invocation, Cargo resolves dependencies and generates Cargo.lock. Commit the generated lockfile with the application source; do not hand-author it.

For the required renderer verification, inspect the output of:

```sh
cargo tree -e features
```

The eframe dependency disables default features and explicitly enables `default_fonts`, `glow` and `x11`. The application sets `NativeOptions::renderer` to `Renderer::Glow`. The resolved feature tree must contain glow and must not contain wgpu or egui-wgpu.

## Current foundation

- Native window title: SHIORI
- Initial logical size: 1280 × 800
- Minimum logical size: 900 × 600
- Left navigation labels: Library, Games, Collections, Storage
- Central Library placeholder
- Right Inspector placeholder
- Temporary colors centralized in `src/ui/style.rs`

The navigation items are presentational placeholders, not functional navigation.

## Project documentation

See [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md), [docs/ROADMAP.md](docs/ROADMAP.md), and the other design documents in `docs/`. The physical storage-engine implementation is deliberately scheduled for a later stage; its architecture is already documented separately.
