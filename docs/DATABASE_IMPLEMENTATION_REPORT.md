# SHIORI Stage 05 — SQLite Data Layer Implementation Report

**Date:** 2026-12-02  
**Repository:** raynottt/shiori  
**Branch:** stage-05-sqlite-data-layer  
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

No query is executed in the render loop. The existing eframe/glow foundation and six-theme system are not modified.

## 2. Repository audit and working-tree boundary

GitHub showed main at 4a500bb46bab3da68f2685719f5e8c39592cdf51, with a Rust foundation, glow-based eframe manifest, six themes and architecture documents. The inspected public tree had no Cargo.lock, database module or migration directory.

There was no local SHIORI checkout in the execution workspace, so local git status, local branch metadata and local uncommitted/untracked changes could not be inspected. The earlier UI-shell overlay was not present in this workspace and was neither copied nor overwritten. Work was isolated on a new remote branch based on the verified main SHA. No existing UI/theme files were intentionally changed.

## 3. SQLite binding and build decision

- rusqlite pinned to 0.43.0.
- Features: default-features=false, bundled.
- Bundled SQLite source: 3.54.1 through libsqlite3-sys 0.40.0.
- rusqlite crate MSRV 1.89; project declared Rust version 1.95.
- unicode-normalization pinned to 0.1.26.
- rusqlite/libsqlite3-sys are MIT licensed; SQLite is public domain; unicode-normalization is MIT OR Apache-2.0.

Bundling compiles SQLite from the dependency's C sources and avoids a system SQLite DLL/version dependency for Windows packaging. No ORM, pool, async runtime, JSON framework, network provider or hashing implementation is added.

The resolved Cargo feature graph and actual bundled runtime version could not be observed because Cargo is unavailable. See Sections 13–14.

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

The latest Windows x64 / MSVC GitHub Actions run executed the current database test suite:

- Unit tests: **26 passed, 0 failed**.
- Integration tests: **3 passed, 0 failed**.
- Total: **29 passed, 0 failed**.

Coverage includes migration initialization/idempotence/rollback, future-schema rejection, connection PRAGMAs, busy-timeout classification, repository CRUD and ordering, missing-parent and same-game foreign keys, uniqueness and deletion restrictions, asset metadata integrity, tag normalization, settings persistence, and missing-record/query-limit behavior.

## 11. Files changed

Created:
- .github/workflows/stage-05-database.yml
- migrations/0001_initial_schema.sql
- src/database/mod.rs
- src/database/connection.rs
- src/database/error.rs
- src/database/ids.rs
- src/database/models.rs
- src/database/migrations.rs
- src/database/repositories.rs
- src/database/tests.rs
- tests/database_integration.rs
- docs/DATABASE_IMPLEMENTATION_REPORT.md

Modified:
- Cargo.toml
- src/lib.rs
- src/theme/egui.rs — compatibility fix for the egui 0.37 theme API; theme IDs and theme definitions remain unchanged
- docs/DATABASE_SCHEMA.md
- docs/DEPENDENCY_AUDIT.md

Not changed:
- docs/ROADMAP.md
- Cargo.lock — still absent from the published branch; Cargo generated its resolution only inside the CI runner

## 12. Scope limits

No storage root management, file import/copy/move/delete, BLAKE3 hashing, deduplication, recovery scanner, physical verification, provider network retrieval, URL import, app workflows, main UI, or performance profiling was implemented. No theme identifiers, theme definitions, or rendering backend selection were changed. The existing egui theme adapter was updated to the egui 0.37 theme-specific style API so the project compiles against its pinned UI dependency.

## 13. Exact validation

Validated on GitHub Actions run [47015744874](https://github.com/raynottt/shiori/actions/runs/47015744874), Windows x64 / MSVC, using stable Rust **1.100.1**. The run completed successfully for commit `34bf6a956822f6c63c41b9116cb9c614e0575aee`.

| Check | Result |
|---|---|
| `cargo check --all-targets` | PASS |
| Unit tests | PASS — 26/26 |
| Integration tests | PASS — 3/3 |
| `cargo build --release` | PASS |
| `cargo tree -e features` | PASS |
| Guard against `wgpu` / `egui-wgpu` in the resolved feature graph | PASS |

The feature graph confirms `eframe` with the `glow` backend and bundled `rusqlite 0.43.0` / `libsqlite3-sys 0.40.0`; the workflow explicitly fails if `wgpu` or `egui-wgpu` appears.

**Formatting is not clean.** `cargo fmt --all -- --check` printed formatting diffs in the new database files as well as existing application code. The workflow marks this audit non-blocking so compile/tests can run; its green step status must not be interpreted as a clean rustfmt check.

**Cargo.lock is still missing from the branch.** Cargo resolved dependencies in the GitHub Actions workspace, but the workflow did not commit the generated lockfile. Therefore dependency resolution is validated for this run, but the repository does not yet have a committed lockfile.

The workflow used stable Rust 1.100.1, not the declared Rust 1.95 minimum; an explicit Rust 1.95 compatibility run remains outstanding. The release binary was built but not launched as a GUI application. No runtime GUI, installer, or performance result is claimed.

The independent SQL smoke test previously executed the migration with host Python SQLite 3.46.1. The current Cargo tests additionally exercise the Rust migration/repository code against the bundled SQLite build. The report does not claim a measured SQLite runtime version beyond the diagnostics exposed by the application.

## 14. Remaining actions

1. Generate and commit a real `Cargo.lock` from Cargo's actual dependency resolution, then rerun validation with `--locked`.
2. Apply rustfmt to the changed Rust files and add a dedicated changed-files formatting check without reformatting unrelated baseline files.
3. Run a separate Windows x64 build/test job on Rust 1.95 to verify the declared minimum toolchain.
4. Perform GUI launch/runtime diagnostics and performance measurements at the stages that require them.

## 15. Roadmap confirmation

The implementation is limited to Stage 05 — SQLite Data Layer. `docs/ROADMAP.md` was not edited. Stage 06 — Local Storage Engine remains unimplemented and should not begin until Stage 05 review and its remaining repository hygiene items are complete.

## 16. Git publication

The implementation is published on `stage-05-sqlite-data-layer`, based on `main` commit `4a500bb46bab3da68f2685719f5e8c39592cdf51`. The validated code head is `34bf6a956822f6c63c41b9116cb9c614e0575aee`; the branch is separate from `main`.

At the time of this report update:
- `main` remains unchanged.
- No Stage 05 changes have been merged into `main`.
- The pre-existing Draft PR #1 points to the older `feat/sqlite-data-layer` branch, not this validated branch.
- `Cargo.lock` remains absent and is explicitly tracked as outstanding.

