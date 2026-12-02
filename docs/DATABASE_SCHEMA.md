# SHIORI Database Schema

**Status:** Implemented in migration 0001; Rust execution and Windows runtime verification are pending.  
**Schema version:** 1 (`PRAGMA user_version`)  
**Related:** [Architecture](ARCHITECTURE.md) · [Storage](STORAGE_DESIGN.md) · [Performance plan](PERFORMANCE_PLAN.md) · [Implementation report](DATABASE_IMPLEMENTATION_REPORT.md)

## 1. Implemented invariants

SQLite is authoritative for catalogue metadata and relationships. Physical mod files remain ordinary files outside the database; large file contents are never stored as BLOBs.

- Every collection belongs to exactly one game.
- Every mod belongs to exactly one game.
- A mod may belong to several collections of that same game.
- SQLite composite foreign keys enforce same-game collection membership.
- Removing a collection removes its membership rows, not its mods.
- Removing a mod removes metadata associations, not stored asset rows or physical files.
- An asset referenced by `mod_assets` or an import journal row cannot be deleted.
- Game deletion is restricted while a collection or mod references the game.
- Foreign keys are enabled and verified on each `Database` connection.
- Migrations and schema-version changes run in one transaction per migration.
- Persisted timestamps are UTC Unix milliseconds stored as SQLite `INTEGER`.

## 2. Migration and schema version

The sole schema-version source is `PRAGMA user_version`; there is no second migration-history table.

| Version | File | Result |
|---:|---|---|
| 1 | `migrations/0001_initial_schema.sql` | Initial catalogue, relationship, asset metadata, provenance, settings and import-journal schema |

`src/database/migrations.rs` embeds the SQL at compile time with `include_str!`, validates that registered migrations are consecutive starting at 1, and applies each missing migration with `BEGIN IMMEDIATE`. The SQL batch and `PRAGMA user_version` update commit together. A failed batch or version update is rolled back. A database whose `user_version` is greater than the highest migration supported by this binary is rejected before any migration is attempted.

Migrations are immutable after publication. Future schema changes must be introduced as a new, higher-numbered SQL file and registry entry. Do not edit migration 0001 after it has shipped.

## 3. Tables and constraints

The migration creates 11 `STRICT` tables.

### 3.1 `games`

- `id INTEGER PRIMARY KEY`.
- Required nonblank `name` and `slug`; optional `description`.
- `slug` is unique with SQLite `NOCASE` collation.
- `created_at` and `updated_at` are required UTC Unix milliseconds; `updated_at >= created_at`.
- Parent for collections and mods; both relationships use `ON DELETE RESTRICT`.

SQLite's built-in `NOCASE` collation folds ASCII letters only. It is not Unicode case folding. Slugs should therefore be supplied in a stable application-defined slug format.

### 3.2 `collections`

- `id INTEGER PRIMARY KEY`, required `game_id`, nonblank `name`, optional `description`, `sort_order`, and timestamps.
- `UNIQUE(game_id, id)` is the referenced composite key for the junction table.
- `UNIQUE(game_id, name)` prevents a collection name from being repeated within a game; the name uses SQLite's ASCII `NOCASE` collation.
- `game_id -> games(id)` uses `ON DELETE RESTRICT`.

### 3.3 `mods`

- `id INTEGER PRIMARY KEY`, required `game_id` and nonblank `name`.
- Optional `description`, `source_url`, `source_name`, `version`, `author`.
- Required creation/update timestamps.
- `UNIQUE(game_id, id)` is the composite key referenced by collection membership.
- `game_id -> games(id)` uses `ON DELETE RESTRICT`.

### 3.4 `collection_mods`

The relationship table repeats `game_id` intentionally:

- `PRIMARY KEY(collection_id, mod_id)` prevents duplicate membership.
- `(game_id, collection_id) -> collections(game_id, id) ON DELETE CASCADE`.
- `(game_id, mod_id) -> mods(game_id, id) ON DELETE CASCADE`.
- `sort_order` controls placement within one collection; `added_at` records membership time.

Both foreign keys must match the same `game_id`. A collection and mod from different games therefore cannot be joined, even if a caller bypasses the Rust repository and executes SQL directly. Deleting a collection cascades only to membership rows. Deleting a mod cascades only to its dependent metadata relationships.

### 3.5 `stored_assets`

Metadata only; this table does not contain file bytes:

