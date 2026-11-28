# SHIORI Implementation Roadmap

**Status:** Proposed staged plan; no implementation stages completed  
**Related:** [Architecture](ARCHITECTURE.md) · [Database schema](DATABASE_SCHEMA.md) · [Storage](STORAGE_DESIGN.md) · [Performance plan](PERFORMANCE_PLAN.md) · [Dependency audit](DEPENDENCY_AUDIT.md)

## 1. Rules

This is a greenfield plan. The audit found no source code, Cargo manifest, tests or existing implementation. The documentation commit is not Stage 0.

Each stage must be independently reviewable and validated. Do not implement later-stage features prematurely. Keep stable Rust, eframe, egui, explicit glow and SQLite. Justify every new dependency in DEPENDENCY_AUDIT.md.

## 2. Stage dependency map

| Stage | Goal | Dependencies |
|---|---|---|
| 0 | Minimal Rust + eframe + egui + glow foundation | None |
| 1 | Domain IDs and SQLite schema/migrations | 0 |
| 2 | Content-addressed storage and recoverable import | 1 |
| 3 | Bounded tasks and UI communication | 1, 2 |
| 4 | Semantic themes and three-zone shell | 0 |
| 5 | Game, collection and paginated library | 1, 3, 4 |
| 6 | Inspector, tags, sources and file actions | 2, 3, 4, 5 |
| 7 | Lazy images and bounded thumbnail/texture cache | 3, 6 |
| 8 | Optional official metadata providers | 6 |
| 9 | Reliability and performance hardening | 1–8 |

## 3. Stage 0 — Native application foundation

**Goal:** Smallest working native SHIORI executable.

**Scope:** Cargo package, stable toolchain, eframe/egui with explicit glow, verify wgpu absent, minimal main.rs/lib.rs, native window, gitignore and concise build instructions.

**Expected files:** Cargo.toml, Cargo.lock, rust-toolchain.toml, .gitignore, README.md, src/main.rs, src/lib.rs.

**Acceptance:** Builds on Windows 10/11 x64 with stable Rust; opens native window; glow is explicit; wgpu is absent from resolved graph; no database/storage/network feature.

**Tests/checks:** cargo fmt --check, cargo check, cargo test, cargo tree -e features; Windows release build.

**Performance:** Record empty-window startup, release binary size, idle CPU and initial private working set. This is a baseline, not proof of budget compliance.

## 4. Stage 1 — Domain and SQLite foundation

**Goal:** Executable catalog schema and invariants.

**Scope:** Typed IDs, core domain values, initial versioned migration, SQLite connection owner/PRAGMAs, migration runner and basic game/collection/mod/tag/asset metadata queries. Enforce same-game collection membership with composite foreign keys.

**Expected files:** src/domain/, src/database/, migrations/001_initial_schema.sql and database tests.

**Depends on:** Stage 0.

**Acceptance:** Database initializes and records schema version; repeated migration is safe; foreign keys are enabled; cross-game membership is rejected by SQLite; transactions roll back; no physical file operations yet.

**Tests:** Migration, FK, unique/index and rollback tests; EXPLAIN QUERY PLAN for list queries.

**Performance:** Generated database with 5,000 mods and realistic relationships. Measure indexed page query latency and cache configuration.

## 5. Stage 2 — Content-addressed storage and import journal

**Goal:** Safe deduplicated file import without whole-file allocation.

**Scope:** User-selected root validation, deterministic BLAKE3 paths, streaming copy/hash, staging/finalization, stored asset metadata, mod-asset links, import journal, idempotent recovery and missing-file reporting.

**Expected files:** src/storage/, src/import/, storage integration tests and migration if needed.

**Depends on:** Stage 1.

**Acceptance:** Identical content creates one canonical object; multiple mods can reference it; interrupted imports recover; files are never read wholly into memory; mod/collection deletion never removes physical files.

**Tests:** Temporary-directory integration tests, duplicate import, failure injection at each transition, cancellation and recovery.

**Performance:** Hash throughput, peak buffer memory, unique/duplicate import latency and queue behavior.

## 6. Stage 3 — Bounded workers and communication

**Goal:** Slow operations do not block UI.

**Scope:** Database worker owning its connection, bounded filesystem worker, typed messages, operation IDs, progress/cancellation, back-pressure, graceful stop/join and repaint notification on meaningful completion.

**Expected files:** src/tasks/, app command/event types and worker tests.

**Depends on:** Stages 1 and 2.

**Acceptance:** UI does not hash, perform slow filesystem work or network requests; worker count and queues are bounded; idle workers block; cancellation is safe; failures reach app state; shutdown leaves imports recoverable.

**Tests:** Queue saturation, cancellation boundaries, worker errors, shutdown with queued work and interrupted import.

**Performance:** Thread count, queue occupancy, idle CPU, buffer retention and UI responsiveness.

## 7. Stage 4 — Theme system and application shell

**Goal:** SHIORI visual system and navigation composition.

**Scope:** Shared semantic token structure; Japanese Archive, Ink Mono, Warm Washi, Iron Forge, Midnight Indigo and Moss Archive; Japanese Archive default; theme persistence; compact sidebar, toolbar, center and inspector layout.

