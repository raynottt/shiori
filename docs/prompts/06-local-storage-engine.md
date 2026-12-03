# Prompt 06 — Stage 06: Local Storage Engine

**Document type:** Implementation specification  
**Target repository:** raynottt/shiori  
**Roadmap stage:** 06 of 12  
**Implementation status:** Not authorized by this document's publication; execute only as a separate, explicitly tasked coding session after the preflight conditions below are met.

---

## 0. Execution contract

Implement Stage 06 — Local Storage Engine only, subject to this specification and the current repository state.

This prompt is an implementation contract. It is not evidence that Stage 06 is implemented, accepted, merged, or validated.

Before changing files:

1. Inspect the live repository, latest main commit, all relevant branches, and open/closed pull requests.
2. Confirm that Stage 05.1 has been merged to main. If it has not, do not start implementation against an outdated main snapshot. Report the blocker and stop before code changes.
3. Inspect the current Stage 06 PR and branch. At the time this prompt was authored, PR #4, “feat(storage): implement Stage 06 local storage engine”, was open and unmerged on branch **stage-06-local-storage-engine**, head **40a2c72649c09a7ab402625b6f5d1112286b9698**. This is a historical observation, not a substitute for a live check.
4. Determine whether the work is a continuation, remediation, review-driven correction, or genuinely fresh implementation. Do not create a duplicate implementation branch or overwrite existing work.
5. Record the exact starting main SHA, Stage 06 branch/PR SHA, working-tree status, and relevant CI state.
6. Do not invent interfaces, schema columns, migration versions, setting keys, worker APIs, or workflow names. Inspect the current source and justify each design decision that depends on repository state.
7. Do not report a command, test, build, inspection, or runtime check as successful unless its output is available and tied to the exact commit under review.

Do not merge a pull request. Do not commit directly to main. Do not mark Stage 06 complete before merge and all applicable acceptance evidence.

---

## 1. Context and stage boundaries

### 1.1 Product direction

SHIORI is a native, local-first desktop archive and library for video game modifications. It supports catalogue metadata, games, collections, mod metadata, source references, and management of reusable local mod files.

The product is an archive and organization tool. It is not a mod installer, game deployment system, or mechanism for modifying game directories.

The implementation environment and architectural constraints are:

- Rust 2024; the current project declares Rust 1.95 as its minimum version.
- Native desktop application using eframe and egui.
- Explicit glow renderer.
- SQLite through rusqlite.
- Windows 10/11 x64 with MSVC is the primary platform and required CI target.
- Core workflows remain local and usable offline.
- No mandatory account, cloud service, subscription, or telemetry.
- Long-running work, queues, buffers, and caches have explicit resource limits.

Do not introduce Electron, Tauri, WebView, React, a JavaScript runtime, wgpu, or egui-wgpu. Do not add an ORM, database server, plugin framework, or asynchronous runtime without a demonstrated requirement and a documented approval.

### 1.2 Stage 06 objective

Implement a storage subsystem that owns physical files in an explicitly selected local storage root and exposes a bounded, recoverable storage API for later application stages.

The subsystem must support:

- Explicit storage initialization and reconnect.
- Deterministic content-addressed objects.
- Streaming BLAKE3 hashing and copying.
- Deduplication.
- Durable import journaling and idempotent recovery.
- Safe association of assets with mods.
- Shared-reference-aware deletion.
- Physical-object verification.
- Recoverable storage-root relocation.
- Background execution with bounded resource use.
- Structured errors and testable failure boundaries.

Stage 06 produces storage infrastructure and its API. It does not deliver the user-facing application workflows that consume that API.

### 1.3 Non-goals

Do not implement:

- URL import or provider retrieval.
- Nexus Mods integration.
- Archive extraction or archive inspection unless separately authorized.
- Writes to game directories.
- Automatic installation, deployment, activation, or overwrite of game files.
- Main application UI or a new storage-management workspace.
- Cloud synchronization, accounts, telemetry, or remote storage.
- Stage 07 or later functionality.
- General-purpose backup products, a plugin system, or unrelated catalogue features.

Do not use the storage engine as a reason to refactor unrelated modules.

---

## 2. Preflight and existing interfaces

### 2.1 Required repository inspection

Start from the latest main after Stage 05.1 is merged. Inspect at least:

- Cargo.toml and Cargo.lock.
- docs/ROADMAP.md.
- docs/DATABASE_SCHEMA.md.
- docs/DATABASE_IMPLEMENTATION_REPORT.md.
- docs/DEPENDENCY_AUDIT.md.
- docs/STORAGE_DESIGN.md.
- docs/PERFORMANCE_PLAN.md.
- Every file under src/database/.
- Every released SQL migration.
- Application initialization, settings, and shutdown code.
- Existing tests and temporary-directory test helpers.
- Existing background execution, channel, cancellation, and task-lifecycle patterns.
- .github/workflows/ and all relevant workflow definitions.
- The full current state and diff of any Stage 06 branch or pull request.

At minimum, inspect the definitions and constraints of:

- stored_assets
- mod_assets
- import_jobs
- settings

Also identify the exact current definitions of typed IDs, models, repositories, transaction access, database errors, migration registration, and database-connection ownership.

Record what exists and what does not exist. Do not infer implementation from schema tables or design documents.

### 2.2 Stage 05 database baseline to verify

The Stage 05 source inspected for this specification has the following characteristics. Verify each against the merged main before relying on it:

- The migration registry is compiled into the application and uses SQLite PRAGMA user_version as its sole schema version tracker.
- Migration 0001 creates schema version 1. It is immutable after release.
- Database owns one rusqlite Connection. The connection is not exposed publicly, globally shared, pooled, or wrapped in a mutex.
- Database::open(path) opens and configures a file-backed database; Database::open_in_memory() is available for tests and ephemeral use.
- Database::migrate() is explicit; opening a database does not silently apply migrations.
- Repository values borrow the owned connection.
- File-backed connections use foreign keys, WAL, FULL synchronous mode, a bounded busy timeout, and verified diagnostics.
- Current typed IDs include GameId, CollectionId, ModId, AssetId, and TagId. IDs must be positive.
- UtcTimestamp stores UTC Unix milliseconds.
- DatabaseError is structured and retains underlying rusqlite errors where available.

