# SHIORI Database Implementation Report

**Stage:** 05 — SQLite Data Layer  
**Status:** Source and migration implementation published on a feature branch; Rust/Cargo validation pending  
**Base commit:** `4a500bb46bab3da68f2685719f5e8c39592cdf51`  
**Date:** 2026-12-02  
**Scope:** Database infrastructure only. `docs/ROADMAP.md` was not changed.

## 1. Summary

Stage 05 adds a synchronous SQLite persistence layer built around rusqlite 0.43.0 and bundled SQLite. The implementation includes one immutable initial SQL migration, a transactional runner based on `PRAGMA user_version`, explicit connection configuration, typed entity identifiers/records, bounded repository queries, persistent key-value settings, and metadata-only tables/API for stored assets and import journal entries.

The implementation preserves the existing eframe 0.37.0 / glow manifest configuration and the six-theme system. No UI/database wiring, sample catalogue data, network access, physical storage operations, file hashing or file import was added.

## 2. Selected binding and SQLite version

Manifest declaration:

- `rusqlite = "=0.43.0"`
- `default-features = false`
- `features = ["bundled"]`

Upstream rusqlite v0.43.0 declares Rust 1.89 and MIT; its native `libsqlite3-sys` dependency is 0.40.0 (Rust 1.88, MIT). Its bundled source is SQLite 3.54.1; SQLite is public domain. The project's existing Rust version floor is 1.95.

The code exposes `Database::diagnostics()` to report the actual SQLite runtime version and effective connection PRAGMAs. That diagnostic has not been run in a SHIORI executable because Cargo/rustc are unavailable. Therefore 3.54.1 is the expected bundled source version, not a runtime measurement.

No `Cargo.lock` was fabricated. A real Cargo resolution and lockfile should be generated and reviewed on a machine with the toolchain.

## 3. Database ownership and lifecycle

- `Database::open(path)` creates/opens one explicit file-backed connection.
- `Database::open_in_memory()` provides a separate in-memory connection for tests.
- `Database::open_with_config` and `open_in_memory_with_config` permit a bounded busy timeout.
- The caller owns the `Database`; it owns exactly one `rusqlite::Connection`.
- Repositories are lightweight borrowed handles and cannot outlive the database.
- No global connection, connection pool, `Arc<Mutex<Connection>>`, hidden reopen or per-frame work exists.
- The application must call `migrate()` before repository methods use schema objects.
- `close(self)` consumes the database and returns any SQLite close error.

This ownership is suitable for a future database worker to own and serialize, without adding the worker prematurely.

## 4. Connection configuration

| Setting | Selected value |
|---|---|
| Foreign keys | `PRAGMA foreign_keys=ON`; verified after setting |
| File-backed journal | WAL; requested and verified |
| In-memory journal | MEMORY; WAL is not applicable to this private in-memory connection |
| Durability | `PRAGMA synchronous=FULL` (numeric value 2); verified |
| Busy timeout | 5,000 ms default; caller may configure 1–30,000 ms |
| WAL auto-checkpoint | 1,000 pages for file-backed connections |

FULL durability is conservative and syncs WAL commits; it is not a substitute for backups or protection from all hardware failures. WAL permits readers alongside a writer but still serializes writes. Long-running readers can delay checkpoints and increase WAL size. Auto-checkpoint configuration is a starting policy, not a measured optimization.

The code reports runtime version, schema version, foreign keys, journal mode, synchronous mode, busy timeout and WAL auto-checkpoint via `DatabaseDiagnostics`. Effective values remain unverified until Rust integration tests run.

## 5. Schema and migrations

Schema version 1 uses the single source of version state: `PRAGMA user_version`. The migration SQL is compile-time embedded and does not depend on the executable's working directory.

`migrations/0001_initial_schema.sql` creates 11 STRICT tables:

1. `games`
2. `collections`
3. `mods`
4. `collection_mods`
5. `stored_assets`
6. `mod_assets`
7. `tags`
8. `mod_tags`
9. `metadata_records`
10. `settings`
11. `import_jobs`

