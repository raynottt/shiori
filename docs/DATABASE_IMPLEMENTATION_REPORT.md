# SHIORI Stage 05 — SQLite Data Layer Implementation Report

**Date:** 2026-12-03  
**Repository:** raynottt/shiori  
**Implementation branch:** stage-05-sqlite-data-layer  
**Technical-debt close-out branch:** chore/stage-05-tech-debt  
**Base commit:** 4a500bb46bab3da68f2685719f5e8c39592cdf51  
**Scope:** Stage 05 only — SQLite schema, migrations, connection, typed records and repositories

## 1. Summary

Stage 05 adds a synchronous local SQLite persistence layer independent of egui. It includes:

- rusqlite 0.43.0 with bundled SQLite and disabled default features.
- unicode-normalization 0.1.26 for deterministic tag-key normalization.
- One explicitly owned SQLite connection per Database.
- WAL/FULL durability configuration, foreign keys, bounded busy timeout and diagnostic read-back.
- One compile-time embedded, transactional, version-1 schema migration tracked using PRAGMA user_version.
- Typed catalogue IDs, timestamp conversion and explicit database error classes.
- Game, collection, mod, membership, tag and settings repositories.
- Asset metadata, mod/asset relationship, provenance and import-job tables for future stages.
- Rust unit and integration tests for migration, integrity and repository behavior.

No query is executed in the render loop. The eframe/glow foundation and six official themes remain in place. The Stage 05 implementation's egui 0.37 style adapter was updated for the current theme API; no theme identifiers or definitions were changed.

## 2. Repository audit and working-tree boundary

The original Stage 05 implementation was based on the then-current `main` commit `4a500bb46bab3da68f2685719f5e8c39592cdf51`. At that implementation time, the execution environment had no local SHIORI checkout and no Cargo/Rust toolchain. The implementation work was therefore published on an isolated remote feature branch and its initial SQL was smoke-tested separately with Python SQLite. Those historical limitations are not the current validation result.

Stage 05 was subsequently merged into `main` by PR #2 as merge commit `85aa172c3641ac0a24a1c2d997918dd2187a252f`.

The Stage 05.1 close-out started from the latest `main` SHA `876a84f033e454965939a6d7db8c8f5b4c086227`. GitHub showed the expected Stage 05 merge and the committed roadmap update. A local checkout was not available in the tool environment (the public clone attempt could not resolve `github.com`), so a local pre-edit `git status` could not be run. A dedicated branch `chore/stage-05-tech-debt` was created from that exact main SHA. The Windows CI jobs used fresh GitHub Actions checkouts and inspected the actual branch commit under test. No changes were made directly to `main`.

## 3. SQLite binding and build decision

- rusqlite pinned to 0.43.0.
- Features: default-features=false, bundled.
- Bundled SQLite source: 3.54.1 through libsqlite3-sys 0.40.0.
- rusqlite crate MSRV 1.89; project declared Rust version 1.95.
- unicode-normalization pinned to 0.1.26.
- rusqlite/libsqlite3-sys are MIT licensed; SQLite is public domain; unicode-normalization is MIT OR Apache-2.0.

Bundling compiles SQLite from the dependency's C sources and avoids a system SQLite DLL/version dependency for Windows packaging. No ORM, pool, async runtime, JSON framework, network provider or hashing implementation is added.

At initial implementation time the resolved Cargo feature graph could not be observed because Cargo was unavailable in that workspace. Subsequent Windows CI produced and inspected the active feature tree; see Section 13. The runtime diagnostics are exercised by tests, but the exact runtime-version string is not separately recorded in the workflow log.

## 4. Connection ownership and lifecycle

Database owns one rusqlite Connection. Database::open(path) opens a file-backed database; Database::open_in_memory() provides an isolated testing/ephemeral database. Both use one configuration path and expose verified ConnectionDiagnostics. Migrations are explicit: the caller invokes migrate() before repository access.

Repository values are short-lived immutable views borrowing the owned connection. The connection is not public, global, pooled or protected by a mutex. This ownership model can later move intact into a dedicated database worker.

## 5. Connection PRAGMAs

| Setting | File-backed | In-memory | Rationale |
|---|---|---|---|
| foreign_keys | ON | ON | Required relationship enforcement |
| journal_mode | WAL | MEMORY | Concurrent readers with a writer for file DB; MEMORY for in-memory DB |
| synchronous | FULL (2) | FULL (2) | Conservative durability |
| busy_timeout | 3000 ms | 3000 ms | Bounded contention wait |
| wal_autocheckpoint | 1000 pages | 1000 pages | Automatic checkpoint threshold for WAL |

Each value is read back and checked before returning the Database. The connection also reports sqlite_version(). WAL is not a backup strategy. Explicit shutdown/checkpoint and backup policy remain future application responsibilities.

## 6. Schema and migration inventory