The currently inspected Stage 05 snapshot exposes GameRepository, CollectionRepository, ModRepository, CollectionMembershipRepository, TagRepository, and SettingsRepository. It does not expose an AssetRepository or ImportJobRepository. The stored-assets and import-job tables are database foundations, not a working filesystem engine.

Do not recreate the database module, connection configuration, typed IDs, or migration mechanism.

### 2.3 Existing schema version 1: exact baseline to verify

The inspected migration is migrations/0001_initial_schema.sql. Its authority is the SQL file itself; verify the live merged version before coding.

**stored_assets** currently contains:

- id INTEGER PRIMARY KEY.
- hash_algorithm TEXT constrained to blake3.
- content_hash BLOB constrained to exactly 32 bytes.
- byte_size INTEGER constrained to be non-negative.
- relative_path TEXT, unique and non-empty.
- state TEXT constrained to staging, available, missing, quarantined, or pending_delete.
- created_at INTEGER.
- verified_at INTEGER, nullable.
- UNIQUE(hash_algorithm, content_hash).

**mod_assets** currently contains:

- mod_id referencing mods with ON DELETE CASCADE.
- asset_id referencing stored_assets with ON DELETE RESTRICT.
- role constrained to archive, patch, documentation, preview, or other.
- original_name, non-empty.
- added_at.
- Composite primary key (mod_id, asset_id, role).
- An index by asset_id and mod_id.

**import_jobs** currently contains:

- id TEXT PRIMARY KEY, non-empty.
- state constrained to queued, copying, hashed, staged, finalizing, committed, cancelled, failed, or needs_recovery.
- source_path, non-empty.
- staging_path, nullable.
- expected_hash, nullable and otherwise 32 bytes.
- byte_size, nullable and otherwise non-negative.
- resulting_asset_id referencing stored_assets with ON DELETE RESTRICT.
- error_code and bounded error_detail.
- created_at and updated_at.
- Indexes for state/updated time and resulting_asset_id.

**settings** currently contains:

- setting_key TEXT PRIMARY KEY, non-empty.
- value_json TEXT, non-null and limited to 65,536 bytes.
- updated_at INTEGER.

The inspected SettingsRepository exposes:

- get(key) -> Result<Option<Setting>, DatabaseError>.
- set(key, value_json) -> Result<Setting, DatabaseError>.
- remove(key) -> Result<bool, DatabaseError>.

The repository stores one setting per call. JSON interpretation and validation belong to the owning application component. Do not assume a storage setting key or serialized configuration type exists; search the live repository and define one stable key and format only if needed.

### 2.4 Migration and API rules

- Never edit an applied or released migration.
- Any required schema change must be a new forward migration registered through the existing migration mechanism.
- Migration numbering must be derived from the current merged registry, not guessed from this document.
- Preserve existing foreign-key constraints and transaction semantics.
- Any additional journal fields, such as target mod association or asset role, require a documented schema decision and a forward migration when they are not already present.
- Existing Stage 06 PR changes are not automatically part of main. Determine which migrations and interfaces are actually merged before reusing them.
- Do not copy an unmerged PR's schema assumptions into main without reviewing its diff and migration behavior.
- Keep typed database APIs consistent with existing naming and error conventions.

### 2.5 Baseline report

Before implementation, record:

- Latest main SHA and whether Stage 05.1 is merged.
- Latest Stage 06 branch SHA, PR number, PR state, and base/head.
- Whether the current work is a continuation, remediation, or fresh implementation.
- The exact files and commits already present in the Stage 06 branch.
- Current CI results and which SHA each run actually tested.
- Whether the working tree is clean.
- Existing schema version and migration inventory.
- Existing application settings and worker patterns.

If Stage 05.1 is not merged, stop before implementation. If Stage 06 PR #4 remains open, preserve its branch and history; work on it only as an explicit continuation or remediation. If it has merged, audit main and work only on any unmet acceptance criteria. If it closed without merging, inspect its closure reason and report whether its work is reusable. Create a new Stage 06 branch only when no active or reusable Stage 06 branch/PR exists.

---

## 3. Requirements

### 3.1 Storage-root configuration and lifecycle

The storage root is user-selected. Do not assume it is beside the executable, under the current working directory, or on the same volume as the application database.

The storage API must distinguish these states:

| State | Meaning | Required behavior |
|---|---|---|
| Uninitialized | No valid root has been selected and initialized | Storage operations requiring a root fail with a typed state/error |
| Available | Configured root is present and passes validation | Operations may proceed subject to recovery status |
| Unavailable | A previously configured root cannot currently be accessed | Preserve catalogue metadata; do not choose another root |
| Invalid configuration | Persisted configuration is malformed, unsafe, or points to an invalid root | Do not silently repair or redirect it |
| Recovery required | A journal or managed layout indicates an interrupted or inconsistent operation | Restrict conflicting operations until recovery reaches a safe state |

Requirements:

- Initialization is explicit and validates the selected directory before activating it.
- Persist configuration using the existing settings infrastructure.
- Define and document one versioned configuration representation.
- Validate that the selected root is a usable directory with required permissions and supported filesystem behavior.
- Handle missing removable/network volumes without deleting catalogue rows or silently falling back.
- Reconnect/restore must be an explicit operation. Revalidate the root and every object required by the chosen restore policy before marking storage available.
- Never initialize a different directory merely because the configured path is missing.
- Do not require administrator privileges for ordinary operations.
- Define explicit shutdown and restart responsibilities, including worker drain and journal persistence.
- Keep database location and storage root independently configurable unless the repository already establishes a different supported policy.

### 3.2 Managed directory layout

Use a deterministic, versioned layout. The following is the required baseline unless a concrete filesystem constraint justifies a documented alternative:

~~~text
<storage-root>/
    .shiori/
        objects/
            blake3/
                <first-two-lowercase-hex>/
                    <64-lowercase-hex-digest>
        staging/
        trash/
        quarantine/
        metadata/
