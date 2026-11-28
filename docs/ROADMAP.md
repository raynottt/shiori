# SHIORI Implementation Roadmap

**Status:** Prompt 04 theme system added at source level; Cargo validation and GUI verification remain outstanding  
**Updated:** 2026-11-28  
**Related:** [Architecture](ARCHITECTURE.md) · [Database schema](DATABASE_SCHEMA.md) · [Storage](STORAGE_DESIGN.md) · [Performance plan](PERFORMANCE_PLAN.md) · [Dependency audit](DEPENDENCY_AUDIT.md)

## 1. Planning rules

The repository began empty. Prompt 02 established the architecture and storage design; Prompt 03 adds only the native application foundation. The six original design documents remain authoritative for architecture decisions.

Each stage must be independently reviewable and validated. Do not implement later-stage features prematurely. Keep stable Rust, eframe, egui, explicit glow and SQLite. Justify every dependency in DEPENDENCY_AUDIT.md.

**Important scheduling decision:** The physical filesystem storage engine is intentionally scheduled for **Stage 10**. Its architecture is already selected and documented in STORAGE_DESIGN.md; it is not a prerequisite for early UI, domain, database or catalog work. Do not interpret the existence of the storage design as permission to implement it during earlier stages. SQLite metadata persistence is a separate concern and may be implemented earlier.

## 2. Stage dependency map

| Stage | Goal | Dependencies |
|---|---|---|
| 0 | Minimal Rust + eframe + egui + glow foundation | None |
| 1 | Semantic design system and six themes | 0 |
| 2 | Application shell, navigation and reusable UI components | 0, 1 |
| 3 | Domain model and in-memory application workflows | 0, 2 |
| 4 | SQLite metadata schema, migrations and database access | 3 |
| 5 | Game profiles and collection management | 4 |
| 6 | Mod catalog entries, tags, source references and inspector | 4, 5 |
| 7 | Search, filters, sorting, pagination and large-list behavior | 5, 6 |
| 8 | Optional external metadata providers and Windows shell actions | 6, 7 |
| 9 | Catalog reliability, testing, packaging and performance hardening | 0–8 |
| 10 | Physical asset storage engine and import/recovery pipeline | 4, 6, 9 |
| 11 | Lazy image previews and thumbnail/texture cache | 10 |

The database may define stored-asset metadata and relationships before Stage 10, but no physical file store, import pipeline, hashing, relocation, recovery scanner or deletion engine is to be implemented before Stage 10.

## 3. Stage 0 — Native application foundation

**Goal:** Smallest native SHIORI executable and initial three-zone shell.

**Scope:** Cargo package, stable toolchain, eframe/egui with explicitly selected glow, verify that wgpu is absent from the resolved graph, native window, small application/library boundaries and concise build instructions. A minimal presentational UI shell is permitted.

**Expected files:**

- Cargo.toml
- Cargo.lock
- rust-toolchain.toml
- .gitignore
- README.md
- src/main.rs
- src/lib.rs
- Minimal app/ui modules needed by the shell
- docs/FOUNDATION_REPORT.md

**Acceptance:**

- Builds on Windows 10/11 x64 with stable Rust.
- Opens a native window titled SHIORI.
- Uses glow explicitly in the native options.
- eframe defaults are disabled where needed; wgpu/egui-wgpu are absent from the resolved feature tree.
- Initial size is approximately 1280 × 800 logical points; minimum approximately 900 × 600.
- Shows the basic left navigation, central workspace and right inspector.
- No database, physical storage, file import, workers, network, image pipeline or six-theme system.

**Checks:** cargo fmt --check, cargo check, cargo test, cargo tree -e features and cargo build --release. Launch and visually inspect the executable when a graphical desktop is available.

**Performance:** Record release-build startup, private working set, total working set, private bytes and idle CPU separately. Do not claim the 65 MiB target without a real Windows measurement.

## 4. Stage 1 — Semantic design system

**Status:** Source implementation added in Prompt 04; compile/test and visual acceptance remain outstanding.

**Goal:** Replace bootstrap colors with the approved semantic theme architecture.

**Scope:** Shared token structure, six static themes (Japanese Archive, Ink Mono, Warm Washi, Iron Forge, Midnight Indigo and Moss Archive), contrast review, selected-theme setting contract and consistent widget visuals.