- `id INTEGER PRIMARY KEY`.
- `hash_algorithm` is constrained to `blake3`.
- `content_hash` is a BLOB constrained to exactly 32 bytes.
- `byte_size >= 0`.
- `relative_path` is nonblank and unique.
- Asset state is restricted to `staging`, `available`, `missing`, `quarantined`, or `pending_delete`.
- Required `created_at`; optional `verified_at`.
- `(hash_algorithm, content_hash)` is unique.

The database stores the relative path as data; repository methods do not check the filesystem, canonicalize paths, hash content, or delete files. Root containment, path validation, hashing, and verification are Stage 06 responsibilities.

### 3.6 `mod_assets`

- Many-to-many link between mods and stored assets.
- `PRIMARY KEY(mod_id, asset_id, role)` permits distinct roles for the same asset/mod pair while rejecting duplicate role links.
- Roles currently accepted by the schema: `archive`, `patch`, `documentation`, `preview`, `other`.
- `original_name` is required display metadata; `added_at` records link creation.
- Deleting a mod cascades the link row. Deleting a referenced asset is `RESTRICT`.

### 3.7 `tags` and `mod_tags`

- `tags`: integer ID, display `name`, unique binary-collated `normalized` key, creation timestamp.
- `mod_tags`: `PRIMARY KEY(mod_id, tag_id)`; both foreign keys cascade with their parent metadata records.
- Tag normalization is shared by the repository and tested. It trims leading/trailing Unicode whitespace, collapses internal Unicode whitespace runs to one ASCII space, then applies Rust's Unicode lowercase mapping.
- The policy does not perform Unicode NFC/NFKC normalization or locale-sensitive case folding. Canonically equivalent code-point sequences can remain distinct.
- A normalization collision returns the pre-existing tag and preserves its original display spelling; it never silently rewrites that spelling.

### 3.8 `metadata_records`

Stores optional provider provenance for a mod:

- Provider identifier, optional external ID, retrieval timestamp and optional JSON text.
- `mod_id -> mods(id) ON DELETE CASCADE`.
- For a non-NULL external ID, `(mod_id, provider, external_id)` is unique.
- For a NULL external ID, a partial unique index permits at most one row per `(mod_id, provider)`.
- No credential, password, token or API-secret columns exist.

### 3.9 `settings`

- `key TEXT PRIMARY KEY`, `value_json TEXT NOT NULL`, `updated_at INTEGER NOT NULL`.
- Values are stored independently by stable key; the database layer does not interpret app-specific JSON.
- The theme component retains responsibility for validating a value such as `theme_id` against its existing stable theme IDs.
- No whole-catalogue serialized document is used.

### 3.10 `import_jobs`

Database journal metadata only:

- String operation ID primary key.
- State restricted to `queued`, `copying`, `hashed`, `staged`, `finalizing`, `committed`, `cancelled`, `failed`, `needs_recovery`.
- Required source path text; optional staging path, expected BLAKE3 digest (NULL or 32 bytes), byte size (NULL or nonnegative), resulting asset reference, error code and error detail.
- Required creation/update timestamps.
- `resulting_asset_id -> stored_assets(id) ON DELETE RESTRICT`.

No import pipeline, staging directory, hashing, recovery scanner or filesystem side effect is implemented here.

## 4. Indexes

Migration 0001 creates these nine secondary indexes:

| Index | Purpose |
|---|---|
| `idx_collections_game_sort` | Collections by game and order/name |
| `idx_mods_game_name` | Mod summaries by game and name |
| `idx_collection_mods_mod` | Reverse lookup from mod to collections |
| `idx_mod_assets_asset` | Asset references by asset ID |
| `idx_mod_tags_tag` | Mods attached to a tag |
| `idx_metadata_mod_provider` | Provider metadata by mod/provider |
| `idx_metadata_mod_provider_external` | Unique non-NULL provider IDs per mod |
| `idx_metadata_mod_provider_without_external_id` | Unique provider row per mod when external ID is NULL |
| `idx_import_jobs_state_updated` | Journal rows by state and update time |

Primary keys and `UNIQUE` constraints create their own SQLite indexes. Additional indexes should be justified with representative `EXPLAIN QUERY PLAN` results rather than added speculatively.

## 5. Connection configuration

`Database::open(path)` and `Database::open_in_memory()` use the same explicit configuration path.

