# SHIORI Stage 06 — Local Storage Engine Implementation Report

**Report date:** 2026-12-03  
**Repository:** `raynottt/shiori`  
**Base branch:** `main`  
**Starting main SHA:** `876a84f033e454965939a6d7db8c8f5b4c086227`  
**Stage 05 merge commit:** `85aa172c3641ac0a24a1c2d997918dd2187a252f`  
**Implementation branch:** `stage-06-local-storage-engine`  
**Code head before this report commit:** `fc9f20ee7b4d8501645bdc4c04db761f54aaf471`

## 1. Summary and status

Stage 06 implements a local, content-addressed file storage engine over the existing Stage 05 SQLite layer. Managed file bytes remain ordinary filesystem objects; SQLite retains asset metadata, relationships and operation journals.

Implemented components include:
- User-selected storage root configuration and explicit unavailable-root restoration.
- Hash-derived BLAKE3 object paths.
- Streaming file import and verification with a fixed 1 MiB buffer.
- Hash-based deduplication and no-overwrite object finalization.
- Durable import journal transitions and idempotent recovery logic.
- Mod/asset relationship commit integrated with import finalization.
- Reference-checked, recoverable trash handling.
- Journaled cross-volume relocation with source retention.
- A single bounded worker thread that owns the database connection and performs storage work away from egui.

**Status:** Implementation is present on the Stage 06 branch. The final Windows CI run for the latest branch head is required before this stage can be accepted; the pull request remains unmerged. Stage 06 is not marked complete in the roadmap.

## 2. Starting repository state

Stage 06 started from `main` commit `876a84f033e454965939a6d7db8c8f5b4c086227`. Stage 05 had already been merged in commit `85aa172c3641ac0a24a1c2d997918dd2187a252f`.

The starting main branch did not yet include the Stage 05.1 hygiene PR #3. That PR was open and unmerged when Stage 06 began. Stage 06 needs a committed lockfile and clean Rust formatting for reproducible locked CI, so the actual Cargo-generated lockfile and rustfmt-only Rust changes from the Stage 05.1 branch were carried into this Stage 06 branch as prerequisite hygiene. This report does not claim PR #3 was merged; it remains a separate prerequisite PR.

Stage 05's existing database module, typed IDs, connection ownership, repositories, schema versioning and error model are reused. Migration `0001_initial_schema.sql` was not edited.

## 3. Implemented architecture

Actual module structure:

| Module | Responsibilities |
|---|---|
| `src/storage/paths.rs` | Root/path validation, deterministic object paths, managed-directory checks, persisted path JSON encoding |
| `src/storage/engine.rs` | Import, duplicate handling, finalization, recovery, verification, relocation and trash operations |
| `src/storage/worker.rs` | Bounded command/event queues, one worker thread, cancellation, durable import status query |
| `src/storage/error.rs` | Structured storage errors and preservation of underlying IO/SQLite causes |
| `src/database/storage_repository.rs` | Typed repositories for assets, import jobs, relationships, settings and relocation journal |

`StorageEngine` owns the Stage 05 `Database`; the storage layer does not create a second SQLite architecture. `StorageWorker` owns that engine and its connection on one named Rust thread. No database connection is shared through a global or `Arc<Mutex<Connection>>`.

The synchronous engine is available for orchestration and tests. Production callers with potentially blocking work should submit through `StorageWorker`, not call the engine from egui frame rendering.

## 4. Storage layout and identity

Selected storage root is canonicalized and persisted in the existing `settings` table as a JSON string under `storage.root.v1`.

Managed layout:

```text
<storage-root>/
    .shiori/
        objects/
            blake3/
                <first-two-hex>/
                    <64-lowercase-hex-digest>
        staging/
            <import-job-id>.part
            relocate-<relocation-id>-<asset-id>.part
        trash/
            <asset-id>-<64-lowercase-hex-digest>.trash
        metadata/
```

Content identity is the existing 32-byte BLAKE3 representation. Only the validated digest determines an object path. Original filenames are database display metadata, not filesystem path components. File bytes are never stored in SQLite.

The `metadata` directory is currently reserved and unused.

## 5. Import and deduplication

Import validates the source as a regular file, creates a durable `queued` journal row, writes a job-derived `create_new` staging file, streams with a 1 MiB buffer, updates BLAKE3 incrementally, tracks byte count and flushes the staging file with `sync_all`.

Source change detection compares the open source handle's size and modification time before/after copying. This is best-effort detection, not proof against a hostile writer that can preserve both metadata values while changing contents.