**Depends on:** Stage 0.

**Acceptance:** Every theme defines every required semantic token; Japanese Archive is default; components do not scatter color literals; keyboard focus and disabled/error/selected states are legible.

**Tests/review:** Theme completeness tests, color/token validation, manual contrast and focus review.

**Performance:** No image assets or background workers are required. Theme switching should update styles without rebuilding large application state.

## 5. Stage 2 — Shell, navigation and UI components

**Goal:** Turn the initial shell into a consistent navigation framework without introducing product data persistence.

**Scope:** Sidebar navigation state, top toolbar layout, central workspace routing, inspector visibility/layout, reusable compact rows/labels/buttons and narrow-window behavior.

**Depends on:** Stages 0 and 1.

**Acceptance:** Navigation changes screens predictably; no inert controls; selected state is clear; the layout remains usable at minimum window size.

**Tests/review:** UI state tests where practical, keyboard navigation and resize inspection.

**Performance:** No per-frame I/O, unnecessary allocations or continuous repainting.

## 6. Stage 3 — Domain model and in-memory workflows

**Goal:** Establish catalog concepts and use-case boundaries before persistence.

**Scope:** Typed IDs/value types and validation for games, collections, mods and tags; application selection/navigation state; small in-memory test fixtures; explicit command/result boundaries where useful.

**Depends on:** Stages 0 and 2.

**Acceptance:** Domain has no egui dependency; invalid same-game collection membership is rejected by domain/application validation; UI owns only display state and IDs; no physical asset APIs are introduced.

**Tests:** Domain validation, collection relationship rules, identifier and state-transition tests.

**Performance:** Keep entities compact and avoid large cloned collections. No worker pool is needed solely for in-memory state.

## 7. Stage 4 — SQLite metadata foundation

**Goal:** Persist catalog metadata independently of physical file storage.

**Scope:** Initial migration, SQLite connection owner, PRAGMA configuration, transaction/query layer, settings persistence and database tests. The schema may include stored-asset metadata/relationship tables as designed, but Stage 4 does not create or manipulate physical objects.

**Depends on:** Stage 3.

**Acceptance:** Migrations are versioned and transactional; foreign keys are enforced; same-game membership is protected by composite constraints; rollback works; SQL stays outside UI widgets.

**Tests:** Migration, FK, transaction, unique/index and query-plan tests.

**Performance:** Start with one database worker/connection; fetch compact pages on state changes; measure realistic query latency.

## 8. Stage 5 — Game and collection management

**Goal:** Build useful game-profile and collection catalog workflows.

**Scope:** Create/edit/archive game profiles; create/rename/reorder collections; collection membership operations; database-backed lists and counts.

**Depends on:** Stage 4.

**Acceptance:** Data persists across restart; multiple collections per game; deleting a collection preserves game and unrelated catalog data; operations have explicit errors.

**Tests:** CRUD, unique names, foreign keys, ordering and transaction tests.

**Performance:** Do not load all game/collection records without need; keep summaries compact.

## 9. Stage 6 — Mod catalog and inspector

**Goal:** Organize catalogued mods without implementing physical file storage.

**Scope:** Mod entries, descriptions, authors/versions, external source references, tags, collection membership and inspector presentation. Any asset references at this stage are metadata concepts only; actual importing, hashing or file movement remains deferred.

**Depends on:** Stages 4 and 5.

**Acceptance:** A mod may belong to multiple collections for its game; manual fields persist; source URL validation is explicit; deleting catalog relationships does not imply file deletion.

**Tests:** Mod CRUD, tags, source validation and cross-collection membership.

**Performance:** Load inspector detail on selection change. Avoid large per-frame record collections.

## 10. Stage 7 — Search and large-list behavior

**Goal:** Make the catalog usable with thousands of entries.

**Scope:** Search, filters, sort modes, keyset pagination, egui row virtualization and stable ordering.

**Depends on:** Stages 5 and 6.

**Acceptance:** 5,000+ synthetic mod summaries browse without loading the entire library; pagination/filter state is deterministic; query results use appropriate indexes.

**Tests:** Search/filter/sort/pagination and query-plan tests.

**Performance:** Measure page latency, frame responsiveness, allocations and private working set.

