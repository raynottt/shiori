# SHIORI — Product & Engineering Roadmap

**Authoritative roadmap:** 12 stages (01–12)  
**Updated:** 2026-12-03  
**Current branch:** main  
**Stage 05 merge commit:** 85aa172c3641ac0a24a1c2d997918dd2187a252f

This document supersedes the earlier experimental Stage 0–11 roadmap. Prompt numbers and roadmap stage numbers now align: Prompt 05 implements Stage 05, Prompt 06 implements Stage 06, and so on.

## 1. Product direction

SHIORI is a native, local-first desktop archive and library for video game modifications. It helps users catalogue games, organize collections, preserve mod metadata and source links, and manage reusable local mod files.

SHIORI is an archive and organization tool, not a mod installer or deployment manager. It must not automatically install modifications, overwrite game files, or change game directories.

Core principles:

1. **Data integrity first.** User catalogue data and mod archives must not be silently lost.
2. **Local ownership.** Core library workflows must work offline; no mandatory account, cloud service, subscription, or telemetry.
3. **Native and lightweight.** Rust desktop application using eframe, egui and explicit glow rendering.
4. **Clear boundaries.** UI, application workflows, domain rules, SQLite metadata, and physical file storage remain separate responsibilities.
5. **Bounded resource use.** Long-running work, queues, buffers and caches must have explicit limits.
6. **Incremental delivery.** Each stage has a clear scope, acceptance criteria, tests and implementation report.

## 2. Technology and non-negotiable constraints

| Area | Decision |
|---|---|
| Language | Stable Rust |
| Edition | Rust 2024 |
| Declared minimum Rust | 1.95 — verified by Windows x64/MSVC CI run 47026750777 |
| Desktop framework | eframe |
| UI | egui |
| Renderer | glow, explicitly selected |
| Database | SQLite |
| SQLite binding | rusqlite |
| Primary platform | Windows 10/11 x64 |
| Hashing | BLAKE3, introduced in Stage 06 |
| Main application architecture | Native Rust modular monolith |

Do not introduce Electron, Tauri, WebView, React, a JavaScript app runtime, wgpu, or egui-wgpu. Do not add an ORM, database server, general-purpose plugin framework, or asynchronous runtime without a demonstrated requirement and documented approval.

The five Japanese Archive identity anchors remain:

| Token | Value |
|---|---|
| Ink | #111416 |
| Iron | #202528 |
| Ash | #353B3C |
| Vermilion | #B84636 |
| Washi | #D6CCB9 |

The six official theme IDs and names are stable: Japanese Archive, Ink Mono, Warm Washi, Iron Forge, Midnight Indigo, and Moss Archive. Do not rename or repurpose them.

## 3. Stage overview

| № | Stage | Expected result | Current status |
|---:|---|---|---|
| 01 | System Instructions | Project constitution, roles, constraints and standards | Established |
| 02 | Repository Audit & Architecture | Repository assessment and architecture plan | Documented |
| 03 | Application Foundation | Minimal Rust + egui + glow application foundation | Implemented; compile/release build verified, GUI launch not manually verified |
| 04 | Design System | Six themes, design tokens and shared visual rules | Implemented; tests compiled and passed in Stage 05 CI, manual visual review outstanding |
| 05 | SQLite Data Layer | Schema, migrations, connection configuration and repositories | Merged; lockfile, formatting, stable and Rust 1.95 validation verified; close-out PR pending |
| 06 | Local Storage Engine | Physical file storage, hashing and deduplication | Planned |
| 07 | Main Application UI | Complete application shell and main workspaces | Planned |
| 08 | Games & Collections | User-facing game profiles and collection workflows | Planned |
| 09 | Mod Management | Mod catalogue, metadata, tags, asset associations and inspector | Planned |
| 10 | URL Import | User-initiated link import and metadata retrieval | Planned |
| 11 | Performance & Reliability | Profiling, hardening, backup/recovery and comprehensive testing | Planned |
| 12 | Release Preparation | Windows packaging and release readiness | Planned |

A merged pull request means the implementation is published in the repository. It does not automatically mean every runtime, visual, performance or release acceptance criterion has been verified.

## 4. Stage dependencies

