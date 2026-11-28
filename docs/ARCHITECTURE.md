# SHIORI Architecture

**Status:** Proposed architecture baseline  
**Repository:** https://github.com/raynottt/shiori  
**Audit date:** 2026-11-28  
**Implementation status:** Documentation only; no application implementation existed in the audited repository.

## 1. Purpose and scope

This document defines the implementation architecture for SHIORI, a local-first Windows desktop archive for cataloguing game modifications, collections, source references, tags, images and reusable local files.

SHIORI is an organizer and archive, not a mod deployment tool. The initial product does not install mods into game directories, modify game files, require an account, upload local files, or depend on a remote service to open and browse an existing catalog.

This is a greenfield design, not a description of code that already exists. Repository audit evidence and limits are recorded below. Proposed architecture decisions are distinguished from verified facts.

## 2. Repository audit findings

The public GitHub repository was inspected on 2026-11-28.

| Item | Verified finding |
|---|---|
| Repository | raynottt/shiori |
| Visibility | Public |
| GitHub default branch setting | main |
| Repository size reported by GitHub | 0 KB |
| Contents endpoint | Reported that the repository is empty |
| Branch listing | Empty |
| Commit listing | GitHub returned 409: Git repository is empty |
| Recursive Git tree | GitHub returned 409: Git repository is empty |
| Description and detected language | None |
| License metadata | None |
| Cargo manifest and lockfile | Absent because the repository is empty |
| Rust source, tests, assets, migrations and CI | Absent because the repository is empty |

The repository metadata had no branch reference even though main was configured as the default branch name. The remote repository therefore had no commit to inspect at audit time.

The available execution workspace did not contain a SHIORI checkout. Rust tooling was unavailable in that workspace, so no local git status, cargo metadata, cargo tree, cargo check, cargo test, or formatting command was run. No dependency can honestly be described as already present or measured in this project.

The first documentation publication creates the initial repository content. It must not be mistaken for an application implementation.

## 3. Product and engineering constraints

The following constraints govern architecture decisions:

1. **Data integrity first.** Never silently lose catalog data or physical files. Destructive operations require explicit intent and recoverable state.
2. **Performance second.** Treat RAM, CPU, startup time, allocations and cache growth as acceptance requirements, not assumptions.
3. **Predictability.** Use explicit ownership, bounded queues, bounded caches and clear worker lifetimes.
4. **Local-first.** Core browsing, cataloguing and storage operations work without a network connection.
5. **Separation of concerns.** Domain rules do not depend on egui, database SQL is not embedded in widgets, and UI rendering does not perform slow filesystem work.
6. **Minimal complexity.** Use a modular monolith. Do not introduce microservices, a plugin framework, an event bus, or an asynchronous runtime without a demonstrated need.
7. **Technology invariants.** Stable Rust, eframe, egui, explicit glow rendering and SQLite are mandatory. Do not use wgpu, Tauri, Electron, WebView or a web application runtime.

## 4. Executive architecture decision

**Decision:** Build one native Rust process as a modular monolith. Run the eframe/egui interface on the main thread and assign database and long-running filesystem/image tasks to a small number of bounded worker threads.

The database is authoritative for catalog metadata and relationships. Ordinary files in a user-selected local storage root are authoritative for the bytes of imported assets. Asset identity is based on a streaming BLAKE3 content hash. A mod entry, collection membership and physical stored asset are distinct concepts.

### 4.1 High-level component view

```mermaid
flowchart TB
    UI["UI shell<br/>eframe · egui · glow"]
    APP["Application state and use-case coordination"]
    DOMAIN["Domain types and validation"]
    DBW["Database worker<br/>one owned SQLite connection"]
    FSW["Filesystem worker<br/>copy · hash · verify · recover"]
    IMW["Image worker<br/>bounded decode and thumbnail generation"]
    META["Optional metadata worker<br/>explicit provider requests"]
    SQL[("SQLite metadata database")]
    STORE[("User-selected asset storage<br/>ordinary files")]
    CACHE[("Regenerable thumbnail cache")]

    UI <-->|"commands and results"| APP
    APP --> DOMAIN
    APP <-->|"database messages"| DBW
    APP <-->|"filesystem messages"| FSW
    APP <-->|"preview messages"| IMW
    APP <-->|"explicit metadata requests"| META
    DBW <-->|"SQL and transactions"| SQL
    FSW <-->|"streaming file operations"| STORE
    IMW <-->|"bounded image reads/writes"| CACHE
    META --> DOMAIN
    DBW --> DOMAIN
    FSW --> DOMAIN
    IMW --> UI
```