~~~

Define the ownership marker and metadata format that distinguish a SHIORI-managed root from an unrelated directory. Do not overwrite a non-empty unrelated directory or silently adopt files it contains.

Requirements:

- Object paths are derived only from a validated BLAKE3 digest.
- The object path contains no user-supplied filename, extension, mod name, or other user-controlled component.
- Persisted relative paths are generated internally and validated before resolution.
- Staging and final object directories must be on the same volume when the selected publication primitive requires it.
- Temporary names are unique and created without overwriting existing entries.
- Unknown files are preserved and reported. They are not recursively removed.
- All create, read, move, rename, quarantine, and delete operations are confined to validated managed paths.
- Never perform broad recursive deletion of the storage root or an unclassified directory.

### 3.3 Content identity and streaming BLAKE3

BLAKE3 is the content identity algorithm. Audit the resolved dependency graph before adding it; use a version compatible with the declared Rust MSRV and Windows x64/MSVC.

Requirements:

- Hash incrementally while copying.
- Use a fixed-size I/O buffer no larger than 1 MiB. Make its size an explicit constant and justify the chosen value.
- Never allocate a buffer proportional to file size or read a complete file into memory for hashing or import.
- Record byte count using checked arithmetic and reject values that cannot be represented by the database's signed INTEGER size.
- Store the raw 32-byte digest in the existing hash column and use a deterministic lowercase 64-character hexadecimal representation in generated paths.
- Content identity must not depend on source filename, extension, directory, timestamps, or mod association.
- Record the exact byte size.
- Before reusing an existing object for deduplication, verify that it is readable and that both its length and BLAKE3 digest match the expected content.
- Define and test the behavior for zero-byte files.
- Test large files without whole-file allocation.
- Detect observable source mutation during copy. At minimum compare relevant source metadata before and after streaming and ensure the digest/size describe exactly the bytes copied. Document that metadata checks cannot prove the source was never modified and restored during the operation.
- The digest of the completed staging bytes is the identity authority.

### 3.4 Import lifecycle and durable journal

Use the existing import_jobs journal and its current state constraints. Inspect current schema and branch changes before implementing. Do not invent state names or assume new columns exist.

The lifecycle must cover:

1. Validate storage state, source file, destination metadata, and target mod association.
2. Create a unique import operation ID and durable journal row.
3. Allocate a unique staging file under the managed staging directory.
4. Persist the copying state and staging identity.
5. Stream source bytes to staging while incrementally hashing and counting bytes.
6. Check cancellation between bounded I/O chunks.
7. Flush and finalize the staging file; call the platform-appropriate durable sync operation and close the handle before publication.
8. Persist the computed digest, byte size, and completed staging state.
9. Resolve deduplication and publication races.
10. Persist intent before publishing a new final object.
11. Publish without overwriting an existing object.
12. In a database transaction, insert or reuse stored asset metadata, add the target mod relationship when requested, and mark the job committed.
13. Clean up only the staging file owned by the completed job.
14. Return a typed result containing the resulting asset identity and operation information.

Filesystem operations and SQLite transactions are not one atomic transaction. Document each durable boundary and the recovery action for every interruption window. Never describe a filesystem rename/link and database commit as a single atomic commit.

The implementation must make recovery idempotent: running recovery repeatedly must not duplicate assets or relationships, delete valid objects, or corrupt committed jobs.

### 3.5 Crash windows and recovery matrix

Document and implement a recovery matrix covering at least these states:

| Interruption point | Possible durable state | Recovery action |
|---|---|---|
| After job creation, before staging allocation | Job exists; no staging file | Resume allocation or mark safely failed/cancelled |
| After staging allocation, before copy | Empty or partial staging file | Verify ownership and job state; resume only if protocol supports it, otherwise clean only that job's file |
| During streaming copy | Partial staging file; copying job | Do not publish; resume or clean by explicit deterministic policy |
| After staging sync, before hash journal commit | Complete staging may exist; journal lacks final digest | Rehash staging, validate, and advance or report recovery |
| After digest journal commit, before finalization intent | Staging and digest are recorded | Revalidate staging and advance safely |
| After finalization intent, before publication | Job is finalizing; final object absent | Verify staging and retry publication |
| After publication, before database metadata commit | Final object exists; job is finalizing | Verify the final object and idempotently complete metadata transaction |
| During asset/relationship transaction | Transaction either committed or rolled back | Query authoritative database state and retry idempotently |
| After database commit, before staging cleanup | Asset and relationship committed; staging may remain | Preserve final object; clean only the job-owned redundant staging file |
| During cleanup | Final state may be committed; temporary entry may remain | Retry bounded cleanup without changing valid committed metadata |

A missing final object and missing staging file must never be represented as a successful import. Record recovery-required state and preserve all catalogue information needed for diagnosis.

### 3.6 Atomic publication and deduplication

Publication must never expose a partial final object and must never overwrite an existing object.

Requirements:

- Create and fully sync staging before publication.
- Publish from staging to the deterministic final path using a no-overwrite primitive.
- Prefer a same-volume operation with well-defined Windows semantics.
- Inspect and justify the selected primitive. If using hard links, document same-volume requirements, filesystem support, cleanup behavior, and failure modes. If using rename, prove that the chosen API does not replace an existing destination on supported Windows systems. Do not assume cross-volume rename is atomic.
- If the destination already exists, do not overwrite it. Stream-verify its length and digest before reuse.
- Treat a mismatching existing object as corruption or a collision. Quarantine/report it; never silently replace it.
- Do not mark an asset available until the final object is verified and the metadata transaction commits.
- Do not delete a final object solely because the importing job failed.
- Do not remove an object with existing references.
- Define a deterministic race strategy for two or more jobs that produce the same digest.

Use the database uniqueness constraint on (hash_algorithm, content_hash) as a final metadata guard. Use an explicit transaction strategy, including BEGIN IMMEDIATE where justified, to make metadata transitions race-safe. Filesystem publication also requires coordination: use a per-digest lock, a serialized coordinator, or another justified strategy. Document the scope of that coordination and its behavior if more than one SHIORI process can access the same root.

