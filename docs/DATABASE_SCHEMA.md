# SHIORI Database Schema

**Status:** Implemented reference for schema version 1  
**Migration:** migrations/0001_initial_schema.sql  
**Version tracking:** SQLite PRAGMA user_version only  
**Timestamp representation:** UTC Unix milliseconds in SQLite INTEGER columns

The migration is the executable authority. It is embedded at compile time using include_str!, and runtime startup does not search the current working directory for SQL.

## 1. Invariants

- SQLite stores catalogue metadata and relationships; physical asset bytes remain ordinary files.
- Every collection and mod belongs to exactly one game.
- A mod may belong to multiple collections of its own game only.
- Collection deletion removes membership links, not mods.
- Mod deletion removes catalogue/link records but does not delete stored asset rows or files.
- Stored asset deletion is restricted while referenced by a mod or import job.
- Game deletion is restricted while collections or mods remain.
- Every opened connection enables and verifies foreign keys.
- Every migration and multi-row repository workflow is transactional.
- Repositories never inspect a file path or check file existence.

## 2. Versioned migrations

The only version tracker is PRAGMA user_version. Version 1 is the initial catalogue schema. The registry is compile-time embedded and checked for strictly contiguous versions starting at 1.

Each missing migration runs in a BEGIN IMMEDIATE transaction. Its DDL and user_version update commit atomically. A failed statement rolls back the partial migration. Repeated initialization is idempotent. A database version newer than the application supports is rejected without destructive changes. Released migration files are immutable; future schema changes must use a new numbered file.

## 3. Tables

All tables use SQLite STRICT typing. Catalogue primary keys are INTEGER PRIMARY KEY.

| Table | Purpose | Important constraints |
|---|---|---|
| games | Independent game roots | Non-empty name; unique non-empty slug; created/updated timestamps |
| collections | Collections owned by a game | Game FK with RESTRICT; unique game/name and game/id |
| mods | Mod catalogue metadata | Game FK with RESTRICT; unique game/id for composite membership FK |
| collection_mods | Ordered collection-to-mod junction | PK collection/mod; two composite game-aware foreign keys; added timestamp |
| stored_assets | Metadata for content-addressed ordinary files | blake3 only; 32-byte hash; non-negative size; unique hash identity and relative path; constrained state |
| mod_assets | Many-to-many mod/asset relation | Mod deletion cascades link; asset deletion restricted; role and original filename |
| tags | Display and normalized tag names | Unique non-empty normalized value |
| mod_tags | Mod/tag junction | Composite PK prevents duplicate association |
| metadata_records | External metadata provenance | Mod FK; provider required; optional external ID and JSON; one logical identity per mod/provider/external ID |
| settings | Independent key/value settings | Stable primary key; value limited to 64 KiB |
| import_jobs | Future import journal | Unique text operation ID; constrained state; optional 32-byte expected hash, size and result-asset FK |

No file contents are stored as BLOBs. The only BLOB values are fixed-size hash bytes.

## 4. Same-game membership is a SQLite invariant

Both collections and mods expose UNIQUE(game_id, id). The junction repeats game_id and references both parent composite keys:

~~~sql
FOREIGN KEY (game_id, collection_id)
    REFERENCES collections(game_id, id) ON DELETE CASCADE,
FOREIGN KEY (game_id, mod_id)
    REFERENCES mods(game_id, id) ON DELETE CASCADE
~~~

Consequently, a collection and mod from different games cannot be linked, even if repository-side checks are bypassed. Duplicate membership is prevented by the junction primary key.

## 5. Asset and import state constraints

Stored asset states are staging, available, missing, quarantined, and pending_delete. The only permitted hash algorithm is blake3 and its hash must contain exactly 32 bytes. Supported mod/asset roles are archive, patch, documentation, preview, and other.

Import job states are queued, copying, hashed, staged, finalizing, committed, cancelled, failed, and needs_recovery. These values prepare the schema for the import protocol; no import transitions, staging, hashing or file work are implemented in Stage 05.

Provider provenance payloads are limited to 1 MiB. Provider passwords, tokens, API secrets and other credentials must never be stored there.

## 6. Index inventory

1. idx_collections_game_sort (game_id, sort_order, id)
2. idx_mods_game_name (game_id, name COLLATE NOCASE, id)
3. idx_collection_mods_mod (mod_id, collection_id)
4. idx_collection_mods_game_collection (game_id, collection_id)
5. idx_collection_mods_game_mod (game_id, mod_id)
6. idx_collection_mods_collection_sort (collection_id, sort_order, mod_id)
7. idx_mod_assets_asset (asset_id, mod_id)
8. idx_mod_tags_tag (tag_id, mod_id)
9. idx_metadata_records_identity (mod_id, provider, ifnull(external_id, '')) — unique, including NULL external IDs
10. idx_import_jobs_state_updated (state, updated_at, id)
11. idx_import_jobs_result_asset (resulting_asset_id)