It creates nine secondary indexes in addition to primary/unique constraint indexes. See [DATABASE_SCHEMA.md](DATABASE_SCHEMA.md) for the full columns, keys, indexes and policies.

### Same-game membership

`collection_mods` includes `game_id` and has two composite foreign keys:

- `(game_id, collection_id) -> collections(game_id, id)`
- `(game_id, mod_id) -> mods(game_id, id)`

Both parent tables expose matching composite unique keys. This makes same-game membership a SQLite invariant, not just Rust validation. The membership primary key rejects duplicates.

### Migration behavior

Migrations are validated as consecutively numbered, start at 1, and run one at a time with `TransactionBehavior::Immediate`. The SQL batch and `user_version` update are within the same transaction. A deliberate failing migration test checks that both the partial DDL and version change roll back. Newer unsupported schema versions are rejected; an existing user database is not dropped/recreated.

## 6. Repository inventory

| Repository | Responsibility |
|---|---|
| `GameRepository` | Insert/get/update/delete and bounded ordered summaries |
| `CollectionRepository` | Insert/get/update/delete and bounded per-game ordered records |
| `ModRepository` | Insert/get/update/delete and bounded per-game summaries |
| `CollectionMembershipRepository` | Add/remove/contains and bounded ordered membership list |
| `TagRepository` | Create-or-get, normalized lookup, attach/detach and bounded list |
| `SettingsRepository` | Read one key, upsert one key/value and remove one key |
| `StoredAssetRepository` | Insert/get asset metadata only |
| `ImportJournalRepository` | Insert/get journal metadata only |

Records are compact and typed. Entity IDs are distinct positive integer newtypes. Missing read results are `Option`; update/delete of missing records return `DatabaseError::NotFound`. Query limits are 1–500 (default 50). SQL uses bound parameters, explicit projections and deterministic ordering.

### Tag normalization

The stable policy is: trim leading/trailing Unicode whitespace, collapse internal Unicode whitespace runs to one ASCII space, then apply Rust Unicode lowercase mapping. It does not apply Unicode NFC/NFKC or locale-specific case folding. The first stored display name wins on a normalized-key collision.

### Settings

Settings are individual key/value rows. The database does not validate JSON semantics or interpret a theme ID; the application component validates the value against its own setting contract. Existing theme IDs and definitions were not changed.

## 7. Data integrity and deletion behavior

- Foreign keys are enabled and verified for every `Database` connection.
- A collection cannot reference a missing game; a mod cannot reference a missing game.
- A membership cannot pair a mod and collection from different games.
- Duplicate collection membership is rejected by a composite primary key.
- Deleting a collection cascades its membership rows only; mods remain.
- Deleting a mod cascades its relationships/provenance but not the stored asset rows or physical bytes.
- Deleting a game is restricted while collections or mods remain.
- A stored asset row is restricted while referenced by a mod link or import job.
- Large archive/file data is never stored as SQLite BLOB.
- No repository checks file existence or runs any filesystem operation.

## 8. Transaction boundaries

- Each migration is one explicit IMMEDIATE transaction. Migration DDL and schema version commit together.
- Single-record repository methods use one SQL statement and SQLite's statement atomicity.
- Membership add performs read-only ownership/existence lookups followed by one insert; composite foreign keys enforce the invariant at insertion. Membership removal is one delete statement.
- There are no current multi-row catalogue workflows or generic transaction framework. Higher-level multi-row use cases belong in application/service orchestration at their later stage.

## 9. Error handling

`DatabaseError` distinguishes:

- Open failure.
- Connection configuration failure.
- Migration failure with migration version and retained rusqlite error.
- Unsupported future schema.
- Constraint violation.
- Busy/locked timeout.
- Corrupt/not-a-database.
- Not found.
- Invalid input.
- Other SQL failure.

Underlying rusqlite errors are retained for constraint, open, busy, corruption, migration and generic SQL failures. No production database path uses `unwrap()` or `expect()`.

## 10. Tests added

The change authors 19 new Rust tests:

