use std::{error::Error, fmt, io, path::PathBuf};

use crate::database::{AssetId, DatabaseError};

#[derive(Debug)]
pub enum StorageError {
    Database(DatabaseError),
    Io {
        operation: &'static str,
        path: PathBuf,
        source: io::Error,
    },
    InvalidPath(String),
    UnsupportedPathEncoding(PathBuf),
    UnsafePath(PathBuf),
    StorageNotConfigured,
    StorageUnavailable(PathBuf),
    StorageRootAlreadyConfigured(PathBuf),
    InvalidStorageSetting(String),
    InvalidAssetPath(AssetId),
    SourceNotRegular(PathBuf),
    SourceChanged(PathBuf),
    AssetNotFound(AssetId),
    CorruptExistingObject(PathBuf),
    AssetObjectMissing(PathBuf),
    UnsupportedFilesystem {
        path: PathBuf,
        source: io::Error,
    },
    ReferencedAsset {
        asset_id: AssetId,
        reference_count: u64,
    },
    QueueFull,
    WorkerStopped,
    Cancelled,
    Interrupted,
    EventTimeout,
    OperationAndCleanup {
        operation: Box<StorageError>,
        cleanup: Box<StorageError>,
    },
    SchemaNotMigrated {
        found: i64,
        required: i64,
    },
}

impl StorageError {
    pub(crate) fn io(operation: &'static str, path: impl Into<PathBuf>, source: io::Error) -> Self {
        Self::Io {
            operation,
            path: path.into(),
            source,
        }
    }
}

impl fmt::Display for StorageError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Database(source) => write!(f, "storage database operation failed: {source}"),
            Self::Io {
                operation,
                path,
                source,
            } => {
                write!(f, "could not {operation} {}: {source}", path.display())
            }
            Self::InvalidPath(reason) => write!(f, "invalid storage path: {reason}"),
            Self::UnsupportedPathEncoding(path) => write!(
                f,
                "path cannot be losslessly persisted as UTF-8: {}",
                path.display()
            ),
            Self::UnsafePath(path) => {
                write!(
                    f,
                    "managed path is a symlink, reparse point or unexpected file type: {}",
                    path.display()
                )
            }
            Self::StorageNotConfigured => f.write_str("storage root has not been configured"),
            Self::StorageUnavailable(path) => write!(
                f,
                "configured storage root is unavailable: {}",
                path.display()
            ),
            Self::StorageRootAlreadyConfigured(path) => write!(
                f,
                "storage is already configured at {}; use relocation rather than replacing the active root",
                path.display()
            ),
            Self::InvalidStorageSetting(reason) => {
                write!(f, "storage settings are invalid: {reason}")
            }
            Self::InvalidAssetPath(id) => write!(
                f,
                "asset {} has an invalid or non-canonical relative path",
                id.get()
            ),
            Self::SourceNotRegular(path) => {
                write!(f, "import source is not a regular file: {}", path.display())
            }
            Self::SourceChanged(path) => write!(
                f,
                "source file changed while it was being imported: {}",
                path.display()
            ),
            Self::AssetNotFound(id) => write!(f, "stored asset {} was not found", id.get()),
            Self::CorruptExistingObject(path) => write!(
                f,
                "an object already exists at the content-addressed path but does not match its recorded hash: {}",
                path.display()
            ),
            Self::AssetObjectMissing(path) => write!(
                f,
                "the database asset refers to a missing physical object: {}",
                path.display()
            ),
            Self::UnsupportedFilesystem { path, source } => write!(
                f,
                "the filesystem does not support safe no-overwrite object finalization at {}: {source}",
                path.display()
            ),
            Self::ReferencedAsset {
                asset_id,
                reference_count,
            } => write!(
                f,
                "asset {} still has {reference_count} mod reference(s) and cannot be moved to trash",
                asset_id.get()
            ),
            Self::QueueFull => {
                f.write_str("storage worker queue is full; retry after it makes progress")
            }
            Self::WorkerStopped => f.write_str("storage worker has stopped"),
            Self::Cancelled => f.write_str("storage operation was cancelled"),
            Self::Interrupted => {
                f.write_str("storage operation was interrupted for worker shutdown")
            }
            Self::EventTimeout => {
                f.write_str("no storage worker event arrived before the requested timeout")
            }
            Self::OperationAndCleanup { operation, cleanup } => {
                write!(
                    f,
                    "storage operation failed ({operation}); cleanup also failed ({cleanup}); the journaled path was retained for recovery"
                )
            }
            Self::SchemaNotMigrated { found, required } => write!(
                f,
                "database schema version {found} is older than the storage engine requires version {required}"
            ),
        }
    }
}

impl Error for StorageError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Database(source) => Some(source),
            Self::Io { source, .. } | Self::UnsupportedFilesystem { source, .. } => Some(source),
            Self::OperationAndCleanup { operation, .. } => Some(operation.as_ref()),
            _ => None,
        }
    }
}

impl From<DatabaseError> for StorageError {
    fn from(value: DatabaseError) -> Self {
        Self::Database(value)
    }
}