Primary keys and declared unique constraints provide the remaining indexes. There is no FTS table or speculative search index.

## 7. IDs and timestamps

GameId, CollectionId, ModId, AssetId and TagId are distinct Rust newtypes wrapping positive i64 values. They have explicit conversions to/from SQLite integer values. Invalid non-positive IDs are rejected.

UtcTimestamp is UTC Unix milliseconds since 1970-01-01. Conversion from SystemTime checks the epoch and integer range; conversion back uses checked arithmetic and reports out-of-range values.

Import operation identifiers remain text identifiers.

## 8. Tag normalization policy

Tag names are normalized deterministically:

1. Reject blank input and names longer than 512 UTF-8 bytes.
2. Trim Unicode whitespace for the display spelling.
3. Apply Unicode NFKC compatibility normalization.
4. Apply Unicode lowercase conversion.
5. Apply NFKC again.
6. Collapse internal Unicode whitespace runs to one ASCII space.

Display spelling is stored independently from the normalized key. The first inserted display spelling is preserved; subsequent equivalent spellings do not silently replace it. This is Unicode lowercase conversion, not full Unicode case folding (for example, ß is not expanded to ss). The implementation uses unicode-normalization 0.1.26.

## 9. Connection configuration

| Setting | File-backed | In-memory | Purpose |
|---|---|---|---|
| foreign_keys | ON | ON | Relationship enforcement |
| journal_mode | WAL | MEMORY | WAL for file concurrency; MEMORY for SQLite in-memory databases |
| synchronous | FULL (2) | FULL (2) | Conservative commit durability |
| busy_timeout | 3000 ms | 3000 ms | Bounded contention wait |
| wal_autocheckpoint | 1000 pages | 1000 pages | Automatic WAL checkpoint threshold; inert for MEMORY |

The connection reads back and verifies effective settings and reports sqlite_version() through ConnectionDiagnostics. WAL is not a backup mechanism; checkpoint/shutdown and backup policy remain application responsibilities.

Database owns one Connection. It is not globally shared, pooled or wrapped in a mutex. Database::open configures but does not migrate automatically; callers must explicitly call migrate() before repository access.

## 10. Repository boundary and deletion

- GameRepository: insert, get, bounded deterministic summaries, update, delete.
- CollectionRepository: insert, get, bounded per-game ordered summaries, update, delete.
- ModRepository: insert, get, bounded per-game summaries, update, delete.
- CollectionMembershipRepository: transactional add, remove, contains, bounded ordered listing.
- TagRepository: create-or-get, normalized lookup, transactional attach, remove link, bounded list.
- SettingsRepository: keyed read, keyed upsert, explicit remove.

List limits are explicitly required and range from 1 through 200. SQL values are parameters; queries project explicit columns. The raw connection is not exposed publicly.

Collection deletion cascades membership links only. Mod deletion cascades memberships, tags, provenance and mod/asset links but preserves stored_assets. Asset deletion is restricted while referenced. Game deletion is restricted while children remain. Nothing here scans, checks, moves or deletes physical files.

## 11. Current limits

Schema version 1 is the only production migration. Multi-version upgrade behavior is covered using synthetic test migrations. No backup/restore, asset lifecycle, import orchestration, provider retrieval, advanced search, application use cases or UI data flow is included. The Rust tests and bundled SQLite runtime must still be verified under the project toolchain; see DATABASE_IMPLEMENTATION_REPORT.md.


## Stage 06 forward migration — schema version 2

Stage 06 adds `migrations/0002_storage_import_intent.sql`. Migration `0001_initial_schema.sql` remains unchanged.

The version 2 migration extends the existing `import_jobs` table with:

| Column | Type / constraint | Purpose |
|---|---|---|
| `target_mod_id` | INTEGER, FK `mods(id)`, `ON DELETE SET NULL` | Intended mod association to be completed after the canonical object is verified |
| `asset_role` | TEXT CHECK archive/patch/documentation/preview/other | Requested `mod_assets.role` |
| `original_name` | TEXT CHECK non-empty, <=512 UTF-8 bytes | User/source-facing filename metadata |

Index added: `idx_import_jobs_target_mod(target_mod_id)`.

The three intent fields are set together by the typed storage repository when a mod association is requested. When no mod target is specified, they remain NULL. If the target mod is removed before import completion, the FK sets `target_mod_id` to NULL; the physical asset may still be committed without creating a mod link.

The extension preserves the Stage 05 state enumeration and reuses `settings` for root/relocation configuration. Asset content remains outside SQLite.
