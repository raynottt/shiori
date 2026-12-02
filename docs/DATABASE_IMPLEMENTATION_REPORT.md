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

## 10. Test coverage added

Twenty Rust test cases are authored across ID/timestamp tests, migration tests, tag-normalization tests, database-backed tests and the public-API integration suite:

- Fresh schema, repeated migration and schema version.
- Failure rollback, preservation across valid upgrade and rejection of a future schema version.
- Connection PRAGMA verification, file reopen and settings persistence.
- Busy-timeout classification.
- CRUD, explicit missing reads, deterministic ordering and bounded list behavior.
- Missing-parent foreign keys, cross-game membership and duplicate membership.
- Unique slugs and collection names, collection deletion and restricted game deletion.
- 32-byte asset hash, duplicate hash, invalid asset/import states, asset deletion restriction and preservation after mod deletion.
- Tag normalization, stable display spelling, duplicate association and tag-attach rollback.
- Settings upsert, size limit and explicit deletion.

These are source tests, not executed test results.

## 11. Files changed

Created:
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
- docs/DATABASE_SCHEMA.md
- docs/DEPENDENCY_AUDIT.md

Not changed:
- docs/ROADMAP.md
- Existing app/UI and theme definitions/tokens
- Cargo.lock (not generated because Cargo was unavailable)

## 12. Scope limits

No storage root management, file import/copy/move/delete, BLAKE3 hashing, deduplication, recovery scanner, physical verification, provider network retrieval, URL import, app workflows, main UI, or performance profiling was implemented. No theme identifiers or renderer configuration was changed.

## 13. Exact validation

Environment inspection found cargo, rustc, rustup, rustfmt and sqlite3 CLI unavailable. No local repository checkout was available.

The requested Cargo commands could not run:
- cargo fmt --all -- --check — unavailable (command not found).
- cargo check — unavailable (command not found).
- cargo test — unavailable (command not found).
- cargo build --release — unavailable (command not found).
- cargo tree -e features — unavailable (command not found).

No Rust compile, Rust test, release binary, Cargo.lock, feature graph, Windows MSVC build or GUI result is claimed.

The SQL migration was executed independently using Python's standard-library sqlite3 module, which reported host SQLite 3.46.1. It created 11 tables and 11 indexes; foreign_keys read back as 1; a transaction simulation wrote user_version 1; an intentionally invalid follow-up statement rolled back. Schema probes rejected cross-game membership, duplicate links, short hashes, duplicate hash identity, invalid asset/import states, duplicate optional provenance identity and deletion of referenced assets. It also verified deleting a mod preserves asset metadata and deleting a collection preserves mods.

Observed host validation:
- PYTHON_SQLITE_TRANSACTION_SIMULATION=PASS
- SCHEMA_SQL_AND_RELATIONAL_CONSTRAINTS=PASS
- Tables=11; indexes=11; foreign_keys=1; user_version=1
- Host runtime=SQLite 3.46.1

This does not run the Rust migration runner or prove rusqlite/bundled SQLite 3.54.1 behavior. The 20 Rust tests remain unexecuted.

## 14. Limitations and next actions

The source implementation still requires compilation and tests under Rust 1.95. Generate and review Cargo.lock, inspect cargo tree -e features, run the full test suite, and verify the bundled SQLite runtime on Windows 10/11 x64 MSVC. Backup/restore, explicit WAL shutdown policy and release profiling remain later work.

## 15. Roadmap confirmation

The implementation is limited to Stage 05 — SQLite Data Layer. docs/ROADMAP.md was not edited. The next approved stage is Stage 06 — Local Storage Engine, only after Stage 05 source review and Rust build/test validation.

## 16. Git publication

The work is on stage-05-sqlite-data-layer from the audited main commit. The branch commit identifier is provided in the task handoff; the default main branch is not changed.