| Stage | Depends on |
|---:|---|
| 01 | None |
| 02 | 01 |
| 03 | 02 |
| 04 | 03 |
| 05 | 03, 04 |
| 06 | 05 |
| 07 | 03, 04, 05, 06 |
| 08 | 05, 07 |
| 09 | 05, 06, 07, 08 |
| 10 | 07, 08, 09 |
| 11 | 03–10 |
| 12 | 11 |

The SQLite schema created in Stage 05 includes metadata tables for stored assets and import jobs. Those tables are only database foundations. They do not mean that physical storage, file import, hashing, deduplication, recovery, or deletion has been implemented.

## 5. Stage 01 — System Instructions

**Goal:** Establish the project's constitution and engineering standards.

**Scope:**
- Product vision and non-goals.
- Role expectations for architecture, Rust, egui, SQLite, storage and performance.
- Mandatory stack and prohibited technologies.
- Data safety and privacy rules.
- Performance budgets and validation discipline.
- Prompt structure and definition-of-done requirements.

**Acceptance:**
- Future prompts preserve the same product direction and constraints.
- Agents inspect the current repository before changing code.
- Reports distinguish implemented, tested, visually verified and measured behavior.
- No fabricated test, build, runtime or performance claims.

**Status:** Established.

## 6. Stage 02 — Repository Audit & Architecture

**Goal:** Inspect the repository and define a coherent implementation architecture before feature work.

**Scope:**
- Repository and dependency inventory.
- Rust application boundaries and lifecycle.
- Domain/application/infrastructure separation.
- SQLite data model and relationship rules.
- Physical storage design and crash-safe import protocol.
- Performance and memory plan.
- Dependency and licensing policy.
- Incremental roadmap.

**Primary documentation:**
- docs/ARCHITECTURE.md
- docs/DATABASE_SCHEMA.md
- docs/STORAGE_DESIGN.md
- docs/PERFORMANCE_PLAN.md
- docs/DEPENDENCY_AUDIT.md

**Acceptance:**
- Design decisions and unresolved questions are documented.
- SQLite metadata is separate from physical file bytes.
- File operations are recoverable and never run inside UI rendering.
- Each later stage has explicit boundaries.

**Status:** Documented.

## 7. Stage 03 — Application Foundation

**Goal:** Establish the smallest valid native SHIORI application.

**Scope:**
- Rust binary and library boundaries.
- Stable Rust 2024 toolchain.
- eframe/egui native window.
- Explicit glow renderer.
- Initial window title, size and minimum size.
- Minimal startup and application lifecycle.
- No webview or wgpu backend.

**Acceptance:**
- Windows x64 compile and release build succeed.
- The renderer is explicitly glow.
- The active Cargo feature graph does not include wgpu or egui-wgpu.
- The native window launches and is manually inspected on Windows.
- Startup and idle behavior introduce no unnecessary polling or background work.

**Current evidence:**
- Source foundation is present.
- Stage 05 Windows CI successfully ran cargo check --all-targets and cargo build --release against the application.
- The executable has not yet been manually launched and visually inspected as part of the recorded Stage 05 validation.

**Status:** Implemented and build-verified; GUI runtime verification remains open.

## 8. Stage 04 — Design System

**Goal:** Implement SHIORI's visual identity as a reusable semantic system.

**Scope:**
- Six stable themes:
  1. Japanese Archive — default.
  2. Ink Mono.
  3. Warm Washi.
  4. Iron Forge.
  5. Midnight Indigo.
  6. Moss Archive.
- Semantic color tokens and shared design geometry.
- Typography, spacing, radii and panel dimensions.
- egui visual mapping.
- Runtime theme switching.
- Contrast and focus-state tests.

**Acceptance:**
- Every theme defines the same semantic token model.
- Japanese Archive remains the default.
- Stable theme identifiers do not change.
- Widgets use semantic tokens instead of arbitrary local colors.
- Theme switching does not reconstruct application state or restart the renderer.
- Manual visual inspection covers all themes and supported window sizes.

**Current evidence:**
- Source implementation exists.
- Theme tests were included in the successful Stage 05 unit-test run.
- The egui 0.37 style adapter received a compatibility correction in the Stage 05 pull request; theme names and definitions remain unchanged.
- Manual visual verification is still outstanding.