The diagram expresses logical responsibilities, not a requirement to create a separate process for each box. Workers are threads inside the same executable. The domain is a shared set of types and rules; it does not own infrastructure resources.

### 4.2 Dependency direction

- domain contains identifiers, entity value types and rules. It must not import egui, rusqlite, filesystem APIs or provider clients.
- ui renders application state and dispatches user intent. It does not issue SQL or directly move stored assets.
- app coordinates navigation, selection, use cases and worker messages.
- services implements use cases and coordinates database/storage operations.
- database owns SQLite connection configuration, migrations, queries and transactions.
- storage owns physical path derivation, hashing, copy/finalization, verification and recovery.
- tasks owns bounded worker lifecycle, queues, cancellation and completion delivery.
- metadata isolates optional external provider behavior.
- theme provides semantic style tokens to the UI.

Avoid defining repository traits for every table before they are needed. Concrete service-to-database calls are adequate for the initial local application. Introduce an interface only when it removes real coupling or makes a meaningful test possible.

## 5. Proposed source layout

This is the target structure to introduce incrementally. It does not describe existing files.

    shiori/
    ├── Cargo.toml
    ├── Cargo.lock
    ├── rust-toolchain.toml
    ├── .gitignore
    ├── README.md
    ├── assets/
    │   ├── icons/
    │   └── fonts/
    ├── docs/
    │   ├── ARCHITECTURE.md
    │   ├── DATABASE_SCHEMA.md
    │   ├── STORAGE_DESIGN.md
    │   ├── PERFORMANCE_PLAN.md
    │   ├── DEPENDENCY_AUDIT.md
    │   └── ROADMAP.md
    ├── migrations/
    │   └── 001_initial_schema.sql
    ├── src/
    │   ├── main.rs
    │   ├── lib.rs
    │   ├── app/
    │   ├── domain/
    │   ├── database/
    │   ├── storage/
    │   ├── services/
    │   ├── tasks/
    │   ├── import/
    │   ├── metadata/
    │   ├── theme/
    │   ├── ui/
    │   └── platform/
    └── tests/

Do not create every directory as an empty shell in the first implementation commit. Add modules when a stage needs them.

## 6. Module responsibilities

| Module | Owns | Must not own |
|---|---|---|
| main | Native entry point and startup handoff | Domain workflows |
| app | Application lifecycle, shared UI state, commands and result handling | SQL statements and raw file-copy logic |
| domain | Typed IDs, entity/value types and domain validation | egui, SQLite or OS resources |
| database | SQLite connection, PRAGMAs, migrations, SQL and transactions | Widgets or asset file lifetime |
| storage | Storage layout, content hashing, object paths, verification and recovery | Collection semantics |
| services | Use cases and orchestration across domain/database/storage | Rendering |
| tasks | Bounded workers, channels, cancellation and progress messages | Persistent business entities |
| import | Import state transitions and journal recovery coordination | UI rendering |
| metadata | Optional provider clients, API mapping and provenance | Required startup behavior |
| theme | Theme IDs, semantic tokens and theme registry | Screen-specific styling |
| ui | Screens, panels, navigation, display state and interaction | Direct persistent storage access |
| platform | Windows shell integration and platform-specific paths | Cross-platform domain rules |

### 6.1 Domain entities

Use typed integer wrappers for database identity, for example GameId(i64), CollectionId(i64), ModId(i64) and AssetId(i64). This prevents accidental identifier substitution while keeping IDs small.

A Mod is a catalogued entry. A Collection is associated with one game. A mod may belong to several collections of that same game. A StoredAsset is one physical file and can be linked from multiple mods. A collection never owns a file, and removing a mod or membership does not imply physical asset deletion.

Keep domain values compact. Do not retain decoded images, archive bytes or full file contents in domain objects.

### 6.2 Application state

Keep application state deliberate and small:

- Navigation: active screen, selected game and collection IDs.
- Library view: search text, filters, sort mode, page cursor and current page of summaries.
- Selection: selected mod ID, not an entire archive of mod objects.
- Task view: active operation IDs and compact progress.
- Notifications: a bounded set of visible success/warning/error messages.

