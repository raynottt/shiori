use std::{
    error::Error,
    fmt,
    time::{SystemTime, UNIX_EPOCH},
};

use rusqlite::{
    Result as SqlResult,
    types::{FromSql, FromSqlError, FromSqlResult, ToSql, ToSqlOutput, ValueRef},
};

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct InvalidId(pub i64);

impl fmt::Display for InvalidId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "database identifiers must be positive; received {}",
            self.0
        )
    }
}

impl Error for InvalidId {}

macro_rules! database_id {
    ($name:ident) => {
        #[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
        pub struct $name(i64);

        impl $name {
            pub fn new(value: i64) -> Result<Self, InvalidId> {
                if value > 0 {
                    Ok(Self(value))
                } else {
                    Err(InvalidId(value))
                }
            }

            pub const fn get(self) -> i64 {
                self.0
            }
        }

        impl TryFrom<i64> for $name {
            type Error = InvalidId;
            fn try_from(value: i64) -> Result<Self, Self::Error> {
                Self::new(value)
            }
        }

        impl From<$name> for i64 {
            fn from(value: $name) -> Self {
                value.0
            }
        }

        impl ToSql for $name {
            fn to_sql(&self) -> SqlResult<ToSqlOutput<'_>> {
                Ok(ToSqlOutput::from(self.0))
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

database_id!(GameId);
database_id!(CollectionId);
database_id!(ModId);
database_id!(AssetId);
database_id!(TagId);

/// UTC Unix timestamp represented as milliseconds since 1970-01-01T00:00:00Z.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct UtcTimestamp(i64);

impl UtcTimestamp {
    pub const fn from_unix_millis(value: i64) -> Self {
        Self(value)
    }

    pub const fn as_unix_millis(self) -> i64 {
        self.0
    }

    pub fn now() -> Result<Self, TimestampError> {
        let elapsed = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|_| TimestampError::BeforeUnixEpoch)?;
        let millis = i64::try_from(elapsed.as_millis()).map_err(|_| TimestampError::OutOfRange)?;
        Ok(Self(millis))
    }

    pub fn to_system_time(self) -> Result<SystemTime, TimestampError> {
        if self.0 >= 0 {
            UNIX_EPOCH
                .checked_add(std::time::Duration::from_millis(self.0 as u64))
                .ok_or(TimestampError::OutOfRange)
        } else {
            UNIX_EPOCH
                .checked_sub(std::time::Duration::from_millis(self.0.unsigned_abs()))
                .ok_or(TimestampError::OutOfRange)
        }
    }
}

impl ToSql for UtcTimestamp {
    fn to_sql(&self) -> SqlResult<ToSqlOutput<'_>> {
        Ok(ToSqlOutput::from(self.0))
    }
}

impl FromSql for UtcTimestamp {
    fn column_result(value: ValueRef<'_>) -> FromSqlResult<Self> {
        Ok(Self(i64::column_result(value)?))
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TimestampError {
    BeforeUnixEpoch,
    OutOfRange,
}

impl fmt::Display for TimestampError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BeforeUnixEpoch => f.write_str("system clock is before the Unix epoch"),
            Self::OutOfRange => {
                f.write_str("timestamp is outside the representable system time range")
            }
        }
    }
}

impl Error for TimestampError {}

#[cfg(test)]
mod tests {
    use super::*;
    use rusqlite::Connection;

    #[test]
    fn ids_reject_non_positive_values_and_round_trip_through_sqlite() {
        assert!(GameId::try_from(1).is_ok());
        assert!(GameId::try_from(0).is_err());
        assert!(GameId::try_from(-1).is_err());

        let connection = Connection::open_in_memory().expect("in-memory SQLite connection");
        let id = GameId::new(42).expect("positive id");
        let round_trip: GameId = connection
            .query_row("SELECT ?1", [id], |row| row.get(0))
            .expect("typed id round trip");
        assert_eq!(id, round_trip);
    }

    #[test]
    fn timestamp_round_trips_and_reports_out_of_range_system_time() {
        let timestamp = UtcTimestamp::from_unix_millis(1_700_000_000_123);
        let system_time = timestamp.to_system_time().expect("valid system time");
        assert_eq!(
            UtcTimestamp::from_unix_millis(
                system_time
                    .duration_since(UNIX_EPOCH)
                    .expect("after epoch")
                    .as_millis() as i64
            ),
            timestamp
        );
        assert_eq!(
            UtcTimestamp::from_unix_millis(i64::MAX).to_system_time(),
            Err(TimestampError::OutOfRange)
        );
    }
}