## 11. Stage 8 — Optional provider and platform integration

**Goal:** Add carefully isolated conveniences without making online services mandatory.

**Scope:** Explicit metadata retrieval from selected official APIs, rate limits, provider provenance, manual metadata precedence, open source in default browser and Windows reveal/open actions for paths that already exist.

**Depends on:** Stages 6 and 7.

**Acceptance:** Offline catalog remains functional; provider errors do not erase manual data; no scraping that violates service terms; URL and shell failures are surfaced.

**Tests:** Provider response mapping, failure/rate-limit/offline behavior, URL validation and Windows shell integration.

**Performance:** Network actions are explicit and off the UI thread. No periodic polling or unbounded requests.

## 12. Stage 9 — Catalog reliability and pre-storage hardening

**Goal:** Harden the catalog application before the physical storage engine is introduced.

**Scope:** Database backup/restore, migration upgrade tests, corruption/error UX, keyboard and resize review, packaging, benchmark fixtures, Windows memory/CPU baselines and architectural review.

**Depends on:** Stages 0–8.

**Acceptance:** Catalog backup can be restored and verified; failures are reported; catalog operations preserve user data; Windows release package launches; performance measurements are recorded honestly.

**Tests:** Full cargo fmt/check/test, migration/backup integration tests, UI regression checks and benchmark scenario for the existing catalog.

**Performance:** Record idle ≤65 MiB, typical ≤90 MiB and active catalog ≤120 MiB against private working set. Report total working set and private bytes separately.

## 13. Stage 10 — Physical asset storage engine

**Goal:** Implement the already-selected local asset storage architecture.

**Scope:** User-selected storage root, BLAKE3 streaming hashing, content-addressed object paths, staging/finalization, duplicate detection, stored-asset records, mod-to-asset association, import journal, recovery, verification, relocation and explicit safe deletion.

**Depends on:** Stages 4, 6 and 9.

**Acceptance:** Identical content is stored once; multiple catalog entries can reference the same object; interrupted operations recover idempotently; large files are streamed; missing/corrupt assets are reported; collection/mod deletion never automatically deletes files; unused file cleanup requires explicit confirmation.

**Tests:** Large streaming files, duplicate import, crash/failure injection at every transition, cancellation, storage-unavailable, path safety, recovery idempotence, hash verification and deletion reference checks.

**Performance:** One bounded filesystem worker initially, fixed-size buffers, queue back-pressure and measured multi-gigabyte hashing/import behavior.

The design is documented in STORAGE_DESIGN.md. Deferring this implementation does not reopen the selected architecture unless implementation evidence identifies a concrete correctness problem.

## 14. Stage 11 — Image previews and thumbnail pipeline

**Goal:** Add local image previews after stored files can be resolved safely.

**Scope:** Restricted image decoder/formats, size/pixel limits, lazy decode, thumbnail disk cache, bounded CPU cache and evictable egui texture handles.

**Depends on:** Stages 6 and 10.

**Acceptance:** Corrupt/oversized images fail safely; only visible/selected images load; CPU and GPU cache retention is bounded and measurable.

**Tests:** Invalid image, excessive dimensions, repeated previews, eviction and cache-version tests.

**Performance:** Measure decode peak memory, thumbnail latency and texture allocation separately from process private working set.

## 15. Definition of done for every stage

- Scope matches the stage; do not implement later-stage functionality early.
- Relevant tests and checks were actually executed and results recorded.
- Errors are surfaced; data is preserved.
- Performance implications and unmeasured assumptions are documented.
- New dependencies are justified in DEPENDENCY_AUDIT.md.
- Architecture documents are updated only when decisions change.
- Do not claim a build, runtime launch or resource target without evidence.

## 16. Current status and next task

Prompt 02 established the architecture. Prompt 03 added the native application source foundation and this report, but the available execution environment did not contain Cargo/rustc, so Cargo validation, lockfile generation and GUI launch remain outstanding.

Prompt 04 has added the six-theme semantic design system at source level. Stage 0 and Stage 1 compile/test/GUI validation remain outstanding because Cargo and a graphical runtime were unavailable. The next product stage is Stage 2 — application shell, navigation and reusable UI components. The physical asset storage engine remains Stage 10.