- Migration: fresh initialization, repeat/idempotent initialization, partial DDL/version rollback on deliberate failure, data preservation through an additive test upgrade, future schema version rejection (4).
- Connection and type layer: effective PRAGMAs, in-memory behavior, busy timeout, invalid timeout bounds, timestamp conversion (5).
- Repository integration: CRUD, bounded/deterministic order, missing parents, case-insensitive uniqueness, same-game membership, duplicate membership, delete semantics, tag normalization/display behavior, settings upsert and reopen, metadata-only assets/import journal, query boundaries and missing records (8).
- Raw SQL integrity and transaction boundaries: digest length/state constraints, import state, referenced asset restriction, asset row surviving mod deletion, successful multi-statement commit, and rollback after a forced foreign-key failure (2).

The Rust test sources have not been executed in this environment. Test counts describe the tests authored, not passing tests.

## 11. Independent SQL check

The initial DDL and key constraints were reproduced against the available Python SQLite runtime (3.46.1):

- All 11 tables and secondary indexes were created successfully.
- Same-game foreign-key violation was rejected.
- 31-byte hash was rejected by the length check.
- A second NULL-external-ID metadata record for the same mod/provider was rejected by the partial unique index.
- `PRAGMA foreign_key_check` returned no rows.

This is a DDL/constraint smoke check using Python's SQLite 3.46.1. It does not validate rusqlite binding APIs, the bundled SQLite 3.54.1 runtime, the Rust migration runner, Cargo features, or the Windows build.

## 12. Exact validation results

Environment inspection:

- `command -v cargo` — unavailable.
- `command -v rustc` — unavailable.
- `command -v rustfmt` — unavailable.
- `command -v sqlite3` — unavailable.
- Local Git checkout/working tree — unavailable; repository changes were prepared against the audited GitHub `main` commit through the GitHub repository connection.

Attempted commands:

| Command | Result |
|---|---|
| `cargo fmt --all -- --check` | Not run successfully: `cargo: command not found` |
| `cargo check` | Not run successfully: `cargo: command not found` |
| `cargo test` | Not run successfully: `cargo: command not found` |
| `cargo build --release` | Not run successfully: `cargo: command not found` |
| `cargo tree -e features` | Not run: Cargo is unavailable |

No Cargo build, test, fmt, resolved dependency tree, Cargo.lock or native GUI/runtime validation is claimed.

## 13. Files changed

Created:

- `migrations/0001_initial_schema.sql`
- `src/database/error.rs`
- `src/database/types.rs`
- `src/database/migrations.rs`
- `src/database/repositories.rs`
- `src/database/mod.rs`
- `src/database/integrity_tests.rs`
- `tests/database.rs`
- `docs/DATABASE_IMPLEMENTATION_REPORT.md`

Modified:

- `Cargo.toml`
- `src/lib.rs`
- `docs/DATABASE_SCHEMA.md`
- `docs/DEPENDENCY_AUDIT.md`

Not modified:

- `docs/ROADMAP.md`
- Existing app shell, UI widgets, theme definitions/IDs, storage implementation, or existing product data.

## 14. Known limitations and deferred work

- Cargo/rustc absence prevents compiling, running Rust tests, formatting or resolving the final feature graph here.
- No generated `Cargo.lock`; generate it using Cargo and review it before merge.
- No actual SQLite runtime diagnostic from a SHIORI binary; bundled 3.54.1 is the dependency-source expectation.
- No Windows x64 release build or GUI launch.
- No backup/restore subsystem.
- Metadata payload limits/retention and broader provider repository are not implemented.
- No cursor paging, query search/filter framework, or large-catalog benchmark.
- No asset path validation, file hashing, copying, deduplication, import orchestration, storage-root handling, recovery, relocation, verification or physical deletion.
- No application workflows or UI/database data flow.

## 15. Scope and next stage

This change implements Stage 05 database infrastructure only. It does not implement the superseded application-shell scope. The next approved stage is **Stage 06 — Local Storage Engine**. Do not begin that stage as part of this change.

`docs/ROADMAP.md` remains untouched for the project's separate roadmap reconciliation.