Only PRAGMA user_version is used; there is no second migration-history system. The compile-time registry contains migration 0001_initial_schema.sql at version 1. It validates contiguous ascending versions, rejects a newer database, and runs each missing migration and its version update in one IMMEDIATE transaction. A failed migration rolls back. Repeated migrate() is idempotent. Released SQL migration files are immutable.

The migration creates eleven STRICT tables:

1. games
2. collections
3. mods
4. collection_mods
5. stored_assets
6. mod_assets
7. tags
8. mod_tags
9. metadata_records
10. settings
11. import_jobs

It also creates eleven secondary indexes. INTEGER PRIMARY KEY is used for entity identifiers. Timestamps are UTC Unix milliseconds. Complete column/constraint/index documentation is in docs/DATABASE_SCHEMA.md.

The composite collection_mods foreign keys reference (game_id, id) on both parent tables, so SQLite itself rejects cross-game membership. Unique constraints prevent duplicate collection membership, per-game collection names, game slugs, asset hash identity and normalized tag keys.

Asset metadata restricts hash_algorithm to blake3 and hash length to 32 bytes. No large file contents are BLOBs. Import states and asset states are constrained to documented enumerations.

## 7. Repositories and operations

| Repository | Responsibilities |
|---|---|
| GameRepository | Insert, get, bounded deterministic summaries, update, delete |
| CollectionRepository | Insert, get, bounded ordered per-game summaries, update, delete |
| ModRepository | Insert, get, bounded per-game summaries, update, delete |
| CollectionMembershipRepository | Transactional add, remove, contains, bounded ordered list |
| TagRepository | Create/retrieve by normalized key, attach, remove link, bounded list |
| SettingsRepository | Read one key, upsert one value, explicit removal |

Every list method requires a limit from 1 to 200. SQL values are bound parameters and SELECT statements project explicit columns. Missing reads return Option; update/delete report NotFound. Constraint errors retain their rusqlite source and a classified constraint kind.

No Asset or ImportJob repository is exposed: those tables are schema-only foundations.

## 8. Relational integrity and deletion

- Collection deletion cascades membership links only.
- Mod deletion cascades memberships, mod/tag links, provenance and mod/asset links, but not stored asset rows.
- A stored asset is restricted while referenced by a mod link or import-job result.
- A game is restricted while collections or mods remain.
- The database does not scan for, check, move or delete physical files.
- Same-game membership depends on composite SQLite foreign keys, not only Rust checks.

Tag creation plus attachment is transactional. An association failure rolls back a newly created tag. Membership addition performs the required parent lookup and insert inside one transaction. Migration DDL and version update are atomic.

## 9. Error handling

DatabaseError distinguishes connection/open, connection configuration, migration failure, unsupported schema version, invalid migration registry, constraint violations (foreign key, unique, primary key, check, not-null), busy/locked timeout, corruption/not-a-database, not-found, invalid input and unexpected SQLite errors. rusqlite errors are retained as sources. Production database paths do not use unwrap() or expect().

## 10. Test coverage and execution result

