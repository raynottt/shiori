use std::{
    error::Error,
    fmt,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use rusqlite::{
    types::{FromSql, FromSqlError, FromSqlResult, ToSqlOutput, ValueRef},
    ToSql,
};

use super::DatabaseError;

/// Error for an invalid database identifier.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct IdentifierError {
    pub value: i64,
}

impl fmt::Display for IdentifierError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "database identifiers must be positive; received {}", self.value)
    }
}

impl Error for IdentifierError {}

macro_rules! define_id {
    ($name:ident) => {
        #[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
        pub struct $name(i64);

        impl $name {
            pub fn new(value: i64) -> Result<Self, IdentifierError> {
                if value > 0 {
                    Ok(Self(value))
                } else {
                    Err(IdentifierError { value })
                }
            }

            pub const fn get(self) -> i64 {
                self.0
            }
        }

        impl TryFrom<i64> for $name {
            type Error = IdentifierError;

            fn try_from(value: i64) -> Result<Self, Self::Error> {
                Self::new(value)
            }
        }

        impl ToSql for $name {
            fn to_sql(&self) -> rusqlite::Result<ToSqlOutput<'_>> {
                self.0.to_sql()
            }
        }

        impl FromSql for $name {
            fn column_result(value: ValueRef<'_>) -> FromSqlResult<Self> {
                let raw = i64::column_result(value)?;
                Self::new(raw).map_err(|_| FromSqlError::OutOfRange(raw))
            }
        }
    };
}

define_id!(GameId);
define_id!(CollectionId);
define_id!(ModId);
define_id!(AssetId);
define_id!(TagId);

/// UTC Unix time in milliseconds, stored as SQLite INTEGER.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct Timestamp(i64);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TimestampError;

impl fmt::Display for TimestampError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("timestamp is outside the supported SystemTime range")
    }
}

impl Error for TimestampError {}

impl Timestamp {
    pub const fn from_unix_millis(value: i64) -> Self {
        Self(value)
    }

    pub const fn unix_millis(self) -> i64 {
        self.0
    }

    pub fn now() -> Result<Self, TimestampError> {
        Self::from_system_time(SystemTime::now())
    }

    pub fn from_system_time(value: SystemTime) -> Result<Self, TimestampError> {
        let millis = match value.duration_since(UNIX_EPOCH) {
            Ok(duration) => i128::try_from(duration.as_millis()).map_err(|_| TimestampError)?,
            Err(error) => {
                let magnitude =
                    i128::try_from(error.duration().as_millis()).map_err(|_| TimestampError)?;
                -magnitude
            }
        };
        i64::try_from(millis).map(Self).map_err(|_| TimestampError)
    }

    pub fn to_system_time(self) -> Result<SystemTime, TimestampError> {
        if self.0 >= 0 {
            UNIX_EPOCH
                .checked_add(Duration::from_millis(self.0 as u64))
                .ok_or(TimestampError)
        } else {
            UNIX_EPOCH
                .checked_sub(Duration::from_millis(self.0.unsigned_abs()))
                .ok_or(TimestampError)
        }
    }
}

impl ToSql for Timestamp {
    fn to_sql(&self) -> rusqlite::Result<ToSqlOutput<'_>> {
        self.0.to_sql()
    }
}

impl FromSql for Timestamp {
    fn column_result(value: ValueRef<'_>) -> FromSqlResult<Self> {
        i64::column_result(value).map(Self)
    }
}

/// Bounded limit for catalogue queries. No list repository exposes an unbounded read.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PageLimit(u32);

impl PageLimit {
    pub const DEFAULT: Self = Self(50);
    pub const MAX: u32 = 500;

    pub fn new(value: u32) -> Result<Self, DatabaseError> {
        if (1..=Self::MAX).contains(&value) {
            Ok(Self(value))
        } else {
            Err(DatabaseError::InvalidInput(format!(
                "query limit must be between 1 and {}",
                Self::MAX
            )))
        }
    }