### 3.7 Shared references and safe deletion

Physical objects can be shared by multiple mods. The database relationship table is authoritative.

Requirements:

- Treat mod_assets as the authoritative mod-to-asset relationship.
- Do not model file ownership as belonging to one mod or collection.
- Removing one relationship must not remove an object still referenced elsewhere.
- Derive reference checks from the database inside the same transaction that changes deletion state. Never trust reference counts supplied by callers or cached UI state.
- Include import-job references and other actual foreign-key relationships in the deletion decision.
- Prevent cleanup while an import, verification, relocation, or other operation holds an active claim on the object.
- Preserve the existing foreign-key restrictions.
- Use the pending_delete state and a managed trash/quarantine workflow where compatible with the actual schema.
- Move the object to a unique managed trash location before any permanent deletion.
- Make the move and database finalization recoverable.
- Permanent deletion must target only a validated managed file that is still unreferenced and eligible for deletion. Do not recursively delete parent directories.
- Do not automatically purge old roots or trash as an incidental cleanup step. Retain them unless a separately specified, explicit purge policy is approved.

Define behavior for missing, unreadable, and corrupted objects. Do not remove catalogue metadata simply because the storage volume is unavailable.

### 3.8 Verification

Provide streaming verification for:

- Root availability and managed-layout validity.
- Object existence and file type.
- Recorded byte size.
- BLAKE3 digest.
- Readability.
- Database state versus physical state.

Return structured outcomes that distinguish at least:

- Valid.
- Missing.
- Size mismatch.
- Hash mismatch.
- Unreadable.
- Storage unavailable.
- Invalid managed path or unexpected file type, where applicable.

A quick existence/size check may be separate from a full hash verification, but the result type must state which level was performed. Do not report a size-only check as cryptographic verification.

Verification must not overwrite, repair, move, or delete a corrupted object automatically. Quarantine is a separate explicit, journaled operation with a recoverable path and audit record.

Update verified_at and asset state only through an explicit transaction after verification results are known. Do not convert missing or corrupt content into an available state.

### 3.9 Storage-root relocation

Relocation is a journaled migration, not a settings-string update and not an atomic move.

Requirements:

1. Validate the destination root and ownership marker.
2. Reject unsafe destinations and preserve unrelated files.
3. Estimate required free space where practical; report uncertainty and do not promise a capacity guarantee.
4. Coordinate with active imports and deletion operations. Drain or block conflicting operations using an explicit state policy.
5. Copy objects to the destination while preserving deterministic relative paths.
6. Use bounded streaming I/O and verify each copied object's byte size and BLAKE3 digest.
7. Persist relocation progress and durable intent using a documented journal design.
8. Keep the original root active until every required object and destination metadata item has been copied and verified.
9. Activate the destination only through one explicit, recoverable configuration update.
10. Do not delete the source root as part of activation or implicit cleanup.
11. Retain the old root until a separately authorized removal/purge operation.
12. Support retry and recovery after process termination both before and after activation.

Do not assume a cross-volume move is atomic. A partially copied destination must never become the active root. A destination containing unrelated files must not be cleared or recursively overwritten. Define behavior when the destination already contains a valid object with the expected digest, a corrupt object, or a non-managed file at a required path.

Before activation, recovery must leave the source root authoritative. After activation, recovery must leave the destination authoritative while retaining the source as a recoverable previous root.

### 3.10 Filesystem security

Defend against:

- Parent traversal and dot segments.
- Absolute paths and rooted paths.
- Drive-letter paths.
- UNC paths and device paths.
- Symlinks.
- Windows junctions and reparse points.
- Unexpected files and directories inside managed locations.
- File/directory type mismatches.
- Malformed digest strings and invalid digest byte lengths.
- Case-insensitive path behavior on Windows.
- Filesystem replacement and path races.
- Reparse-point changes between validation and use.
- Source paths that disappear or change during copy.
- Destination paths that resolve outside the intended root.

Requirements:

- Never derive an object path from untrusted strings.
- Do not rely solely on string-prefix containment tests.
- Validate every persisted relative path before joining it to a root.
- Use filesystem metadata APIs that do not blindly follow a link when inspecting managed entries.
- Where feasible, hold handles to validated directories/files and operate relative to those handles. If the safe Rust APIs do not provide the required guarantee, document the remaining race and justify any platform-specific API.
- Explain time-of-check/time-of-use limitations of the chosen Windows APIs. Do not claim hostile concurrent path replacement is fully prevented unless the implementation actually provides that guarantee.
- Use unsafe code only when necessary; isolate it in a small platform-specific module, document the safety argument, and test the boundary.
- Reject unexpected reparse points in managed object, staging, trash, quarantine, and metadata paths unless a documented design explicitly supports them.
- Preserve unknown files rather than attempting cleanup by pattern or recursive traversal.

### 3.11 Background execution and resource limits

File copying, hashing, recovery, relocation, verification, directory enumeration, and cleanup must never run on the egui render/update thread.

Inspect the actual application execution model before selecting an implementation. The Stage 05 database owns one SQLite connection and exposes borrowed repository views; do not introduce an unnecessary shared connection mutex or make the connection globally accessible.

Requirements:

- Use a bounded worker count.
- Use a bounded command queue.
- Use a bounded progress/result queue or a coalescing mechanism with a documented maximum.
- Use fixed-size I/O buffers.
- Never spawn an unbounded task/thread per file or progress event.
- Define cancellation points and the exact point after which cancellation becomes “finish or recover” rather than rollback.
- Coalesce progress notifications by byte threshold or time policy; do not send one UI event per I/O buffer.
- Keep file handles and worker-owned buffers inside the worker layer.
- Define predictable shutdown: stop accepting work, persist or preserve journal state, drain or cancel at safe boundaries, close owned handles, and join workers within a documented policy.
- Do not use continuous UI polling or repaint loops to wait for operations.
- Do not hold a SQLite lock or long transaction while streaming a large file.
- Respect the one-connection ownership model. A single worker owning the Database may be appropriate, but inspect current application lifecycle and justify the chosen design rather than assuming a specific worker API.
- Report queue saturation explicitly and apply back-pressure instead of silently dropping commands.