| Setting | File-backed database | In-memory database |
|---|---|---|
| `foreign_keys` | `ON`, read back and verified | `ON`, read back and verified |
| `journal_mode` | `WAL`, read back and verified | `MEMORY` (WAL is not available for a private in-memory DB) |
| `synchronous` | `FULL` (numeric value 2), verified | `FULL` (numeric value 2), verified |
| `busy_timeout` | Default 5,000 ms; configurable from 1 to 30,000 ms | Same |
| `wal_autocheckpoint` | 1,000 pages | SQLite default; not used as a WAL policy |

`FULL` durability asks SQLite to sync the WAL at transaction commit. It is intentionally conservative; it does not provide protection against every hardware/controller failure. WAL improves reader/writer coexistence but still permits only one writer at a time. SQLite auto-checkpointing is configured at 1,000 pages; a long-running reader may delay checkpoint completion and allow the WAL file to grow. WAL is not a backup. A later application lifecycle must close readers and checkpoint the WAL as part of a deliberate shutdown/backup policy.

The default busy timeout is finite. Configuration rejects zero and values above 30 seconds. The runtime diagnostic reports the SQLite version and effective `foreign_keys`, `journal_mode`, `synchronous`, `busy_timeout`, `wal_autocheckpoint`, and `user_version` settings.

## 6. Rust ownership and repository boundary

`Database` owns one `rusqlite::Connection`. It is explicit, not global, pooled, shared through `Arc<Mutex<_>>`, or reopened per query. Repository handles borrow that connection from `Database`. The future database worker can own one `Database` value and serialize repository calls without redesigning repository ownership.

The application must call `migrate()` after opening the database and before using schema-dependent repository methods. No database operation is performed by egui rendering. The database module has no egui, theme or filesystem dependency.

Lists accept `PageLimit`, constrained to 1–500 records with a default of 50. Queries use named projections, parameterized statements and deterministic orderings. Large list APIs do not return unbounded collections. Repository methods return compact records/summaries rather than aggregate catalogue graphs.

## 7. Repository inventory

| Repository | Implemented responsibilities |
|---|---|
| `GameRepository` | Insert, get, bounded ordered summaries, update, delete (game FK restriction is surfaced) |
| `CollectionRepository` | Insert for a game, get, bounded per-game list ordered by `sort_order`, update, delete |
| `ModRepository` | Insert for a game, get, bounded per-game summaries, update, delete |
| `CollectionMembershipRepository` | Add, remove, membership existence, bounded ordered list; SQLite checks same-game composite keys and duplicates |
| `TagRepository` | Create-or-get by normalized key, get by normalized name, attach, detach, bounded list |
| `SettingsRepository` | Read one key, upsert one key/value, remove one key |
| `StoredAssetRepository` | Insert/read compact asset metadata only |
| `ImportJournalRepository` | Insert/read import journal metadata only |

The schema also prepares `mod_assets` and `metadata_records`; complete association/provider repositories and workflows are deferred. There is no generic repository trait.

A missing `get` result is `Ok(None)`. Mutations that target a missing record return `DatabaseError::NotFound`. SQLite constraint errors remain distinguishable and preserve their original `rusqlite::Error`.

## 8. Error and deletion behavior

`DatabaseError` distinguishes open failure, configuration failure, migration failure (with version and source), unsupported future schema version, constraint violation, busy/locked, corruption/not-a-database, not found, invalid input and other SQL errors.

- Game delete: SQLite `RESTRICT` while collections or mods exist.
- Collection delete: cascade membership rows; preserve mods, assets and files.
- Mod delete: cascade memberships, tags and provider records; preserve asset rows/files.
- Asset delete: no repository deletion API; a direct delete is blocked while `mod_assets` or `import_jobs` references the row.
- A missing storage root, absent physical file or orphaned on-disk file cannot trigger catalogue deletion because this module performs no filesystem operation.

Single-record repository mutations are one SQL statement. Each migration is one explicit `IMMEDIATE` transaction. No current repository method performs a multi-row business workflow.

## 9. Known limitations

- This is schema version 1 and has only one published migration.
- The `Database` API is synchronous; worker ownership is deferred.
- There is no application backup/restore implementation.
- There is no metadata payload size/retention policy yet.
- No application-specific JSON validation or theme setting loading occurs.
- Query limits are bounded, but cursor/keyset paging, search, filters and advanced sorting are deferred.
- Physical path validation, asset import, hashing, deduplication, verification, relocation, recovery and deletion belong to Stage 06.
- Cargo compilation, rusqlite integration tests and actual Windows runtime diagnostics have not been run in the current implementation environment.

The schema and constraints above describe the checked-in migration, not a claim of a successfully executed Cargo build.
