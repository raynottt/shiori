use std::{error::Error, fmt};

use rusqlite::{Error as SqliteError, ErrorCode};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ConstraintKind {
    ForeignKey,
    Unique,
    PrimaryKey,
    Check,
    NotNull,
    Other,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EntityKind {
    Game,
    Collection,
    Mod,
    Tag,
    Membership,
    Setting,
    Asset,
}

#[derive(Debug)]
pub enum DatabaseError {
    Connection(SqliteError),
    Configuration(SqliteError),
    MigrationFailed {
        version: i64,
        source: SqliteError,
    },
    UnsupportedSchemaVersion {
        found: i64,
        supported: i64,
    },
    InvalidMigrationRegistry(String),
    Constraint {
        kind: ConstraintKind,
        source: SqliteError,
    },
    Busy(SqliteError),
    Corrupt(SqliteError),
    NotFound {
        entity: EntityKind,
        id: i64,
    },
    InvalidInput(String),
    Sqlite(SqliteError),
}

impl DatabaseError {
    pub(crate) fn from_sqlite(source: SqliteError) -> Self {
        match &source {
            SqliteError::SqliteFailure(failure, message) => match failure.code {
                ErrorCode::DatabaseBusy | ErrorCode::DatabaseLocked => Self::Busy(source),
                ErrorCode::DatabaseCorrupt | ErrorCode::NotADatabase => Self::Corrupt(source),
                ErrorCode::ConstraintViolation => {
                    // SQLite reports ON DELETE/UPDATE RESTRICT through its internal
                    // trigger machinery. That path uses SQLITE_CONSTRAINT_TRIGGER
                    // (1811), but preserves the canonical FK error message. Do not
                    // classify arbitrary application-trigger failures as foreign keys.
                    let restrict_foreign_key = failure.extended_code
                        == rusqlite::ffi::SQLITE_CONSTRAINT_TRIGGER
                        && message.as_deref().is_some_and(|message| {
                            message.eq_ignore_ascii_case("FOREIGN KEY constraint failed")
                        });

                    let kind = match failure.extended_code {
                        rusqlite::ffi::SQLITE_CONSTRAINT_FOREIGNKEY => ConstraintKind::ForeignKey,
                        rusqlite::ffi::SQLITE_CONSTRAINT_UNIQUE => ConstraintKind::Unique,
                        rusqlite::ffi::SQLITE_CONSTRAINT_PRIMARYKEY => ConstraintKind::PrimaryKey,
                        rusqlite::ffi::SQLITE_CONSTRAINT_CHECK => ConstraintKind::Check,
                        rusqlite::ffi::SQLITE_CONSTRAINT_NOTNULL => ConstraintKind::NotNull,
                        rusqlite::ffi::SQLITE_CONSTRAINT_TRIGGER if restrict_foreign_key => {
                            ConstraintKind::ForeignKey
                        }
                        _ => ConstraintKind::Other,
                    };
                    Self::Constraint { kind, source }
                }
                _ => Self::Sqlite(source),
            },
            _ => Self::Sqlite(source),
        }
    }

    pub(crate) fn not_found(entity: EntityKind, id: i64) -> Self {
        Self::NotFound { entity, id }
    }
}

impl fmt::Display for DatabaseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Connection(source) => write!(f, "could not open SQLite database: {source}"),
            Self::Configuration(source) => {
                write!(f, "could not configure SQLite connection: {source}")
            }
            Self::MigrationFailed { version, source } => {
                write!(
                    f,
                    "SQLite migration {version} failed and was rolled back: {source}"
                )
            }
            Self::UnsupportedSchemaVersion { found, supported } => write!(
                f,
                "database schema version {found} is newer than supported version {supported}"
            ),
            Self::InvalidMigrationRegistry(message) => {
                write!(f, "invalid embedded migration registry: {message}")
            }
            Self::Constraint { kind, source } => {
                write!(f, "SQLite {kind:?} constraint violation: {source}")
            }
            Self::Busy(source) => {
                write!(f, "SQLite database remained busy until timeout: {source}")
            }
            Self::Corrupt(source) => {
                write!(f, "SQLite database is corrupt or not a database: {source}")
            }
            Self::NotFound { entity, id } => write!(f, "{entity:?} record {id} was not found"),
            Self::InvalidInput(message) => write!(f, "invalid database input: {message}"),
            Self::Sqlite(source) => write!(f, "SQLite operation failed: {source}"),
        }
    }
}

impl Error for DatabaseError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Connection(source)
            | Self::Configuration(source)
            | Self::MigrationFailed { source, .. }
            | Self::Constraint { source, .. }
            | Self::Busy(source)
            | Self::Corrupt(source)
            | Self::Sqlite(source) => Some(source),
            Self::UnsupportedSchemaVersion { .. }
            | Self::InvalidMigrationRegistry(_)
            | Self::NotFound { .. }
            | Self::InvalidInput(_) => None,
        }
    }
}

impl From<SqliteError> for DatabaseError {
    fn from(value: SqliteError) -> Self {
        Self::from_sqlite(value)
    }
}