### 3.12 Structured error model

Use typed errors with meaningful categories, retaining source errors and operation context. Do not convert failures to strings at the storage boundary or silently discard cleanup failures.

Cover at least:

- Storage uninitialized.
- Storage unavailable.
- Invalid storage root/configuration.
- Permission denied.
- Unsupported filesystem operation.
- Source missing.
- Source is not a regular file.
- Source changed during copy.
- Read failure.
- Write failure.
- Flush or durable-sync failure.
- Insufficient disk space.
- Invalid or malformed digest.
- Object missing.
- Object corruption.
- Size mismatch.
- Hash mismatch.
- Publication conflict.
- Duplicate race/conflict.
- Active-reference conflict.
- Active-operation conflict.
- Database failure, preserving DatabaseError as a source.
- Invalid state transition.
- Cancellation.
- Recovery failure.
- Relocation failure.
- Unsafe path/reparse-point detection.
- Worker queue full or worker unavailable.
- Shutdown interruption.

Distinguish retryable, terminal, and recovery-required outcomes where that affects caller behavior. Include the operation/job identifier in diagnostic context without exposing sensitive absolute paths in user-facing messages unnecessarily.

### 3.13 Dependency policy

Before adding dependencies:

1. Inspect Cargo.toml and Cargo.lock.
2. Inspect the actual active feature graph.
3. Verify the proposed crate's MSRV, Windows x64/MSVC compatibility, license, feature defaults, and transitive dependencies.
4. Prefer BLAKE3 for content identity.
5. Do not add an async runtime merely to run filesystem operations on background threads.
6. Keep eframe on explicit glow and ensure wgpu/egui-wgpu do not enter the active feature graph.
7. Update Cargo.lock intentionally and document the reason for every new direct dependency.
8. Update docs/DEPENDENCY_AUDIT.md with exact versions and evidence.

All CI commands that resolve or consume dependencies must use --locked.

---

## 4. Invariants

The implementation must enforce and test the following invariants. A comment or API placeholder is not enforcement.

### 4.1 Identity and path invariants

- One BLAKE3 digest and byte size describe the exact bytes stored in each object.
- One canonical object path is deterministically derived from the digest within a root.
- A source filename never determines object identity.
- User-controlled strings never become object path components.
- No partial staging file is visible as a canonical object.
- Existing canonical objects are never blindly overwritten.
- All generated paths remain inside the validated managed root under the documented threat model.

### 4.2 Database invariants

- Database uniqueness prevents duplicate metadata rows for the same hash identity.
- mod_assets remains authoritative for mod associations.
- Stored asset foreign-key restrictions remain effective.
- Journal states correspond to documented durable side effects.
- No object is physically deleted while any live relationship or active operation requires it.
- Database transactions protect multi-row metadata transitions; no claim is made that they make filesystem changes atomic.
- Migrations are forward-only and preserve existing user data.

### 4.3 Durability and recovery invariants

- A committed asset never points to an unverified partial object.
- A published object with incomplete metadata can be discovered and completed or reported by recovery.
- Repeating recovery is safe.
- A failed import does not delete an object needed by another job or asset row.
- A missing storage root never triggers catalogue deletion or silent fallback.
- Relocation never activates an unverified destination.
- The old root remains intact until explicit removal.
- Cleanup never exceeds the operation's exact managed-file ownership.

### 4.4 Resource invariants

- Buffer memory is bounded independently of file size.
- Worker count and all queues have finite documented capacity.
- UI rendering does not perform storage filesystem work.
- Cancellation and shutdown do not discard durable journal state.
- Progress reporting cannot grow memory without bound.

---

## 5. Algorithms and operation lifecycles

### 5.1 Import algorithm

Document the exact database and filesystem operations in order, including transaction boundaries. A conforming implementation should have this logical shape, adapted to the actual APIs:

1. Confirm storage is available and not recovery-blocked.
2. Validate source type/readability and validate target mod/role metadata.
3. Create the import job using a unique operation ID.
4. Create a unique staging file with create-new semantics.
5. Persist the copying state and generated staging relative path.
6. Stream source to staging in bounded chunks; update incremental BLAKE3 and checked byte count.
7. Check cancellation at each bounded chunk boundary.
8. Verify observable source metadata did not change; document the limitation.
9. Flush and sync staging; close the writer.
10. Persist digest and byte size and advance the journal.
11. Resolve any existing digest metadata and canonical object path.
12. If a valid object already exists, reuse it and treat staging as redundant job-owned data.
13. Otherwise persist finalization intent and publish the staging content without overwriting.
14. Verify the final object if publication semantics do not already prove identity.
15. In a short SQLite transaction, insert/find the stored asset, add the intended mod_assets relationship, and mark the job committed.
16. Remove the redundant staging entry only after the committed database state is confirmed.
17. Return the typed outcome.

No step may hold a long SQLite write transaction across the copy/hash stream.

### 5.2 Deduplication algorithm

Define the ordering and lock scope for concurrent identical imports:

- Compute digest and size from completed staging bytes.
- Derive the final path from the validated digest.
- Serialize competing publication for the same digest or use an equivalent atomic no-overwrite primitive.
- If the canonical object exists, open and verify it; size equality alone is insufficient.
- If verified, reuse its metadata row and insert only the missing relationship.
- If the database row exists but the file is missing or corrupt, return a recovery/corruption result. Do not mark it available or silently recreate it without a documented recovery transition.
- If a final file exists but the metadata row is missing, use journal ownership and verification to finish or report the interrupted publication.
- If a mismatching object occupies the expected digest path, quarantine/report it. Do not overwrite.
- Rely on the unique database constraint as a final race guard, not as the only filesystem synchronization.

### 5.3 Recovery algorithm

Recovery must inspect nonterminal journal rows and the exact paths owned by those rows. Do not recursively scan the entire storage root at every launch.

