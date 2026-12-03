# SHIORI Dependency Audit

**Audit date:** 2026-12-03  
**Stage 05.1 starting main:** `876a84f033e454965939a6d7db8c8f5b4c086227`  
**Stage 05 merge:** `85aa172c3641ac0a24a1c2d997918dd2187a252f`  
**Stage 05.1 hygiene PR:** [#3](https://github.com/raynottt/shiori/pull/3) — open and not merged when Stage 06 started  
**Stage 06 branch:** `stage-06-local-storage-engine`

## Direct dependencies

| Crate | Exact manifest version | Features | Purpose | License |
|---|---:|---|---|---|
| eframe | 0.37.0 | default-features=false; default_fonts, glow, x11 | Native eframe/egui window and explicit glow renderer | Apache-2.0 OR MIT |
| rusqlite | 0.43.0 | default-features=false; bundled | SQLite access and transactions | MIT |
| unicode-normalization | 0.1.26 | default std | NFKC tag-key normalization | MIT OR Apache-2.0 |
| blake3 | 1.8.8 | default-features=false | Incremental content-addressed file identity | CC0-1.0 OR Apache-2.0 OR Apache-2.0 WITH LLVM-exception |

The BLAKE3 dependency is the official Rust implementation. It is used through `blake3::Hasher::update` as a streaming digest. The manifest disables default features; no rayon or mmap feature is selected. No async runtime, ORM, filesystem abstraction framework, general-purpose JSON library, HTTP client, image decoder, or new UI framework was added.

## Lockfile and Stage 05.1 prerequisite state

At the beginning of Stage 06, the latest `main` did not yet contain `Cargo.lock`. Stage 05.1 PR #3, which adds the lockfile and formatting cleanup, was open and not merged. Its actual lockfile and rustfmt-only source changes were carried into the isolated Stage 06 branch as a narrowly scoped reproducibility prerequisite; this does not mean PR #3 was merged into `main`.

The lockfile is format v4. Stage 06 CI uses Cargo 1.95.0 to resolve the new direct dependency and commits the Cargo-generated lockfile to the feature branch. All validation after bootstrap uses `--locked`. The source manifest pins BLAKE3 to `=1.8.8`; no other direct dependency requirement was changed.

## Feature graph policy

The Windows workflow runs:

```text
cargo tree -e features --locked
```

and fails if active feature-tree entries contain `wgpu` or `egui-wgpu`. The existing glow renderer remains selected. A downloaded optional crate archive is not evidence that a feature is active; the audit reports the active feature tree separately from cargo download/cache contents.

## Native SQLite

- rusqlite 0.43.0 uses libsqlite3-sys 0.40.0.
- The `bundled` feature compiles the SQLite C source for the target instead of depending on a host SQLite DLL.
- SQLite is public domain; rusqlite and libsqlite3-sys are MIT.
- No complete SPDX report for all transitive dependencies was generated in Stage 06.

## MSRV and platform verification

The project declares Rust 1.95.0. Stage 06 Windows CI installs that exact toolchain and runs locked check/test/release commands in a dedicated job. Stable Windows x64/MSVC checks run in parallel. Exact command results and run identifiers are recorded in `docs/STORAGE_IMPLEMENTATION_REPORT.md` after the final validation run.

No runtime renderer, GUI launch, installer or performance claim is based solely on the feature graph or compilation.
