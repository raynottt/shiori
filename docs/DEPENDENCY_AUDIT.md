# SHIORI Dependency Audit

**Audit date:** 2026-12-02  
**Baseline:** main commit 4a500bb46bab3da68f2685719f5e8c39592cdf51  
**Status:** Direct dependency decisions recorded; resolved feature graph unavailable

## Existing native stack

- eframe is pinned to 0.37.0.
- Default features remain disabled.
- Enabled eframe features remain default_fonts, glow and x11.
- Rust edition remains 2024 and the declared project toolchain is 1.95.
- The existing explicit glow renderer, UI modules and six themes are unchanged.

## Added direct dependencies

| Crate | Exact version | Features | Purpose | License / MSRV |
|---|---|---|---|---|
| rusqlite | 0.43.0 | default-features=false; bundled | SQLite API, parameters, transactions and typed values | MIT; crate MSRV 1.89, below project Rust 1.95 |
| unicode-normalization | 0.1.26 | default std | Unicode NFKC tag-key normalization | MIT OR Apache-2.0; crate MSRV 1.36 |

No ORM, migration framework, pool, async runtime, JSON framework, BLAKE3 implementation, network client or image decoder was added.

## SQLite build strategy

rusqlite 0.43.0 uses libsqlite3-sys 0.40.0 and its bundled SQLite C source, version 3.54.1. SQLite is public domain; rusqlite and libsqlite3-sys are MIT licensed. The bundled feature uses the native cc build helper and avoids depending on a host SQLite DLL, pkg-config installation or vcpkg-discovered SQLite library. This is the selected Windows 10/11 x64 packaging strategy.

Bundling compiles the C source as part of the application build. It reduces runtime version drift across target machines but adds native C compilation to the build. default-features = false avoids optional rusqlite capabilities such as statement caching, backup, incremental BLOB APIs, chrono, JSON, URL, UUID, extension loading and SQLCipher. The bundled feature enables modern SQLite bindings.

## Unicode normalization dependency

unicode-normalization 0.1.26 supplies NFKC compatibility normalization and depends on tinyvec. It has no application runtime service or I/O. Tag display spelling remains separate from the normalized key. The implementation performs Unicode lowercase conversion after NFKC; this is not full Unicode case folding.

## Dependency graph and license review status

The expected SQLite dependency path is rusqlite 0.43.0 → libsqlite3-sys 0.40.0 → bundled SQLite source plus the native cc build helper. Tag normalization adds unicode-normalization 0.1.26 and tinyvec.

**The exact resolved Cargo graph has not been observed.** No Cargo.lock existed on the inspected branch and Cargo is not installed in the task workspace. Therefore cargo tree -e features, transitive versions, duplicate-version analysis, final build-helper versions and a complete resolved-license graph could not be generated. No lockfile was fabricated.

After Rust 1.95 and Cargo are available, run:

~~~text
cargo generate-lockfile
cargo fmt --all -- --check
cargo check
cargo test
cargo build --release
cargo tree -e features
~~~

Review the resolved graph to confirm eframe remains glow-only and neither wgpu nor egui-wgpu is introduced transitively. Confirm the actual SQLite runtime with the Rust connection diagnostics test. Do not infer runtime version, memory use or successful Windows linking solely from crate metadata.

## Windows build considerations

The bundled C build requires a working C compiler toolchain accepted by the cc crate. Windows 10/11 x64 MSVC remains the primary target, so validate from a Visual Studio Build Tools environment on Windows. The actual MSVC build was not available in this task environment.