For each row:

1. Validate row state, operation ID, generated relative paths, and storage-root identity.
2. Inspect only the expected staging/final entries using the documented no-follow/reparse-point policy.
3. Stream-verify any object that may be adopted.
4. Compare journal hash/size, existing database asset metadata, relationships, and physical file state.
5. Advance only through allowed state transitions.
6. Preserve ambiguous or conflicting objects and mark/report recovery required.
7. Clean only entries proven to be owned by the journal operation.
8. Commit each metadata transition in a bounded transaction.
9. Emit a structured recovery result per operation.

Run recovery twice in tests and prove the second run causes no additional row creation, object replacement, or destructive action.

### 5.4 Reference-aware deletion algorithm

Before deleting a relationship or object:

1. Query all real references and active jobs from the database.
2. Begin an appropriate transaction and re-check the decision under the transaction's consistency boundary.
3. Remove only the requested mod_assets relationship when that is the requested action.
4. Leave the physical object intact if any reference or active operation remains.
5. If no reference remains, transition the asset to a pending-delete state and persist the deletion operation intent.
6. Move only the generated canonical object into its unique managed trash location using a recoverable operation.
7. Finalize the database state transactionally.
8. Retain trash unless a separate explicit purge operation is authorized.
9. On any failure, preserve journal and object state for retry/recovery.

A missing object is a verification/recovery result, not permission to erase its metadata. A corrupt object is not permission to overwrite it.

### 5.5 Verification algorithm

For each candidate object:

- Validate storage availability and managed path.
- Open without following unexpected links/reparse points under the documented policy.
- Check file type and readability.
- Read in the fixed buffer size and count bytes.
- Compare length with recorded byte_size.
- Compute BLAKE3 and compare all 32 bytes with content_hash.
- Return a typed result with the verification level and relevant asset ID.
- Update verified_at/state only after the result is committed safely.

Do not automatically repair or delete a failed object.

### 5.6 Relocation algorithm

Relocation must have a durable journal and explicit activation boundary.

Before activation:

- Keep the old root authoritative.
- Validate destination ownership and free space where practical.
- Prevent conflicting import/deletion work.
- Copy each required object to the corresponding generated destination path.
- Verify destination contents by streaming hash and size.
- Preserve unrelated destination entries.
- Persist progress and retry state.

Activation:

- Verify all required objects and managed metadata.
- Commit the new configured root through the existing settings infrastructure and any required relocation state in one explicit database transaction.
- Record which root is active and which is retained for rollback/recovery.
- Do not delete or clear the original root.

After activation:

- The destination is authoritative.
- The original root remains retained and reportable.
- Recovery can resume post-activation bookkeeping without reactivating an incomplete destination.
- Any later source-root removal is a separate explicit operation with its own reference and path checks.

Document the exact interruption behavior at each step.

---

## 6. Failure handling

### 6.1 Failure policy

Every filesystem and database operation must have an explicit failure outcome.

- Preserve source files; imports are copies, not destructive moves.
- Preserve existing final objects on publication conflicts.
- Preserve unrelated files and directories.
- Persist enough journal state to recover after a process crash.
- Never ignore flush, sync, close, rename/link, database commit, or cleanup failures.
- Do not convert a partially completed operation into success because its last cleanup step failed.
- Distinguish an operation that failed before publication from one that published an object but did not commit metadata.
- Do not delete a final object merely because an import or database operation failed.
- Report storage-unavailable state without cascading deletion.
- Keep retry behavior deterministic and bounded.

### 6.2 Cancellation policy

Define and test cancellation boundaries:

- Before job creation: no persistent side effects.
- During copy: stop at a chunk boundary; persist a terminal or recoverable journal state and clean only known job-owned staging data.
- After staging is durable but before finalization: cancellation may remove staging only after journal state and ownership checks make that cleanup safe.
- After finalization/publication begins: complete the operation or leave a recovery-required state. Do not attempt an unsafe rollback of a published object.
- After database commit: the operation is committed; cancellation cannot undo it.

The API must distinguish user cancellation from operational failure.

### 6.3 Startup and shutdown failures

A missing or unavailable storage root must not prevent the catalogue database from opening unless the current application architecture explicitly requires it and documents why.

On startup, expose storage state and process required journal recovery before accepting operations that conflict with pending work.

On shutdown, stop accepting commands, persist current operation boundaries, release handles, and join workers under the documented lifecycle. If forced termination remains possible, recovery must handle it.

---

## 7. Testing

Use isolated temporary storage roots and isolated temporary SQLite databases. Do not use real user directories or game directories.

Use deterministic synchronization primitives such as barriers, channels, and test hooks. Do not coordinate race tests with arbitrary sleeps.

Provide test-only failure injection at critical durable boundaries. Failure injection must not be exposed in production APIs.

### 7.1 Import tests

- Empty file produces a valid zero-byte object with the correct BLAKE3 digest.
- Small file imports and verifies.
- Large file imports with bounded memory and fixed-size buffers.
- Identical contents under different source paths deduplicate.
- Different contents with the same source filename remain distinct.
- Source file remains unchanged after a successful import.
- Source disappears before opening.
- Source disappears during copy.
- Source changes observably during copy.
- Read failure.
- Staging write failure.
- Flush/sync failure.
- Insufficient disk space or equivalent injected write failure.
- Cancellation at multiple copy boundaries.

### 7.2 Deduplication and concurrency tests

- Two simultaneous imports of identical bytes.
- Multiple simultaneous imports of different bytes.
- Existing valid canonical object is reused.
- Existing corrupt canonical object is not overwritten.
- Existing object with wrong size is rejected/quarantined/reported according to policy.
- Two jobs racing to publish the same digest converge on one canonical object and one metadata row.
- Unique-constraint conflict is handled without losing the valid object or relationship.
- Publication primitive failure is surfaced and recoverable.

### 7.3 Reference and deletion tests

