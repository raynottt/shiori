# SHIORI — Local Storage Engine Design

**Stage:** 06 — Local Storage Engine  
**Implementation branch:** `stage-06-local-storage-engine`  
**Status:** Implemented on the Stage 06 branch; PR review and final CI validation are pending.

This document describes the implementation currently present in `src/storage/`. It is not a claim that GUI, installer, or performance verification has occurred.

## 1. Module boundaries

| Module | Responsibility |
|---|---|
| `storage::paths` | Root validation, managed layout, canonical hash-derived paths, JSON path settings and containment/reparse checks |
| `storage::engine` | Synchronous import, deduplication, journal recovery, verification, relocation and recoverable trash |
| `storage::worker` | One worker thread, command/event channels, cancellation, queue/result back-pressure |
| `storage::error` | Storage-specific structured errors that preserve underlying IO/database failures |
| `database::storage_repository` | Typed access to asset metadata, import journal, asset references and existing settings rows |

`StorageEngine` owns the existing Stage 05 `Database`; it does not wrap a second database framework or a global connection. `StorageWorker` moves that database-owning engine to one dedicated Rust thread. The worker does not expose `rusqlite::Connection` to callers.

The engine API is UI-independent. Stage 07 can submit commands and consume events without accessing internal paths or SQL.

## 2. Root configuration and directory layout

The initial root is explicitly selected with `StorageEngine::configure_root`. The canonical path is stored as a JSON string in the existing `settings` table under `storage.root.v1`. It is not inferred from the executable directory.

Configuration is one-time. An existing or unavailable configured root is not overwritten implicitly. A root that was moved externally is reported as unavailable. The caller can explicitly invoke `restore_unavailable_root`; this verifies every asset still marked `available` before replacing the saved path.

The managed layout is deterministic:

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

The `metadata` directory is reserved and currently unused. File bytes are never stored in SQLite.

The root must be absolute. Parent traversal, final-component symlinks/reparse points, and Windows UNC/device namespace roots are rejected. The final selected root is canonicalized. The engine reports the configured path as unavailable rather than silently selecting another location when the directory disappears.

A mapped network drive is not independently detected as a network volume. The selected directory should be a local filesystem directory. Reparse points/junctions detected in managed components are rejected.

## 3. Content identity and streaming

The content identity is the 32-byte BLAKE3 digest already represented in `stored_assets.content_hash`. The algorithm label remains `blake3`. Its canonical path is derived only from the digest:

` .shiori/objects/blake3/<first-two-hex>/<full-lowercase-hex> `

The original filename is display metadata in `mod_assets.original_name`; it is never an object path component.

Import, verification, recovery hashing, and relocation copy use a fixed **1 MiB** buffer. No source file is read into a buffer sized to the complete file. Each running worker performs one storage command at a time. Hashing and copying are sequential in the worker; there is no per-file task fan-out.

Progress is reported after each 4 MiB threshold and at completion. Progress is advisory; the durable import journal and final result are authoritative.

## 4. Import state machine

The import journal uses the existing `import_jobs.state` values from Stage 05:

| Stored state | Meaning in the storage engine |
|---|---|
| `queued` | The durable job exists; source copy has not started |
| `copying` | The job owns a staging pathname; streaming copy is in progress or may have been interrupted |
| `hashed` | Existing schema state retained for compatibility; the engine currently transitions from `copying` directly to `staged` after flush/hash |
| `staged` | Staging file has been flushed and BLAKE3/size are durably recorded |
| `finalizing` | Asset metadata identity is prepared; canonical object may or may not yet exist |
| `committed` | Canonical object and database asset/reference metadata are committed |
| `cancelled` | Caller cancellation was recorded; journal-owned staging cleanup may remain |
| `failed` | Import failed before durable finalization; journal-owned staging cleanup may remain |
| `needs_recovery` | Recovery must reconcile the journal with staging/canonical files |

Normal path:

`queued → copying → staged → finalizing → committed`

Copy errors move to `failed`; cancellation moves to `cancelled`. Errors after durable staging/finalization are marked `needs_recovery` rather than hiding a partially completed filesystem/database operation.