After the hash is durably journaled:
1. SQLite creates/finds the unique asset record and records the import's `resulting_asset_id`.
2. The job enters `finalizing`.
3. A flushed staging file is hard-linked to the canonical name on the same storage volume. The destination is not overwritten.
4. If the destination already exists, the existing object is streamed and checked against both digest and size.
5. A final SQLite transaction creates the optional `mod_assets` relationship, marks the asset `available`, and marks the journal `committed`.
6. The exact job-owned staging name is removed. Its journal path is cleared only after successful cleanup.

Identical content shares a single asset row by the schema's unique hash identity. Concurrent attempts are serialized by `BEGIN IMMEDIATE` repository transactions, the unique database constraint and no-overwrite filesystem finalization. A racing `AlreadyExists` result is verified rather than replaced.

A valid existing object is reused. A mismatching existing canonical object is preserved and its asset metadata is quarantined; it is never silently overwritten. A quarantined asset cannot be reused by a new import.

The hard-link finalization strategy requires hard-link support on the managed filesystem. The implementation returns an explicit unsupported-filesystem error rather than falling back to an overwrite-capable copy.

## 6. Journal and crash recovery

Migration v2 keeps the Stage 05 state enum and uses:
- `queued`
- `copying`
- `staged`
- `finalizing`
- `committed`
- `cancelled`
- `failed`
- `needs_recovery`

The existing `hashed` state remains schema-compatible but the current engine records hash and size when transitioning from copying to staged.

The expected success path is:

`queued → copying → staged → finalizing → committed`

Recovery reconciles durable journal rows with the exact staging/canonical paths. It:
- marks interrupted pre-hash copies failed and removes only the journal-owned stage path;
- verifies staged bytes against the journal before continuing;
- verifies already-finalized canonical content before committing metadata;
- completes a committed import's leftover staging cleanup;
- reports unrecognized, mismatching or unreadable files as pending recovery/warnings rather than deleting them;
- processes pending-deletion rows idempotently.

Repeated recovery does not create a second asset identity or delete unknown files. Cleanup errors remain visible in the recovery report. The original source file is not removed or modified.

Filesystem changes and SQLite transactions are separate durability domains. The journal records progress at meaningful boundaries; no claim is made that a SQLite transaction makes a filesystem rename/link atomic.

## 7. Database changes

Stage 06 adds forward migration:

`migrations/0002_storage_import_intent.sql`

It adds to `import_jobs`:
- `target_mod_id` — optional FK to `mods(id)`, `ON DELETE SET NULL`;
- `asset_role` — constrained to the existing `mod_assets.role` enumeration;
- `original_name` — non-empty, at most 512 UTF-8 bytes;
- index `idx_import_jobs_target_mod`.

Migration 0001 remains immutable. `LATEST_SCHEMA_VERSION` is 2. The existing `stored_assets`, `mod_assets`, `settings` tables and ID/model/error patterns are reused.

The typed storage repository now handles asset lookup/creation, paginated asset lists, import journal transitions, incomplete/terminal jobs, mod associations, authoritative reference counts, pending-delete state, verification timestamps, root setting updates and a relocation journal. Multi-step state transitions use rusqlite's unchecked immediate transaction constructor while preserving the Stage 05 immutable connection borrowing model.

## 8. Verification and relocation

Individual and paginated asset verification stream the file through BLAKE3 and return structured outcomes:
- Valid
- Missing
- SizeMismatch
- HashMismatch
- Unreadable
- StorageUnavailable

Missing files update metadata to `missing`; size/hash mismatches update it to `quarantined`. Verification never deletes or automatically repairs a file.

Relocation:
1. refuses to start while imports are incomplete;
2. rejects identical or nested roots before creating the destination tree;
3. persists a relocation journal;
4. copies each available object with a bounded buffer into target-volume staging;
5. flushes and verifies each copied digest/size;
6. uses no-overwrite finalization inside the destination volume;
7. activates the new configured root only after all available assets are verified;
8. retains the old root and never purges it automatically.

Recovery can activate a complete, verified destination if the former source root became unavailable. If any required object is missing/mismatched, the old setting is retained and recovery reports a pending operation.

An explicitly selected replacement root for a storage directory moved externally is only accepted after all assets still marked available pass digest and size verification. It is not an implicit path change.

## 9. Reference safety, deletion and trash

Before entering `pending_delete`, the repository checks authoritative `mod_assets` references and active import journal dependencies in a database transaction. Removing one mod relationship does not delete the physical object while another reference remains.

For an unreferenced asset, the engine creates and verifies a hard link in managed trash, then removes only the digest-derived canonical path. The asset row remains `pending_delete` for audit/recovery. If the canonical object was already missing and no verified trash copy exists, metadata is marked `missing` and the operation returns `AssetObjectMissing`; it does not claim that trash succeeded.

Permanent trash purging/retention is deliberately deferred. The engine does not recursively remove the trash directory.

## 10. Worker execution and resource limits