Fetch inspector details when the selected mod changes. Do not keep every mod description, relationship and metadata payload resident.

## 7. Application lifecycle

### 7.1 Startup

1. Resolve application data/cache locations using Windows conventions.
2. Open the SQLite database from the application data directory.
3. Configure connection PRAGMAs and validate the schema version.
4. Apply pending migrations transactionally; back up before destructive migrations.
5. Load small application settings, selected theme and storage-root configuration.
6. Initialize the database worker and bounded task coordinator.
7. Initialize the eframe/egui shell and apply the theme.
8. Request only the first library summary page and small navigation counts.
9. Display the window. Do not require network access.

A missing or unavailable asset storage root must not prevent the metadata catalog from opening. Existing catalog rows should remain browsable, with asset operations reporting that the storage volume is unavailable.

### 7.2 Shutdown

1. Stop accepting new work.
2. Signal cancellation to cancellable jobs.
3. Let non-cancellable commit/finalization sections reach a safe state.
4. Persist or retain import journal state.
5. Stop and join worker threads.
6. Save small UI preferences.
7. Checkpoint the SQLite WAL when appropriate.
8. Close the database connection and release texture/cache handles.

Do not abandon a file/database transition just because its originating screen was closed.

## 8. Database and filesystem boundary

SQLite stores Games, Collections, Mods, relationships, Tags, sources, metadata provenance, settings and import journal state. It must not store the large physical mod files as BLOBs.

The asset store contains ordinary files. A database row stores a 32-byte BLAKE3 hash, byte size, state and storage-root-relative path. Paths are generated by SHIORI and validated before filesystem access; database content must not be allowed to escape the configured root.

The schema, indexes, migration and deletion rules are specified in [DATABASE_SCHEMA.md](DATABASE_SCHEMA.md). Import, deduplication, recovery, relocation and safe-deletion details are specified in [STORAGE_DESIGN.md](STORAGE_DESIGN.md).

## 9. Background task model

Use bounded native Rust threads and standard-library bounded channels initially. A starting worker allocation is:

| Worker | Count | Work |
|---|---:|---|
| Database | 1 | Serialized SQLite requests and transactions |
| Filesystem | 1 | Copy, BLAKE3 hashing, import finalization and verification |
| Image | 1 | Restricted decode and thumbnail generation |
| Metadata | 0 initially; 1 when a provider is introduced | Explicit network requests |

Starting queue capacities: database 64, filesystem 8, image 16, metadata 8. These are initial limits to validate, not final benchmark results. Queue saturation must apply back-pressure.

Commands and results should carry operation IDs and compact values. Cancellation can use a shared atomic flag checked at safe boundaries. Progress should be coalesced/rate-limited rather than emitted for every file buffer. Workers should block while idle; do not implement permanent polling loops.

The UI should receive a repaint request when a completion or meaningful progress update arrives. It must not busy-wait on worker channels.

## 10. UI architecture

Use a compact three-zone shell:

- **Left:** Library, Games, Collections and Storage navigation.
- **Center:** game profiles, collection views, searchable/filterable/sortable mod summaries.
- **Right:** contextual mod inspector with description, source, tags, associated assets and metadata.
- **Top toolbar:** search, filters, sort and context-sensitive actions.

For large lists, render visible rows with egui's row virtualization facilities and use database pagination/keyset cursors. A starting page size of 50 records is reasonable to benchmark. Avoid creating temporary strings or querying SQLite from a widget's per-frame rendering path.

## 11. Six-theme system

Use one Theme data structure and one statically registered definition per theme. Each theme must supply: main background, primary/secondary/elevated surfaces, primary/secondary/muted text, border, accent, accent-hover, selected, success, warning, error, focus and disabled colors.

Required theme IDs:

1. Japanese Archive (default).
2. Ink Mono.
3. Warm Washi.
4. Iron Forge.
5. Midnight Indigo.
6. Moss Archive.

Japanese Archive's principal tokens are fixed:

| Token | Hex |
|---|---|
| Ink / background | #111416 |
| Iron / primary surface | #202528 |
| Ash / secondary surface and border family | #353B3C |
| Vermilion / accent | #B84636 |
| Washi / primary text | #D6CCB9 |

The other themes must provide complete token sets too; do not fill missing values with scattered widget constants. Store only the selected theme ID in settings and resolve it through the static registry at startup. Validate contrast and focus visibility during UI implementation.