### Durable finalization

1. Insert the `queued` job in SQLite.
2. Persist the operation-derived staging path and move the job to `copying`.
3. Copy the source with BLAKE3 updated incrementally into a `create_new` staging file.
4. Flush the staging file with `sync_all`.
5. Compare source handle length and modification time before/after the copy (best-effort source-change detection).
6. In SQLite, persist digest and byte size and create/find the unique `stored_assets` row in `staging` state; record its `resulting_asset_id` and `finalizing` state in the same transaction.
7. Create the canonical object without replacing an existing destination. The engine uses a hard link from the already-flushed staging file; both directories are under the same root. If the destination already exists, it is streamed and verified instead of being overwritten.
8. In a SQLite transaction, insert the optional `mod_assets` relationship, mark the asset `available`, and mark the import `committed`.
9. Remove only the exact journal-owned staging file. Clear `staging_path` only after cleanup succeeds.

The staging file and canonical path temporarily refer to the same file after hard-link finalization. Removing the staging name does not remove the canonical object.

If the filesystem does not support hard links, finalization returns an explicit unsupported-filesystem error. The engine does not silently fall back to overwriting or a non-atomic copy into the canonical name.

## 5. Duplicate content and concurrent imports

The existing SQLite uniqueness constraint on `(hash_algorithm, content_hash)` selects one asset identity for identical bytes. The engine derives the same canonical path for the same digest.

Every candidate canonical object is verified by streaming its bytes and comparing both digest and size. An existing valid object is reused. An existing object with wrong content is not overwritten or deleted; its metadata is moved to `quarantined` and the import fails for operator review.

When two imports race:
- SQLite's unique hash identity gives them the same asset row.
- No-overwrite hard-link creation chooses one physical canonical pathname.
- A losing `AlreadyExists` result is followed by full verification.
- Each import journal completes independently and may create a different mod association.
- A pending-delete asset is rejected rather than reused.

The unique digest constraint and no-overwrite filesystem operation are the concurrency barriers; no global database mutex is introduced.

## 6. Crash recovery

`StorageEngine::recover` is explicit and idempotent. It returns a structured `RecoveryReport` containing completed imports, incomplete copies failed, cleaned staging files, recovered deletions, pending recovery IDs and warnings.

| Crash window | Recovery action |
|---|---|
| After job creation, before copy | Mark the incomplete job failed; no source file is touched |
| During copy, before digest is durable | Remove only the validated job-derived staging path; mark failed |
| After staging flush/hash and journal update | Rehash the staging file against journal digest/size, prepare asset metadata and continue |
| After asset row/job finalizing, before canonical object | Verify staging then create canonical object without overwrite |
| After canonical object, before database completion | Verify canonical object, commit relationship/asset/job state |
| After database completion, before staging cleanup | Keep committed metadata and clean only that job's validated staging path |
| During staging cleanup | Keep the journal path when cleanup fails; report the cleanup error for later recovery |
| During deletion after trash link creation | Verify trash object; remove only the canonical derived path; keep the pending-delete metadata for audit |

Unknown files in managed directories are not swept recursively and are preserved. Recovery only deletes staging names that match the job ID and exact expected relative path. A mismatched staging file is not treated as safe cleanup material.

A crash between successful SQLite writes and filesystem directory-entry persistence is not made atomic by SQLite. File data is flushed before finalization, journal state is durable at transition boundaries, and recovery reconciles those domains. Directory metadata flushing and filesystem-specific power-loss guarantees are not claimed uniformly across Windows filesystems.

## 7. Asset verification

`verify_asset` and paged `verify_assets` report:

- `Valid`
- `Missing`
- `SizeMismatch`
- `HashMismatch`
- `Unreadable`
- `StorageUnavailable`

Verification streams BLAKE3 with the same fixed buffer. Missing files update the asset state to `missing`; digest/size mismatches update it to `quarantined`. No automatic overwrite, repair or deletion is performed.

## 8. Relocation

Relocation is a separate journal persisted in the existing `settings` table. It records source, target, operation ID and state.