One named Rust thread owns the storage engine/database and performs filesystem work away from egui. No UI is added in Stage 06.

| Resource | Limit |
|---|---:|
| Command queue | 8 |
| Accepted pending operations | 9 (8 queued + 1 active) |
| Event channel | 64 |
| Progress event budget | 53, reserving room for terminal events and lifecycle events |
| File copy/hash buffer | 1 MiB |
| Progress reporting threshold | 4 MiB per operation |

Submissions fail immediately with `QueueFull` once accepted-operation capacity is reached. Progress events are best effort and bounded; terminal results have reserved capacity. Cancellation is checked at streaming/asset boundaries. Worker shutdown cancels active work, rejects/drains queued commands as interrupted and joins the thread. Import journal status can be queried by durable job ID.

These are configured bounds, not measured performance claims. No throughput, CPU, memory or latency benchmarks were run.

## 11. Filesystem security and limitations

Implemented protections include:
- absolute root path and parent traversal validation;
- canonical root and reparse/symlink checks for managed path components;
- Windows reparse-point detection;
- rejection of UNC/device namespace roots;
- exact derived-path equality for hash-addressed objects;
- safe operation IDs for staging names;
- `create_new` staging files;
- no-overwrite hard-link finalization;
- journal-owned staging cleanup only;
- unknown-file preservation;
- rejection of final-component source symlinks/reparse points.

Known limitations:
- Standard path-based Rust filesystem calls have TOCTOU windows between metadata checks and later open/link/remove calls. A hostile process with write access to the managed root may race replacement; handle-relative Windows APIs were not added.
- Source change detection based on size/mtime is best effort.
- Mapped network drives are not automatically identified; local ordinary filesystem storage is the supported target.
- Filesystems without required hard-link semantics fail explicitly.
- Crash/power-loss directory-entry durability is not claimed uniformly across all Windows filesystems.
- Permanent trash purge and installer/package integration are deferred.

## 12. Tests and validation

Storage tests cover:
- Empty and large streaming imports, digest and byte-size checks, source preservation.
- Duplicate import identity and two mod references.
- Concurrent identical imports.
- Partial/finalized/committed import crash windows and repeated recovery.
- Interrupted streaming cancellation and staging cleanup.
- Missing/hash/size verification and quarantine.
- Quarantined object non-reuse.
- Shared object retention while at least one mod reference remains.
- Reference-safe trash and missing-object trash behavior.
- Relocation, destination verification, old-root retention, unrelated-file preservation and recovery with source unavailable.
- Explicit moved-root restoration and rejection of incomplete destination roots.
- Nested root rejection, symlink/path traversal and unknown-file preservation.
- Worker execution and durable import status query.
- Public API persistence test in `tests/storage_integration.rs`: file-backed SQLite import, database owner drop/reopen, persisted root setting and subsequent object verification.

Windows workflow: `.github/workflows/stage-06-storage.yml`. It runs formatting, locked all-target checks, tests, release builds, active feature graph guard on Windows x64/MSVC stable Rust and exact Rust 1.95.0.

Earlier run [47033680152](https://github.com/raynottt/shiori/actions/runs/47033680152) passed Windows stable and Rust 1.95 formatting/compile/test/release checks on its tested source revision. That run predates the final missing-object trash regression test and file-backed public API integration test added later. It is historical evidence only and is not represented as validation of the current PR head. The final PR-head result must be read from the current checks on PR #4; until those checks complete, final-head CI is NOT VERIFIED.

## 13. Integration test boundary

`tests/storage_integration.rs` exercises the exported `Database` and `StorageEngine` API through a file-backed database. It imports an object, drops the engine/connection, reopens the database and verifies that the root setting, asset identity and physical content survive the reopen. It is included in `cargo test --all-targets`.

## 14. Stage 05 hygiene prerequisite

Stage 05.1 PR #3 remained open and unmerged when Stage 06 started. The Stage 06 branch carries its Cargo lockfile and rustfmt-only prerequisite changes so its Windows workflow can use `--locked` and blocking repository formatting. This carry-forward is included in the Stage 06 PR diff; it is not represented as an update to `main` or as a merge of PR #3.

No direct dependencies other than BLAKE3 were added for Stage 06. No Stage 06 UI, URL import, archive extraction, game-directory writes, cloud service, account or telemetry behavior was introduced.

## 15. Deferred work

- Main application UI and worker lifecycle integration (Stage 07).
- Game/collection/mod management workflows (later stages).
- URL import/provider integration and archive extraction.
- Permanent trash retention/purge policy.
- Native handle-relative filesystem primitives to eliminate path TOCTOU races.
- Installer and release packaging.
- GUI launch/visual inspection and performance benchmarking.

No performance, installer or manual GUI-runtime claim is made by this report.