    pub const fn get(self) -> u32 {
        self.0
    }
}

impl Default for PageLimit {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// Exactly 32 bytes of BLAKE3 digest. This type performs no hashing or file IO.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct ContentHash([u8; 32]);

impl ContentHash {
    pub const fn from_bytes(bytes: [u8; 32]) -> Self {
        Self(bytes)
    }

    pub const fn as_bytes(&self) -> &[u8; 32] {
        &self.0
    }

    pub fn from_slice(bytes: &[u8]) -> Result<Self, DatabaseError> {
        let value: [u8; 32] = bytes.try_into().map_err(|_| {
            DatabaseError::InvalidInput("BLAKE3 content hashes must be exactly 32 bytes".into())
        })?;
        Ok(Self(value))
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AssetState {
    Staging,
    Available,
    Missing,
    Quarantined,
    PendingDelete,
}

impl AssetState {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Staging => "staging",
            Self::Available => "available",
            Self::Missing => "missing",
            Self::Quarantined => "quarantined",
            Self::PendingDelete => "pending_delete",
        }
    }

    pub fn parse(value: &str) -> Result<Self, DatabaseError> {
        match value {
            "staging" => Ok(Self::Staging),
            "available" => Ok(Self::Available),
            "missing" => Ok(Self::Missing),
            "quarantined" => Ok(Self::Quarantined),
            "pending_delete" => Ok(Self::PendingDelete),
            _ => Err(DatabaseError::InvalidInput(format!("unknown asset state: {value}"))),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ImportJobState {
    Queued,
    Copying,
    Hashed,
    Staged,
    Finalizing,
    Committed,
    Cancelled,
    Failed,
    NeedsRecovery,
}

impl ImportJobState {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Queued => "queued",
            Self::Copying => "copying",
            Self::Hashed => "hashed",
            Self::Staged => "staged",
            Self::Finalizing => "finalizing",
            Self::Committed => "committed",
            Self::Cancelled => "cancelled",
            Self::Failed => "failed",
            Self::NeedsRecovery => "needs_recovery",
        }
    }

    pub fn parse(value: &str) -> Result<Self, DatabaseError> {
        match value {
            "queued" => Ok(Self::Queued),
            "copying" => Ok(Self::Copying),
            "hashed" => Ok(Self::Hashed),
            "staged" => Ok(Self::Staged),
            "finalizing" => Ok(Self::Finalizing),
            "committed" => Ok(Self::Committed),
            "cancelled" => Ok(Self::Cancelled),
            "failed" => Ok(Self::Failed),
            "needs_recovery" => Ok(Self::NeedsRecovery),
            _ => Err(DatabaseError::InvalidInput(format!("unknown import state: {value}"))),
        }
    }
}

/// Application-supplied import operation key; it is not a catalogue entity ID.
#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub struct ImportOperationId(String);

impl ImportOperationId {
    pub fn new(value: impl Into<String>) -> Result<Self, DatabaseError> {
        let value = value.into();
        if value.trim().is_empty() {
            return Err(DatabaseError::InvalidInput(
                "import operation identifier must not be empty".into(),
            ));
        }
        Ok(Self(value))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Deterministic tag key policy:
/// trim ends, collapse internal Unicode whitespace to one ASCII space,
/// then apply Rust Unicode lowercase mapping. No Unicode normalization or
/// locale-dependent casing is performed.
pub fn normalize_tag(value: &str) -> Result<String, DatabaseError> {
    let mut normalized = String::with_capacity(value.len());
    let mut pending_space = false;

    for character in value.chars() {
        if character.is_whitespace() {
            pending_space = !normalized.is_empty();
            continue;
        }

        if pending_space {
            normalized.push(' ');
            pending_space = false;
        }
        normalized.extend(character.to_lowercase());
    }

    if normalized.is_empty() {
        Err(DatabaseError::InvalidInput(
            "tag name must contain a non-whitespace character".into(),
        ))
    } else {
        Ok(normalized)
    }
}