- One asset referenced by several mods.
- Removing one relationship preserves the shared object.
- Removing the last relationship enters the documented pending-delete/trash flow.
- Attempted cleanup while another reference exists is rejected.
- Attempted cleanup while an import or verification operation holds an active claim is rejected or deferred.
- Foreign-key restrictions remain effective.
- Missing and corrupt physical objects do not cause relationship deletion.

### 7.4 Recovery and failure-injection tests

Inject a failure after every durable transition in the import lifecycle, including:

- Job creation.
- Staging allocation.
- Copying state.
- First and intermediate copy chunks.
- Staging flush/sync.
- Hash/size journal update.
- Finalization intent.
- Object publication.
- Asset row insertion.
- Relationship insertion.
- Job completion.
- Staging cleanup.

For each point:

- Terminate or inject failure.
- Reopen the database and storage engine.
- Run recovery.
- Assert exact resulting journal state, rows, relationships, and files.
- Run recovery again and assert no additional changes.

Also test:

- Final object exists but asset metadata is incomplete.
- Asset metadata exists but relationship/journal completion is incomplete.
- Database transaction rolls back after object publication.
- Staging file remains after committed import.
- Neither staging nor final object exists.
- Recovery encounters malformed paths or a mismatching final object.

### 7.5 Verification tests

- Valid object.
- Missing object.
- Size mismatch.
- Hash mismatch.
- Unreadable object.
- Storage unavailable.
- Unexpected file type/reparse point.
- Verification does not modify or delete a corrupt object.

### 7.6 Relocation tests

- Empty destination.
- Destination already containing a valid matching object.
- Destination containing a corrupt object at a required path.
- Destination with unrelated files and directories.
- Cross-volume copy where supported by the test environment.
- Failure during copy.
- Failure during verification.
- Interrupted relocation before activation.
- Interrupted activation transaction.
- Interrupted relocation after activation.
- Retry and recovery before and after activation.
- Old root remains intact and referenced until explicit removal.

### 7.7 Security tests

- Parent traversal.
- Absolute path.
- Drive-letter path.
- UNC/device path.
- Malformed digest and wrong digest length.
- Symlink in every relevant managed directory.
- Windows junction/reparse-point cases.
- Unexpected nested directories.
- File/directory type mismatch.
- Attempted path escape outside managed root.
- Path case variation.
- Replacement/race attempts at the documented boundaries.

Skip a platform-specific test only when the environment demonstrably cannot provide the required filesystem feature. Record the exact limitation and do not convert a skipped test into a pass.

### 7.8 Worker lifecycle tests

- Command queue capacity and back-pressure.
- Progress queue capacity/coalescing.
- Queue saturation returns an explicit result.
- Cancellation before and after finalization boundary.
- Shutdown with queued work.
- Shutdown during copy.
- Shutdown during publication/finalization.
- Worker panic/failure propagation.
- Database connection ownership remains valid.
- UI-thread tests or instrumentation demonstrate no blocking filesystem work in rendering/update.
- No unbounded spawning or polling loop.

---

## 8. Validation and evidence

### 8.1 Required automated validation

Run the repository's current required commands after implementation. At minimum, where supported by the live workflow:

~~~powershell
cargo fmt --all -- --check
git diff --check
cargo check --all-targets --locked
cargo test --all-targets --locked
cargo build --release --locked
cargo tree -e features --locked
~~~

Also run the exact declared MSRV toolchain, currently Rust 1.95.0, for locked all-target compile, tests, and optimized release build. For the currently declared version, the explicit commands are:

~~~powershell
cargo +1.95.0 --version
rustc +1.95.0 --version --verbose
cargo +1.95.0 check --all-targets --locked
cargo +1.95.0 test --all-targets --locked
cargo +1.95.0 build --release --locked
~~~

If the repository's declared MSRV changes before implementation, replace these version-qualified commands with the exact declared toolchain and record both the compiler and Cargo versions.

Use the exact workflow and commands found in the current repository. Do not invent a workflow name or claim a command passed merely because it exists in a document.

### 8.2 Commit-specific CI evidence

For every validation run, record:

- Workflow URL and run ID.
- Run event and branch.
- Exact event head SHA.
- Exact commit actually checked out by every job.
- Toolchain/compiler/Cargo versions.
- Job names and conclusions.
- Test counts and failure/skip counts.
- Dependency feature-graph result.
- Any check not executed.

Configure checkout to use the immutable event commit, not a moving branch name. For pull requests use the PR head SHA; for push/manual events use the event SHA. Verify the resulting checkout in logs by recording the actual git commit SHA.

A successful run on an earlier commit does not validate a later commit. If the run metadata and actual checked-out SHA differ, report that mismatch and do not attribute the run to an unverified commit.

### 8.3 Evidence limits

Do not claim:

- Manual GUI launch or visual review unless performed.
- Installer or packaged-app behavior unless tested.
- Cross-volume atomicity.
- Performance or memory budgets without measurements.
- Hostile filesystem-race immunity beyond the guarantees of the chosen APIs.
- Automatic recovery of states not covered by tests.
- Successful operation on unsupported filesystems.

Separate implemented, automated-tested, manually inspected, measured, and unverified behavior.

---

## 9. Scope boundaries and change management

### 9.1 Permitted changes

Changes should be limited to:

- Storage domain and infrastructure modules required for Stage 06.
- Minimal database models/repositories and forward migrations required for storage.
- Application initialization/worker wiring required to expose the storage API without adding a UI.
- Storage-specific tests and integration tests.
- Storage architecture and implementation documentation.
- Cargo.toml/Cargo.lock changes required by justified dependencies.
- CI changes required to validate the Stage 06 implementation.

### 9.2 Prohibited changes

Do not:

- Modify main directly.
- Merge any PR.
- Modify or rewrite migration 0001.
- Change existing catalogue semantics without a documented Stage 06 requirement.
- Add user-facing application screens or later-stage workflows.
- Add URL/provider/network integration.
- Extract or install archives.
- Touch game directories.
- Add a cloud/account/telemetry dependency.
- Perform unrelated formatting or refactoring outside the repository's blocking formatter requirement.
- Weaken or remove tests to obtain a passing CI result.

### 9.3 Git and pull-request workflow