**Status:** Implemented and compile/test-verified; manual visual review remains open.

## 9. Stage 05 — SQLite Data Layer

**Goal:** Provide a durable, testable persistence foundation for catalogue metadata.

**Scope:**
- rusqlite integration with bundled SQLite.
- Explicit connection ownership and PRAGMA configuration.
- Versioned SQL migrations.
- Typed entity identifiers and timestamp representation.
- Game, collection, mod, membership, tag and settings repositories.
- Stored asset and import-journal metadata tables for later stages.
- Transaction boundaries and typed database errors.
- Database integration tests.

**Published implementation:**
- Stage 05 PR #2 merged to `main`.
- Merge commit: `85aa172c3641ac0a24a1c2d997918dd2187a252f`.
- Initial SQL migration: `migrations/0001_initial_schema.sql`.
- Database module: `src/database/`.
- Integration tests: `tests/database_integration.rs`.
- Implementation report: `docs/DATABASE_IMPLEMENTATION_REPORT.md`.

**Historical implementation validation:**
- Stage 05 Windows CI run 47015744874 passed `cargo check`, 26 unit tests, 3 integration tests, release build and active feature-tree guard using Rust 1.100.1.
- Its formatter audit was non-blocking and failed to be clean; this was explicitly tracked as repository hygiene debt.

