use std::{error::Error, fmt};

use rusqlite::{Error as SqlError, ErrorCode};

/// Errors returned by the persistence boundary. SQLite causes are retained.
#[derive(Debug)]
pub enum DatabaseError {
    Open(SqlError),
    Configuration(String),
    Migration { version: u32, source: SqlError },
    UnsupportedSchemaVersion { found: u32, supported: u32 },
    Constraint(SqlError),
    Busy(SqlError),
    Corrupt(SqlError),
    NotFound { entity: &'static str, id: i64 },
    InvalidInput(String),
    Sql(SqlError),
}

impl DatabaseError {
    pub(crate) fn from_sql(error: SqlError) -> Self {
        match &error {
            SqlError::SqliteFailure(failure, _) => match failure.code {
                ErrorCode::ConstraintViolation => Self::Constraint(error),
                ErrorCode::DatabaseBusy | ErrorCode::DatabaseLocked => Self::Busy(error),
                ErrorCode::DatabaseCorrupt | ErrorCode::NotADatabase => Self::Corrupt(error),
                _ => Self::Sql(error),
            },
            _ => Self::Sql(error),
        }
    }

    pub(crate) fn from_open(error: SqlError) -> Self {
        match &error {
            SqlError::SqliteFailure(failure, _) => match failure.code {
                ErrorCode::DatabaseCorrupt | ErrorCode::NotADatabase => Self::Corrupt(error),
                ErrorCode::DatabaseBusy | ErrorCode::DatabaseLocked => Self::Busy(error),
                _ => Self::Open(error),
            },
            _ => Self::Open(error),
        }
    }
}

impl fmt::Display for DatabaseError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Open(source) => write!(formatter, "could not open SQLite database: {source}"),
            Self::Configuration(message) => write!(formatter, "database configuration failed: {message}"),
            Self::Migration { version, source } => {
                write!(formatter, "database migration {version} failed: {source}")
            }
            Self::UnsupportedSchemaVersion { found, supported } => write!(
                formatter,
                "database schema version {found} is newer than supported version {supported}"
            ),
            Self::Constraint(source) => write!(formatter, "database constraint rejected the operation: {source}"),
            Self::Busy(source) => write!(formatter, "database remained busy or locked until the timeout: {source}"),
            Self::Corrupt(source) => write!(formatter, "database is corrupt or is not a SQLite database: {source}"),
            Self::NotFound { entity, id } => write!(formatter, "{entity} record {id} was not found"),
            Self::InvalidInput(message) => write!(formatter, "invalid database input: {message}"),
            Self::Sql(source) => write!(formatter, "SQLite operation failed: {source}"),
        }
    }
}

impl Error for DatabaseError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Open(source)
            | Self::Constraint(source)
            | Self::Busy(source)
            | Self::Corrupt(source)
            | Self::Sql(source) => Some(source),
            Self::Migration { source, .. } => Some(source),
            Self::Configuration(_)
            | Self::UnsupportedSchemaVersion { .. }
            | Self::NotFound { .. }
            | Self::InvalidInput(_) => None,
        }
    }
}