1. After Stage 05.1 is merged, fetch current main and record its exact SHA.
2. Confirm the working tree is clean.
3. Inspect the live Stage 06 PR/branch before creating or updating anything.
4. Continue the existing Stage 06 branch when the active PR is the correct workstream and continuation is authorized.
5. If remediation is required, preserve history and use focused commits on the existing branch unless repository review conventions require a separate remediation branch.
6. Create a new Stage 06 branch only when no suitable active/reusable Stage 06 work exists.
7. Use logical commits with scoped messages.
8. Keep the pull request focused on Stage 06.
9. Target main.
10. Run all required CI against the exact latest PR head.
11. Open/update the pull request and report its exact branch/head/URL.
12. Do not merge it.

Do not create a duplicate PR merely because the original Stage 06 branch was created before Stage 05.1 merged. Inspect whether the PR can be rebased or continued safely and explain the decision.

---

## 10. Definition of done

Every applicable item must be completed and supported by code or test evidence. A placeholder type or method does not satisfy an item.

- [ ] Stage 05.1 is merged and implementation starts from the exact current main SHA.
- [ ] Existing Stage 06 PR/branch state is inspected and the work is correctly classified as continuation, remediation, or fresh implementation.
- [ ] Existing Stage 05 database layer is reused; no duplicate database layer is introduced.
- [ ] Existing migration files remain unchanged.
- [ ] Any schema extension uses a valid forward migration.
- [ ] Storage-root configuration is explicit, persisted, validated, and reconnectable.
- [ ] Uninitialized, available, unavailable, invalid-configuration, and recovery-required states are distinguishable.
- [ ] Deterministic managed directory layout and ownership marker are implemented and documented.
- [ ] Object paths derive only from validated BLAKE3 digests.
- [ ] Streaming BLAKE3 copy uses a fixed bounded buffer.
- [ ] Source mutation and byte-count behavior are documented and tested.
- [ ] Deduplication validates existing objects before reuse.
- [ ] Concurrent identical imports cannot publish conflicting objects or duplicate metadata.
- [ ] Import journaling covers durable operation boundaries.
- [ ] Filesystem and SQLite non-atomicity is handled through explicit recovery.
- [ ] Recovery is idempotent and failure-injection tested.
- [ ] Shared references are protected using database-authoritative relationships.
- [ ] Safe deletion uses recoverable managed trash/quarantine and narrow path scope.
- [ ] Verification distinguishes valid, missing, size mismatch, hash mismatch, unreadable, and unavailable.
- [ ] Verification never silently overwrites or deletes corrupt objects.
- [ ] Relocation is journaled, verified, explicitly activated, and recoverable across volumes.
- [ ] Previous roots are retained; no implicit permanent deletion occurs.
- [ ] Traversal, symlink, junction, reparse-point, path-race, and path-containment cases are addressed and tested.
- [ ] Long-running I/O never runs on the egui render/update thread.
- [ ] Worker count, command queue, progress queue, buffers, cancellation, and shutdown are bounded and documented.
- [ ] Errors are typed and preserve meaningful source/context.
- [ ] Failure-injection tests cover all critical durability boundaries.
- [ ] Tests use isolated roots/databases and deterministic synchronization.
- [ ] Dependency additions are justified, MSRV-compatible, and reflected in Cargo.lock and the audit.
- [ ] Storage architecture and protocol documentation is complete.
- [ ] docs/STORAGE_IMPLEMENTATION_REPORT.md exists and separates implementation, tests, inspection, and unverified behavior.
- [ ] Locked Windows x64/MSVC stable CI passes on the exact PR head.
- [ ] Locked Windows x64/MSVC Rust 1.95.0 MSRV CI passes on the exact PR head.
- [ ] Active dependency graph retains glow and excludes wgpu/egui-wgpu.
- [ ] The pull request is focused, reviewable, targets main, and remains unmerged.

If an item is not applicable, explain why with repository evidence. Do not silently omit it.

---

## 11. Required final report

Return a factual implementation report with these headings.

### A. Starting state

- Starting main SHA.
- Stage 05.1 merge commit and PR state.
- Stage 06 PR/branch state and SHA.
- Whether this was a continuation, remediation, or fresh implementation.
- Working-tree state.

### B. Repository and database integration

- Existing migration/version mechanism.
- Actual stored_assets, mod_assets, import_jobs, and settings definitions used.
- Reused typed IDs, models, repositories, transaction, and error APIs.
- New forward migrations, if any.
- Exact worker/connection ownership decision and rationale.

### C. Storage behavior

- Root configuration and lifecycle.
- Managed directory layout and ownership marker.
- Import/journal state machine.
- Streaming hash, buffer size, and deduplication.
- Publication primitive and Windows filesystem assumptions.
- Recovery protocol and tested crash windows.
- Shared-reference/deletion behavior.
- Verification outcomes.
- Relocation protocol and activation boundary.
- Path security and TOCTOU limitations.
- Worker limits, cancellation, and shutdown.

### D. Files changed

List each changed file and its purpose. Identify any unrelated file that changed and justify it, or revert it.

### E. Tests and validation

- Exact commands.
- Stable and MSRV compiler/Cargo versions.
- Unit, integration, security, concurrency, failure-injection, and relocation test counts/results.
- Exact CI run URLs and run IDs.
- Exact event and checked-out commit SHA for each job.
- Dependency feature-graph evidence.
- Checks not executed and the reason.

### F. Remaining limitations

List only verified outstanding limitations. Separate unsupported filesystem behavior, untested platforms, manual GUI inspection, performance measurements, and unresolved recovery cases.

### G. Git and review state

- Branch name and exact head SHA.
- Commit list.
- Pull request number and URL.
- Base branch.
- CI state of the exact head.
- Explicit confirmation that no PR was merged and main was not modified directly.

### H. Completion checklist

Return the Definition of Done with each item marked complete, not applicable with justification, or incomplete. Do not mark Stage 06 complete unless it has been merged and the roadmap's acceptance criteria have been met.

The implementation report must not claim more than the source, tests, logs, and inspected repository state demonstrate.
