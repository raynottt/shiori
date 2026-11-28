# SHIORI Data Safety and File Integrity

## Purpose

SHIORI manages personal collections and physical files that may be difficult or impossible to replace. Data integrity is a foundational product requirement. The application prioritizes predictable, inspectable, and recoverable operations over convenience.

## Catalog and physical data

SQLite stores game profiles, collections, mod entries, tags, source references, relationships, stored-asset metadata, import operation records, and application settings. Physical mod files remain ordinary filesystem objects. Large archives and mod files must not be stored as SQLite BLOBs.

## Asset identity

A physical asset is identified by its content, not by its original filename or collection. The storage system uses streaming content hashing. Identical content within one storage root resolves to one canonical stored object. Multiple mod entries may reference the same stored asset.

## Import safety

The import pipeline must validate the source, create a recoverable import record, copy through a bounded buffer, calculate the content hash while streaming, write into staging, verify staged content, finalize the physical object safely, commit database relationships transactionally, and preserve enough state to recover interrupted operations.

Large archives must not be loaded entirely into memory to hash or copy them.

## Interrupted operations

An interrupted import must not leave the catalog in an ambiguous state. Recovery must be explicit, idempotent, safe to run more than once, and able to distinguish queued, copying, staged, finalizing, committed, cancelled, failed, and recovery-required states.

Never overwrite an existing canonical object without verifying it.

## Deduplication

Identical content is reused rather than copied into every collection. Collection membership does not imply physical file ownership. Removing a collection or mod entry must not automatically delete physical assets.

## Deletion policy

Physical deletion requires explicit user intent, a reference check, an active-operation check, a verified managed path, a recoverable intermediate state, and a final safety check before permanent removal. Unknown files must not be automatically deleted.

Unreferenced-asset detection should produce an inspectable report before cleanup.

## Storage availability

If the storage directory is unavailable, the catalog remains browsable, metadata is preserved, asset actions report the problem, and no catalog records are automatically deleted.

## Storage relocation

Relocation must preserve the old copy until the destination is verified. Validate destination access and free space, copy objects, verify size and content, update the configured root only after successful verification, and preserve a recovery path if interrupted.

## Database integrity

Multi-record changes use transactions. Migrations are ordered, versioned, and tested. Errors must not silently discard records.

## Backups

Database backups and physical asset backups are related but distinct responsibilities. A database backup alone does not mean physical mod files are backed up. The application must clearly communicate what is and is not included.

## Release verification

Before production release, test interrupted imports, duplicate imports, storage disconnection, permission errors, corrupt files, hash mismatches, failed relocation, interrupted deletion, migration rollback, and backup/restore. No destructive operation is complete without failure-path tests.