## 12. Error handling

Use typed subsystem errors (database, storage, import, image, metadata and platform) and translate them at the application boundary into user-facing messages plus technical diagnostic context.

Recoverable conditions include missing storage, permission errors, unavailable network, provider rate limits, invalid previews, missing assets and interrupted imports. Critical startup failures include an unreadable/corrupt database or a failed schema migration that cannot be recovered safely.

Never silently discard errors. Do not expose raw SQL internals as ordinary UI copy. Preserve the catalog when storage is unavailable. Keep manually entered metadata when provider requests fail.

## 13. Performance and acceptance targets

The project targets:

| Scenario | Target |
|---|---:|
| Idle after startup | ≤65 MiB |
| Typical use | ≤90 MiB |
| Several active collections | ≤120 MiB |

These are not achieved measurements. The preferred primary RAM acceptance metric is Windows private working set, with total working set and private committed bytes also recorded separately. GPU/texture memory should be tracked separately where tooling permits.

Performance controls include:

- Lazy loading and paginated database summaries.
- No full-library load at startup.
- Streaming file hashing and copying.
- One bounded worker per initial subsystem.
- Bounded image decode and texture caches.
- No automatic filesystem scans or metadata refresh loops.
- No database query in per-frame widget rendering.
- Releasing preview handles when no longer needed.
- Blocking worker receives while idle.

The reproducible benchmark and measurement procedure is in [PERFORMANCE_PLAN.md](PERFORMANCE_PLAN.md).

## 14. Architecture trade-offs and risks

| Decision | Benefit | Trade-off / risk |
|---|---|---|
| Modular monolith | Simple deployment and ownership | Modules need disciplined boundaries |
| One SQLite worker | Predictable connection and transaction ownership | Requests serialize; profile before adding readers |
| Content-addressed assets | Deduplication and stable identity | Physical filenames are not human-friendly |
| Separate metadata and file store | Catalog survives storage-volume outage | Database/filesystem consistency needs journaling |
| Bounded native workers | Predictable thread and queue count | Queue saturation must be surfaced |
| Static theme registry | Easy and reliable theme switching | New themes require a code change |
| Optional provider worker | Offline core and provider isolation | API changes need provider-specific maintenance |

The highest-risk boundary is SQLite versus filesystem: they do not share an atomic transaction. The import journal, same-volume staging and deterministic content paths provide recovery, but do not create a cross-resource transaction.

## 15. Unresolved decisions and assumptions

**Recommended default:** Keep the SQLite database under the user's Windows application-data directory and put physical assets in a separately selected storage root. This lets SHIORI open and browse its catalog when an external asset drive is disconnected.

**Unresolved product decision:** Whether to support an optional portable mode that keeps the database and assets together in one user-selected folder. Do not let this block the default separate-root design.

Other deferred decisions:

- Exact supported image formats and decoder limits.
- Whether archive inspection is needed beyond opaque file storage in the first release.
- Which official metadata providers, if any, will be supported.
- Whether full-text search is justified after measuring ordinary indexed search.
- Storage relocation UX and recovery policy.

## 16. Implementation sequence

The implementation stages are deliberately small:

0. Repository/Cargo foundation and minimal glow window.
1. Domain IDs and initial SQLite schema/migrations.
2. Content-addressed storage and import journal.
3. Bounded worker and completion/cancellation infrastructure.
4. Theme system and three-zone application shell.
5. Game, collection and paginated library browsing.
6. Mod inspector, tags, sources and file actions.
7. Restricted image decoding and bounded thumbnail/texture cache.
8. Optional official metadata providers.
9. Reliability, backup/restore and Windows performance hardening.

The detailed stage files, dependencies and acceptance criteria are in [ROADMAP.md](ROADMAP.md).

## 17. Related design documents

- [Database schema](DATABASE_SCHEMA.md)
- [Storage design](STORAGE_DESIGN.md)
- [Performance plan](PERFORMANCE_PLAN.md)
- [Dependency audit](DEPENDENCY_AUDIT.md)
- [Implementation roadmap](ROADMAP.md)

---

**Audit conclusion:** The remote repository was empty at the time of inspection. This document establishes a proposed architecture for a new application; it does not claim existing code, dependencies, tests, successful builds or achieved performance.