**Stage 05.1 technical-debt close-out evidence:**
- Earlier workflow run [47025534079](https://github.com/raynottt/shiori/actions/runs/47025534079) completed successfully. GitHub metadata records its push event head as `5258ca39bf62c9706f8ac2e6d59ecd4f067f7327`. The then-current workflow checked out a moving branch ref and did not record the resolved stable/MSRV checkout SHA, so this run is retained as historical workflow evidence rather than exact-commit validation for `ca3dd31`.
- Cargo.lock was generated with Cargo 1.95.0 and committed with the repository-wide rustfmt changes in commit `ca3dd31f59ea8eecb24cb1ccea5f23af01fcce93`.
- Latest verified PR #3 run [47026750777](https://github.com/raynottt/shiori/actions/runs/47026750777) is associated with PR head `a7afa5c9c6db5059aed5f68c770f75283ff7aff0`.
- Windows x64/MSVC stable Rust 1.100.1: blocking `cargo fmt --all -- --check`, `git diff --check`, `cargo check --all-targets --locked`, 26 unit tests, 3 integration tests, `cargo build --release --locked`, and the active dependency-feature guard passed.
- Windows x64/MSVC Rust 1.95.0: locked all-target check, 26 unit tests, 3 integration tests, and locked release build passed.
- The latest stable job log records active `glow` and `rusqlite/bundled` features. Its explicit guard passed without active `wgpu` or `egui-wgpu` entries.
- Cargo downloaded optional wgpu-related package archives during dependency resolution; downloaded/cache presence is not evidence of active feature selection.
- PR #3 remains open and unmerged. The latest run above validates its recorded event head only; later commits require their own CI evidence.

**Remaining verification limits:**
- The desktop executable was not manually launched for GUI/visual verification.
- Installer/package behavior and performance budgets were not measured.
- The Rust connection reports the SQLite runtime version, but no separate runtime-version string is recorded in this CI report.

**Status:** Stage 05 implementation is merged and its repository-hygiene close-out has passed both stable and declared Rust 1.95 Windows CI. The documentation/workflow close-out is submitted separately for review; Stage 06 remains a separate, unimplemented stage.

## 10. Stage 06 — Local Storage Engine

**Goal:** Implement the physical local asset archive using the metadata model prepared in Stage 05.

**Scope:**
- User-selected storage root and persisted storage configuration.
- Safe path handling and validation.
- Content-addressed object layout.
- Streaming BLAKE3 hashing using fixed-size buffers.
- Import staging and finalization.
- Duplicate detection and reuse of existing stored objects.
- Database asset associations and import journal transitions.
- Cancellation and bounded progress reporting.
- Startup recovery of interrupted operations.
- File verification and missing/corrupt asset reporting.
- Storage relocation.
- Explicit reference-checked deletion and recoverable trash behavior.

**Architecture requirements:**
- Physical file bytes remain ordinary filesystem files.
- SQLite stores metadata and relationships, not full archives.
- Never read a large archive entirely into RAM for hashing or import.
- A single bounded filesystem worker is the initial implementation.
- Queues and buffers have explicit capacities.
- UI rendering never performs file I/O.
- Recovery is idempotent.
- Files are not deleted merely because a collection or mod record is removed.
- Unknown files are never silently deleted.
- Paths must remain beneath the configured storage root.

**Acceptance:**
- Identical file content is stored once per storage root.
- Multiple mods may reference the same asset.
- Interrupted imports recover safely.
- Large-file operations use bounded memory.
- Missing storage does not cause catalogue deletion.
- Destructive operations require explicit intent and reference checks.

**Tests:**
- Large streaming files.
- Duplicate imports.
- Hash mismatch and verification.
- Cancellation and I/O errors.
- Crash/failure injection at each import transition.
- Recovery idempotence.
- Path traversal and storage-root safety.
- Referenced-asset deletion rejection.
- Storage unavailable and relocation failure.

**Status:** Planned. Do not interpret Stage 05 asset tables as an implemented storage engine.

## 11. Stage 07 — Main Application UI

**Goal:** Build the complete SHIORI desktop interface on top of the theme system, database layer and local storage engine.

**Scope:**
- Application shell and layout.
- Top toolbar.
- Left navigation.
- Central workspace routing.
- Right contextual inspector.
- Reusable UI components.
- Library, Games, Collections and Storage workspaces.
- Loading, empty, error and confirmation states.
- Database and storage integration through application/use-case boundaries.
- Responsive layout and keyboard interaction.

**Visual direction:** Japanese Archive / Industrial Minimalism. Compact, quiet, precise and information-dense. Avoid oversized cards, excessive whitespace, heavy gradients, large shadows, neon cyberpunk and decorative Japanese stereotypes.

**Acceptance:**
- The UI uses the six official themes.
- Navigation changes the actual workspace.
- Inspector visibility is controllable.
- Loading and failure states are clear.
- No SQL or filesystem work occurs inside per-frame rendering.
- No fake records or inert controls are shipped.
- The UI remains usable around 900 × 600 logical points and normal desktop sizes.

**Status:** Planned.

## 12. Stage 08 — Games & Collections

**Goal:** Deliver user-facing game-profile and collection management.

**Scope:**
- Create, edit, archive and remove game profiles.
- Create, rename, reorder and remove collections.
- Multiple collections per game.
- Collection descriptions and ordering.
- Database-backed lists, summaries and counts.
- Explicit user-facing errors and confirmation flows.
- Application-level orchestration over Stage 05 repositories.

**Acceptance:**
- Users may create arbitrary game profiles; no hardcoded game catalogue is required.
- A collection belongs to exactly one game.
- Duplicate collection names within a game are rejected consistently.
- Data survives application restart.
- Removing a collection preserves its game and mod catalogue entries.
- Game removal is blocked while dependent records remain, unless a separately designed explicit workflow handles them.
- Empty, loading and error states are usable.

**Tests:**
- CRUD and persistence across reopen.
- Unique names and ordering.
- Foreign-key behavior.
- Deletion and relationship preservation.
- Failure and rollback behavior.

**Status:** Planned.

## 13. Stage 09 — Mod Management

**Goal:** Deliver complete catalogue management for mod entries and their metadata.

**Scope:**
- Create, edit and remove mod entries.
- Name, description, author, version and notes.
- Source URL and source name.
- Tags and tag associations.
- Collection membership.
- Local asset references from Stage 06.
- Mod inspector and contextual details.
- Original filenames and file roles.
- Manual metadata precedence.

**Acceptance:**
- A mod belongs to one game.
- A mod may belong to multiple collections of that same game.
- Cross-game membership remains prohibited by SQLite constraints.
- Manual metadata remains under user control.
- Removing a mod does not automatically remove physical assets.
- Asset references are displayed accurately.
- The inspector loads details on selection change, not on every render frame.
- The catalogue remains useful offline.

**Status:** Planned.

## 14. Stage 10 — URL Import

**Goal:** Make it easy to add mods from source links and retrieve optional metadata.

**Scope:**
- Explicit URL entry and validation.
- Provider identification.
- Supported provider API/client integration.
- User-initiated metadata retrieval.
- Title, author, version, description, preview metadata and provider IDs where available.
- Provider provenance stored in SQLite.
- Rate limits, cancellation and error handling.
- Manual metadata precedence and conflict resolution.
- Open the original source page in the default browser.

**Rules:**
- Network access is optional and explicit.
- Core library browsing and editing continue offline.
- No provider credentials are stored in plaintext catalogue metadata.
- Respect provider terms, authentication rules and rate limits.
- Do not silently overwrite user-authored fields.
- Do not introduce scraping that violates provider terms.
- Network operations run outside the UI frame loop and have bounded concurrency.

**Status:** Planned.

## 15. Stage 11 — Performance & Reliability

**Goal:** Validate the whole application under realistic workloads and improve reliability before release.

**Scope:**
- End-to-end integration tests.
- Database migration upgrade tests.
- Database backup and restore.
- Recovery and corruption/error behavior.
- Storage integrity checks.
- UI responsiveness and keyboard review.
- Windows startup, idle CPU and memory profiling.
- Large catalogue and large-file benchmarks.
- Queue/cache limits and back-pressure review.
- Dependency/license/security audit.
- Regression tests and packaging validation.

**Memory acceptance targets:**

| Scenario | Target |
|---|---:|
| Idle after startup | ≤ 65 MiB |
| Typical use | ≤ 90 MiB |
| Several active collections | ≤ 120 MiB |

These are targets, not measured results. Use Windows Release builds and report private working set, total working set and private committed bytes separately. Record hardware, Windows version, display scale, test data and measurement method.

**Acceptance:**
- No unbounded queues or caches.
- No constant idle polling or unnecessary repaint loops.
- Large files use streaming I/O.
- Large result sets use pagination and visible-row virtualization.
- Backups can be restored and verified.
- Failures preserve user data.
- Resource targets are measured honestly, not inferred from source or dependency count.

**Status:** Planned.

## 16. Stage 12 — Release Preparation

**Goal:** Prepare a reproducible, supportable Windows release.

**Scope:**
- Reproducible dependency resolution with committed Cargo.lock.
- Rust MSRV and stable build matrix.
- Windows 10/11 x64 Release build.
- Native packaging strategy and installer or portable distribution decision.
- Application versioning and release notes.
- License and third-party notices.
- Security and privacy documentation review.
- Clean installation, upgrade and uninstall tests.
- Default data and storage paths.
- Backup/recovery guidance.
- Release artifact checksums and publication checklist.

**Acceptance:**
- Clean checkout builds using locked dependencies.
- Windows package launches on a supported clean machine.
- User data is not removed by ordinary uninstall unless explicitly requested.
- License notices accompany the release.
- Known limitations and supported platforms are documented.
- Release artifacts and checksums are verified.

**Status:** Planned.

## 17. Global definition of done

Every stage must:

- Stay within its own scope.
- Preserve previously accepted product and architecture invariants.
- Inspect current repository state before edits.
- Add tests appropriate to the stage.
- Run and report exact validation commands and results.
- Distinguish source implementation from successful compilation, runtime verification and measured performance.
- Document dependency changes and licensing.
- Preserve user data and unrelated working-tree changes.
- Produce a focused implementation report.
- Avoid claiming completion while required acceptance criteria remain unverified.

## 18. Next work

Stage 05 is merged to `main`. Its technical-debt close-out has passed on Windows x64/MSVC: the Cargo lockfile is committed on the close-out branch, repository formatting is clean and blocking, locked builds/tests pass on stable and Rust 1.95.0, and the active dependency feature graph is recorded. The documentation and CI maintenance commit is kept in a separate pull request targeting `main`; it must be reviewed and merged before beginning the next product stage.

The next product stage is **Prompt 06 — Stage 06: Local Storage Engine**. It must build on the actual SQLite API and schema in main. It must not duplicate the asset metadata tables or bypass the import journal already created in Stage 05. No Stage 06 code is included in this close-out.

Do not start Stage 07 UI work during Stage 06. Do not implement URL import, mod management UI, image previews or release packaging ahead of their stages.
