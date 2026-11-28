# SHIORI Filesystem Storage Design

**Status:** Proposed design; not implemented  
**Related:** [Architecture](ARCHITECTURE.md) · [Database schema](DATABASE_SCHEMA.md) · [Performance plan](PERFORMANCE_PLAN.md)

## 1. Goals and invariants

Physical mod files remain ordinary files in a user-selected local directory. SQLite stores metadata, content identity, relationships and import state, never large asset payloads.

- One canonical physical object per content hash within a storage root.
- One asset may be referenced by multiple mods and collections.
- Collection membership does not own files.
- Hashing and copying use fixed-size streaming buffers.
- Slow filesystem work never runs on the egui thread.
- Imports are recoverable after process termination.
- Missing storage never causes catalog deletion.
- Physical deletion is explicit, reference-checked and recoverable.
- Generated paths remain beneath the configured storage root.

## 2. Recommended layout

Default recommendation: database in application data, assets in a separately selected root.

Application data:

    %LOCALAPPDATA%/SHIORI/
    ├── shiori.sqlite
    ├── shiori.sqlite-wal
    └── shiori.sqlite-shm

Asset root:

    SHIORI_STORAGE/
    ├── objects/
    │   ├── ab/<full-blake3-hex>
    │   └── cd/<full-blake3-hex>
    ├── staging/<operation-id>.part
    ├── trash/<operation-id>/
    └── thumbnails/<versioned-derived-key>

Shard objects by the first two lowercase hex characters. Use the complete 64-character BLAKE3 digest as the object filename; original names/extensions remain database metadata. Thumbnails are regenerable and may instead live in the OS cache directory; choose one canonical location during implementation.

Staging, objects and trash should share a volume so finalization can use atomic rename where supported. Do not claim cross-volume atomicity.

## 3. Identity and hashing

Use BLAKE3 incremental hashing with a fixed-size buffer (initial candidate: 1 MiB, to be benchmarked). Stream source bytes; never read a whole archive into a Vec just to hash or import.

Asset identity is (algorithm, 32-byte digest); byte size is stored and checked as an additional consistency value. The deterministic object path derives from the digest. A unique database constraint prevents duplicate asset records.

On duplicate content, verify that the canonical object exists and has the expected size before reusing it. Full rehashing of an existing object can be reserved for explicit verification or suspicious conditions rather than every duplicate import.

## 4. Import protocol

1. Validate the source path and regular-file/read permissions.
2. Create an import job row with unique operation ID and state queued.
3. Create a staging file beneath the storage root.
4. Stream source bytes into staging while calculating BLAKE3 and byte count.
5. Flush/close staging and validate byte count/hash.
6. Persist digest, size and staging path in the journal.
7. Check for an existing canonical object.
8. If a valid object exists, remove redundant staging safely and reuse the asset.
9. Otherwise transition to finalizing and rename staging to the deterministic object path.
10. In a SQLite transaction, insert/find the stored_assets row, attach it to the target mod and mark the job committed.
11. Return the asset ID to the application.

Filesystem rename and SQLite commit cannot form one atomic transaction. The journal makes crash windows discoverable and recoverable; it does not eliminate them.

### 4.1 State machine

```mermaid
stateDiagram-v2
    [*] --> queued
    queued --> copying
    copying --> hashed
    copying --> cancelled
    copying --> failed
    hashed --> staged
    staged --> finalizing
    finalizing --> committed
    finalizing --> needs_recovery
    staged --> cancelled
    failed --> needs_recovery
    needs_recovery --> committed
    needs_recovery --> failed
    committed --> [*]
    cancelled --> [*]
```

The implementation must define allowed transitions and which side effects may have happened before each transition. The recovery process must be idempotent.

## 5. Crash recovery

At startup inspect only nonterminal journal rows; do not recursively scan the whole asset root.

- Staging exists but no validated hash: retain for user-directed resume/discard or discard only under an explicit safe policy.
- Hash known and canonical object exists with expected size: verify as needed and finalize database references transactionally.
- Hash known, staging exists, canonical object absent: retry same-volume rename and complete transaction.
- Canonical object conflicts with expected identity/size: quarantine and report; never silently overwrite.
- Neither staging nor canonical object exists: mark needs_recovery and preserve catalog state.
- Database commit succeeded but redundant staging cleanup failed: keep committed asset; clean staging only after confirming it is no longer needed.

Running recovery twice must not duplicate rows or damage committed objects.

## 6. Deduplication and references

Importing identical bytes for another mod reuses the existing stored_assets row and object, then inserts another mod_assets relationship. Collection membership remains independent. Never copy an object per collection or infer file ownership from collection count.

## 7. Cancellation and progress

Check a shared cancellation flag between bounded copy/hash chunks. Before finalization, cancellation can stop safely while retaining or cleaning staging according to policy. Once rename/database commit begins, finish or leave a recoverable journal state rather than attempting unsafe rollback.

Report cancellation separately from failure. Coalesce progress messages by time/byte threshold; do not send one UI event per buffer. UI receives operation ID, filename, bytes processed and state, never file handles or worker buffers.

## 8. Storage-root relocation

Changing the root is a verified migration, not a setting-string update:

1. Validate destination access and free space.
2. Stop/drain imports.
3. Copy objects preserving relative content-addressed paths.
4. Verify destination size and hash.
5. Update configured root only after verification.
6. Retain old root until user confirms removal.
7. Preserve enough state to recover if interrupted.

An unavailable external drive should show storage unavailable while leaving catalog browsing functional. Relocation UX and rollback policy are deferred.

## 9. Integrity and orphan detection

Verification may be user-triggered or targeted to a file being opened/imported. Check existence and size for quick validation; rehash for strong verification.

Orphan detection compares database asset rows with expected paths. Do not automatically delete unknown files: they may be user data or interrupted-operation remnants. Show a report first. Quarantine or deletion requires explicit confirmation and a second reference/state check immediately before action.

## 10. Safe deletion

Two-phase workflow:

1. Query all references and active import jobs.
2. Refuse if any live mod reference exists.
3. Mark asset pending_delete transactionally.
4. Move canonical object to a unique trash location on the same volume.
5. Recheck state and finalize asset-row/job changes transactionally.
6. Retain trash until explicit user-approved purge or a documented retention policy.

On failure, preserve enough journal state to restore or retry. Never permanently delete a file merely because a mod or collection was removed. A future cleanup view should be report-only by default.

## 11. Path and security rules

- Resolve storage root to an absolute canonical path when possible.
- Derive object paths only from validated hash bytes.
- Reject absolute paths, parent traversal and unexpected separators in stored relative paths.
- Ensure staging and final paths remain beneath root.
- Avoid following untrusted symlinks/reparse points in managed directories.
- Never overwrite an existing object without verifying it.
- Treat imported filenames as untrusted display strings.
- Handle permissions, read-only media, full disks and device removal as recoverable errors.

## 12. Performance constraints

Use fixed streaming buffers; memory must not scale with file size. Start with one filesystem worker and a bounded queue. Do not inspect archives by loading the whole archive. Do not scan the entire root on every launch. Avoid redundant full hashes where a validated record/object is already available. Measure throughput on representative large files.

## 13. Unresolved decisions

- Optional portable mode with database and assets together.
- Whether cancelled staging is immediately removed or retained for resumability.
- Trash retention and purge UX.
- Whether source timestamps/metadata should be preserved.
- Which archive formats, if any, require inspection initially.

The recommended default remains a separate application database and selected asset root. No storage engine has been implemented or tested.