The Stage 05.1 close-out GitHub Actions run [47025534079](https://github.com/raynottt/shiori/actions/runs/47025534079) executed the tests on Windows x64/MSVC using two toolchains:

- Stable Rust 1.100.1: **26 unit tests passed; 3 integration tests passed**.
- Declared MSRV Rust 1.95.0: **26 unit tests passed; 3 integration tests passed**.

No test failures, ignored tests or filtered tests were reported. The same run passed the all-targets compile and optimized release build on both toolchains.

Coverage includes migration initialization/idempotence/rollback, future-schema rejection, connection PRAGMAs, busy-timeout classification, repository CRUD and ordering, missing-parent and same-game foreign keys, uniqueness and deletion restrictions, asset metadata integrity, tag normalization, settings persistence, and missing-record/query-limit behavior.

## 11. Files changed

The original Stage 05 implementation files are listed above and remain part of the merged main history.

Stage 05.1 close-out changes on `chore/stage-05-tech-debt`:
- Added `Cargo.lock`, generated by Cargo 1.95.0; lockfile format version 4, 260 package entries.
- Applied `cargo fmt --all` to the repository's Rust sources. Fourteen Rust source/test files required formatting changes; no Rust logic or database behavior was intentionally changed.
- Updated `.github/workflows/stage-05-database.yml` to require formatting and locked checks on pull requests to main and pushes to main.
- Updated `docs/DEPENDENCY_AUDIT.md` with the observed feature graph, toolchain versions, lockfile policy and precise wgpu download/feature-tree distinction.
- Reconciled this report and the Stage 05 status in `docs/ROADMAP.md`.

No Cargo.toml dependency version, SQL migration, schema, database API or application feature was changed by Stage 05.1.

## 12. Scope limits

No storage root management, file import/copy/move/delete, BLAKE3 hashing, deduplication, recovery scanner, physical verification, provider network retrieval, URL import, app workflows, main UI, or performance profiling was implemented. No theme identifiers, theme definitions, or rendering backend selection were changed. The existing egui theme adapter was updated to the egui 0.37 theme-specific style API so the project compiles against its pinned UI dependency.

## 13. Exact validation

### Stage 05 historical CI

GitHub Actions run [47015744874](https://github.com/raynottt/shiori/actions/runs/47015744874) validated code head `34bf6a956822f6c63c41b9116cb9c614e0575aee` on Windows x64/MSVC with stable Rust 1.100.1. It passed `cargo check --all-targets`, 26 unit tests, 3 integration tests, `cargo build --release`, `cargo tree -e features` and the guard against active `wgpu`/`egui-wgpu` features. Its repository-wide rustfmt audit was non-blocking and emitted diffs; it is historical evidence, not a formatting pass.

### Stage 05.1 close-out CI

GitHub Actions run [47025534079](https://github.com/raynottt/shiori/actions/runs/47025534079) tested source head `ca3dd31f59ea8eecb24cb1ccea5f23af01fcce93` on Windows x64/MSVC. Both validation jobs checked out that exact commit.

| Command / check | Stable Rust 1.100.1 | Rust 1.95.0 |
|---|---:|---:|
| `cargo fmt --all -- --check` | PASS (blocking) | covered by stable formatting job |
| `cargo check --all-targets --locked` | PASS | PASS |
| `cargo test --all-targets --locked` | PASS — 26 unit + 3 integration | PASS — 26 unit + 3 integration |
| `cargo build --release --locked` | PASS | PASS |
| `cargo tree -e features --locked` | PASS | not duplicated |
| Explicit active-tree guard for `wgpu` / `egui-wgpu` | PASS | not duplicated |

Compiler versions from the logs:
- Stable: rustc 1.100.1 (20ddd0171 2026-11-25); cargo 1.100.1 (3acc79c0c 2026-11-05).
- Declared MSRV: rustc 1.95.0 (59807616e 2026-04-14); cargo 1.95.0 (f2d3ce0bd 2026-03-21).

The lockfile was generated using `cargo +1.95.0 generate-lockfile`, committed, and then consumed by the checks with `--locked`. `cargo fmt --all` and the exact blocking `cargo fmt --all -- --check` both ran successfully. The bootstrap commit also passed `git diff --check`.

The uploaded feature-graph artifact from run 47025534079 was inspected directly. It contains `eframe feature "glow"` and `rusqlite feature "bundled"`; there are zero active feature-tree matches for `wgpu v[0-9]` or `egui-wgpu v[0-9]`. The Cargo log also records downloads of optional archives `wgpu 30.0.2` and `egui-wgpu 0.37.0`; downloaded/cache presence is not conflated with active feature selection.

The close-out source commit modifies only Cargo.lock and rustfmt whitespace/layout in Rust files; database behavior, Cargo.toml dependency pins, SQL migrations and schema were not changed. Documentation/workflow close-out changes are subsequent to this code-validation head and are covered by the pull-request workflow.

## 14. Remaining limitations

The Stage 05.1 repository-hygiene items are verified:
- `Cargo.lock` is committed on the close-out branch.
- Repository rustfmt is clean and the CI formatter check is blocking.
- Locked build/test commands pass on stable Rust 1.100.1 and the declared MSRV Rust 1.95.0.
- The active dependency feature graph was captured and reviewed.
- The workflow runs on relevant pull requests to `main` and pushes to `main`.

The following are deliberately not claimed by this work:
- Manual GUI launch or visual inspection.
- Installer or packaged-application behavior.
- Measured performance, memory use or startup/idle budgets.
- A separately recorded runtime SQLite version string beyond the connection diagnostics API and tests.

These items do not change SQLite semantics and were outside this repository-hygiene close-out. Stage 06 storage features remain unimplemented.

## 15. Roadmap confirmation

The implementation is limited to Stage 05 — SQLite Data Layer. `docs/ROADMAP.md` was not edited. Stage 06 — Local Storage Engine remains unimplemented and should not begin until Stage 05 review and its remaining repository hygiene items are complete.

## 16. Git publication

- Stage 05 implementation PR #2 was merged into `main` on 2026-12-03.
- Stage 05 merge commit: `85aa172c3641ac0a24a1c2d997918dd2187a252f`.
- Stage 05.1 baseline: `main` at `876a84f033e454965939a6d7db8c8f5b4c086227`.
- Stage 05.1 branch: `chore/stage-05-tech-debt`.
- Validated Rust/lockfile source head: `ca3dd31f59ea8eecb24cb1ccea5f23af01fcce93`.
- The close-out is submitted as a separate pull request targeting `main`; it is not merged by this task.
- `main` is unchanged by Stage 05.1.