- Active imports must be recovered/completed before relocation.
- Source and target roots must be disjoint; nested roots are rejected before target directories are created.
- Each available source object is rehashed, copied to a target-root staging file, flushed, verified, then linked into the target's canonical content-addressed path without overwrite.
- Existing target objects are verified and reused; unrelated files are not enumerated or removed.
- The configured root changes only after every available asset is present and verified.
- The old root is retained. The engine never deletes or empties it automatically.
- If a crash occurs before root activation, recovery repeats or verifies the destination. If the source root is unavailable but the destination contains every available asset and each digest/size matches, recovery can activate the verified destination. Otherwise the old configured state remains and the report contains a pending recovery item.

Relocation fails when a database asset is not in `available` state rather than silently omitting it. Cross-volume copy is supported by streaming into the destination volume; the final no-overwrite hard link is local to that destination volume.

## 9. Reference-safe trash

The physical object is shared content, not owned by one mod. Before deletion the repository checks authoritative `mod_assets` references and active import journals in a transaction, then moves the asset row to `pending_delete`.

The engine creates and verifies a hard link in `.shiori/trash`, then removes the canonical object name. The database asset row remains `pending_delete` for audit/recovery. Repeating cleanup verifies the trash copy before removing a still-present canonical name. Active references prevent entry into this flow.

**Permanent trash purge is not implemented.** Trash is retained for future explicit retention/cleanup policy; it is not recursively deleted.

## 10. Worker, queue and cancellation

`StorageWorker` owns one `StorageEngine` and its `Database` on a named Rust thread. It never uses egui APIs.

| Resource | Bound |
|---|---:|
| Command channel | 8 queued commands |
| Accepted pending operations | 9 (8 queued + 1 active) |
| Event channel | 64 events |
| Progress event budget | 53 queued events, reserving capacity for terminal results plus Ready/Stopped |
| Streaming buffer | 1 MiB |
| Progress interval | 4 MiB per operation |

An `OperationTicket` contains an atomic cancellation flag. Copy, hash, verify, relocation and recovery loops check it at chunk/asset boundaries. Queue-full submission fails immediately with `QueueFull`; unbounded task spawning is not used. Progress is best-effort and bounded, while one terminal event slot is reserved for every accepted operation. The worker also exposes a command to query a durable import job by its journal ID.

The synchronous `StorageEngine` remains available for tests and non-UI orchestration. UI callers should use the worker API so potentially large operations remain off the frame thread.

## 11. Filesystem security assumptions and limitations

- Object names derive only from a validated 32-byte digest.
- Job IDs are restricted to safe lowercase ASCII characters before use as staging names.
- Original filename/mod metadata never selects a physical object path.
- Root and managed directories are canonicalized/checked; symlinks and Windows reparse points/junctions in managed components are rejected.
- Object paths are compared against the hash-derived expected relative path, not accepted based on string-prefix alone.
- File operations use `symlink_metadata` before opening/cleaning managed paths.
- Staging creation uses `create_new`; unknown/foreign files are preserved.
- Source file final-component symlinks/reparse points are rejected.
- UNC and Windows device namespace storage roots are rejected.

The standard filesystem APIs still have time-of-check/time-of-use windows between metadata validation and the subsequent open/link/remove call. A hostile process with write access to the managed root could race path replacement. Eliminating that class of race completely would require handle-relative/platform-specific Windows file APIs and a separately reviewed unsafe boundary; this implementation minimizes but does not claim to eliminate it. Source change detection uses size and modification-time metadata and cannot prove that a hostile writer did not alter bytes while preserving both values.

Mapped network drives are not detected independently. Hard-link creation is required for safe no-overwrite finalization; unsupported filesystems return an error rather than falling back to overwrite behavior.

## 12. Explicitly deferred

- Main application UI and automatic worker startup/lifecycle integration.
- Installer/archive packaging.
- Archive extraction, URL import, network provider metadata, or game-directory modification.
- Permanent trash purging/retention policy.
- Platform-specific handle-relative Windows filesystem APIs.
- Measured performance and memory benchmarks; the 1 MiB bound is an implementation allocation limit, not a performance measurement.