**Expected files:** src/theme/, src/ui/, small app state changes and optional licensed assets.

**Depends on:** Stage 0. Can proceed alongside data foundation.

**Acceptance:** Six complete themes; no arbitrary component color constants; theme survives restart; three-zone layout works; focus/hover/selected/disabled/error states are legible.

**Tests:** Theme completeness and serialization; manual keyboard, resize and contrast review.

**Performance:** No decorative image decoding; avoid unnecessary repaint and per-frame allocations; measure shell baseline.

## 8. Stage 5 — Library browsing and organization

**Goal:** Games, collections and mods are navigable.

**Scope:** Create/edit games and collections; collection membership; mod summaries; search/sort/filter; keyset pagination and row virtualization; selection by stable IDs.

**Expected files:** database query modules, services, UI screens/panels and tests.

**Depends on:** Stages 1, 3 and 4.

**Acceptance:** Changes persist; same-game invariant holds; mods appear in multiple collections; deterministic search/filter/sort; no full-table load; no SQL in render loop.

**Tests:** Membership, pagination, sort/filter/search and service/database integration.

**Performance:** 5,000+ mod fixture; page query and interaction latency, allocations and private working set.

## 9. Stage 6 — Inspector and local actions

**Goal:** Detailed catalog information and file interactions.

**Scope:** Description/author/version/source, tags, asset associations and original names; inspector on selection change; open source in default browser; reveal stored file/folder in Explorer; explicit unlink/remove workflows.

**Expected files:** services, database queries, inspector UI and Windows platform integration.

**Depends on:** Stages 2–5.

**Acceptance:** Correct selected mod details; manual metadata persists; URL errors reported; missing storage is actionable; file reveal uses validated managed paths; no implicit physical deletion.

**Tests:** Metadata persistence, URL handling, shell integration, asset link/unlink and unavailable-drive behavior.

**Performance:** Fetch details only on selection change; do not prefetch every description.

## 10. Stage 7 — Image and thumbnail pipeline

**Goal:** Previews with bounded CPU/GPU resource use.

**Scope:** Choose decoder/formats; dimension/pixel/decode limits; lazy requests; thumbnail generation and disk cache; bounded LRU CPU cache; bounded texture cache/eviction; cancellation.

**Expected files:** Image worker, cache/storage code and UI image components.

**Depends on:** Stages 3 and 6.

**Acceptance:** Visible/selected previews only; corrupt/oversized images fail safely; decoded memory bounded; cache eviction tested; unused textures released; UI never blocked.

**Tests:** Malformed image, excessive dimensions, cancellation, repeated selection, eviction and cache versioning.

**Performance:** Decode peak memory, thumbnail latency, CPU cache bytes and GPU texture allocation separately.

## 11. Stage 8 — Optional metadata providers

**Goal:** Opt-in external metadata without online dependency.

**Scope:** Select a concrete official provider/API; auth settings if required; explicit fetch/refresh; rate limiting; provenance and manual-field precedence; offline/failure behavior.

**Expected files:** src/metadata/, provider tests and settings UI; add only justified network dependency.

**Depends on:** Stage 6.

**Acceptance:** Core works offline; no automatic upload or background refresh; API terms/rate limits respected; errors do not erase manual metadata; credentials are not stored in mod metadata/logs.

**Tests:** Mapping, malformed response, rate limit, offline/auth failure and manual-field preservation.

**Performance:** No polling; bound response sizes and concurrency.

## 12. Stage 9 — Reliability and performance hardening

**Goal:** Evidence-based data safety and performance.

**Scope:** Database backup/restore; import crash recovery failure injection; integrity report and explicit cleanup; relocation if prioritized; Windows release packaging; benchmark fixture and measurement scripts; idle CPU/RAM profiling; allocation review.

**Expected files:** Integration/performance tests, docs/performance/ results, backup/recovery modules and packaging configuration.

**Depends on:** Functional stages 1–8.

**Acceptance:** Backup restores and verifies; interrupted imports recover idempotently; unknown/referenced files are not automatically deleted; workers shut down cleanly; Windows release metrics recorded; misses documented honestly; checks/tests pass.

**Tests:** cargo fmt --check, cargo check, cargo test, Windows release build, integration stress and reproducible resource measurements.

**Performance:** Compare idle ≤65 MiB, typical ≤90 MiB and active collections ≤120 MiB against private working set; report working set/private bytes separately. No compliance claim without measurement.

## 13. Definition of done for every stage

- Scope matches the stage; no premature later-stage features.
- Relevant tests/checks actually run and results recorded.
- Errors are surfaced and user data preserved.
- Performance implications and unmeasured assumptions documented.
- New dependencies justified in DEPENDENCY_AUDIT.md.
- Architecture documents updated when decisions change.

## 14. Current status and next task

At audit time the remote repository was empty. No implementation stage has been completed. These documents establish the design baseline only.

The next implementation task is Stage 0: a minimal stable-Rust native window using eframe/egui with explicitly selected glow. Do not combine SQLite, storage, image handling or the complete UI into that first implementation.
