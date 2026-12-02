# SHIORI Dependency Audit

**Status:** Database dependency decision implemented in the manifest; Cargo resolution/build is pending.  
**Audit date:** 2026-12-02  
**Related:** [Architecture](ARCHITECTURE.md) · [Database schema](DATABASE_SCHEMA.md) · [Performance plan](PERFORMANCE_PLAN.md)

## 1. Existing native stack (preserved)

The manifest retains the existing native application dependency without modification:

```toml
eframe = {
    version = "=0.37.0",
    default-features = false,
    features = ["default_fonts", "glow", "x11"],
}
```

The app explicitly selects `eframe::Renderer::Glow`. No wgpu feature, `egui-wgpu`, WebView, async runtime, ORM, connection pool, database server or alternate UI runtime was added.

The repository toolchain file requests stable Rust with `rustfmt`; the package uses edition 2024 and declares Rust 1.95. The current environment did not have Cargo or rustc, so the manifest could not be resolved or built here.

## 2. Selected SQLite binding

`Cargo.toml` now declares exactly:

```toml
rusqlite = {
    version = "=0.43.0",
    default-features = false,
    features = ["bundled"],
}
```

Reasons:

- `rusqlite` provides an explicit, synchronous, connection-oriented API suitable for a single owner now and a dedicated worker later.
- Pinning the exact release keeps the chosen binding predictable; updating it requires an intentional review.
- `bundled` compiles SQLite from the source embedded in `libsqlite3-sys`, avoiding dependence on an arbitrary system SQLite DLL on Windows.
- `default-features = false` avoids enabling rusqlite's default statement-cache and wasm support features when the application does not need them.
- No ORM or migration framework is involved; SQL is explicit and versioned in this repository.

### 2.1 Source package metadata

Verified against the upstream `rusqlite` v0.43.0 manifest:

| Package | Version | Edition | Declared MSRV | License |
|---|---:|---|---:|---|
| `rusqlite` | 0.43.0 | 2024 | Rust 1.89 | MIT |
| `libsqlite3-sys` (direct native dependency declared by rusqlite) | 0.40.0 | 2024 | Rust 1.88 | MIT |

The project's Rust 1.95 floor exceeds those declared MSRVs. The source snapshot for rusqlite v0.43.0 identifies bundled SQLite **3.54.1**. SQLite itself is public domain. The selected `bundled` feature maps to `libsqlite3-sys`'s bundled SQLite compilation and bundled bindings. The `cc` crate is used by that build path to compile SQLite.

The crate-level feature manifest declares `bundled` as enabling `libsqlite3-sys?/bundled` and `modern_sqlite`. The resolved feature graph for this SHIORI manifest has not been generated in this environment; transitive build dependencies, target-specific dependencies and final enabled eframe features must still be confirmed with Cargo.

### 2.2 Security and compatibility note

The selected bundled SQLite 3.54.1 is newer than the SQLite 3.54.0 fix boundary recorded in RustSec advisory RUSTSEC-2026-0459 for the WAL/page-cache disclosure. The advisory marks `libsqlite3-sys >=0.39.0` patched; this selection uses 0.40.0 and bundles 3.54.1. This statement concerns the selected bundled source version, not a measured executable runtime. The advisory and dependency upgrade should be rechecked when updating crates.

### 2.3 Windows build implications

Bundled mode removes the runtime system-SQLite lookup but compiles SQLite as part of the Rust build. Windows packaging/CI must have the selected MSVC Rust target and compatible native build tools. A clean Windows x64 build remains a required validation; it has not been run here.

## 3. Feature and dependency scope

| Dependency/capability | Status | Notes |
|---|---|---|
| `eframe = 0.37.0` | Preserved | `default-features = false`, `default_fonts`, `glow`, `x11` |
| `rusqlite = 0.43.0` | Added | Exact version; defaults off; bundled SQLite only |
| `libsqlite3-sys = 0.40.0` | Transitive expected | Declared by rusqlite; bundled path compiles SQLite from source |
| `cc` | Transitive build dependency expected | Native SQLite compilation; not a runtime application framework |
| `serde` / `serde_json` | Not added | Settings accept one serialized text value; no serialization boundary justified in the database crate |
| BLAKE3 implementation | Not added | Digest is stored as a 32-byte value; hashing begins in Stage 06 |
| `tempfile` | Not added | File-backed test paths use the system temp directory and explicit cleanup |
| Tokio / async runtime | Not added | Database API is synchronous |
| ORM / migration framework | Not added | SQL migration and repositories are explicit |
| Connection pool | Not added | One owned connection |
| wgpu / egui-wgpu | Not intentionally enabled | Full resolved feature graph still needs `cargo tree -e features` verification |

No `Cargo.lock` was generated because Cargo is unavailable in the implementation environment. Do not treat the absent lockfile as an intentionally omitted application policy; commit the generated lockfile once a real Cargo resolution has been run and reviewed.

## 4. Licensing

- `rusqlite` and `libsqlite3-sys` declare MIT licenses in their upstream manifests.
- SQLite is public-domain software.
- This is not a complete transitive-license audit. The exact graph and notices for the `cc` build dependency and all resolved transitive crates must be reviewed from `cargo tree`/license tooling before release packaging.

## 5. Required local/CI verification

Run these commands on a machine with the Rust stable 1.95 toolchain and Windows MSVC build tools, preferably on Windows x64:

```text
rustc --version
cargo --version
cargo metadata --format-version 1
cargo tree -e features
cargo tree -i rusqlite
cargo fmt --all -- --check
cargo check
cargo test
cargo build --release
```

Confirm from actual output:

1. `rusqlite` resolves to exactly 0.43.0 and `libsqlite3-sys` to 0.40.0.
2. Bundled SQLite reports runtime version 3.54.1.
3. `eframe` uses glow and neither `wgpu` nor `egui-wgpu` is in the resolved feature graph.
4. No unnecessary Tokio/runtime, ORM or pool appears.
5. The generated application `Cargo.lock` is committed.
6. Direct and transitive licenses, build-script behavior, x86_64-pc-windows-msvc compilation and release packaging are reviewed.

## 6. Validation state in this audit

- Source manifests and feature declarations were reviewed from the upstream v0.43.0 sources.
- Python SQLite DDL validation was performed separately and is documented in the implementation report.
- No Cargo metadata, lock resolution, dependency tree, Rust formatting, compile, test or release build could be executed because `cargo`, `rustc` and `rustfmt` are not installed in the current environment.
- No system SQLite runtime diagnostic was run. The 3.54.1 value is the upstream bundled-source version expected from this dependency selection, not a runtime value observed in a SHIORI executable.
