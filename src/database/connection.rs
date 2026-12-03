use std::{path::Path, time::Duration};

use rusqlite::Connection;

use super::error::DatabaseError;

pub const BUSY_TIMEOUT_MS: u32 = 3_000;
pub const WAL_AUTOCHECKPOINT_PAGES: u32 = 1_000;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ConnectionDiagnostics {
    pub sqlite_version: String,
    pub foreign_keys: bool,
    pub journal_mode: String,
    /// SQLite numeric synchronous setting: FULL is 2.
    pub synchronous: i64,
    pub busy_timeout_ms: u32,
    pub wal_autocheckpoint_pages: u32,
}

pub(crate) fn open_file(path: &Path) -> Result<(Connection, ConnectionDiagnostics), DatabaseError> {
    let connection = Connection::open(path).map_err(DatabaseError::Connection)?;
    configure(connection, true)
}

pub(crate) fn open_memory() -> Result<(Connection, ConnectionDiagnostics), DatabaseError> {
    let connection = Connection::open_in_memory().map_err(DatabaseError::Connection)?;
    configure(connection, false)
}

fn configure(
    connection: Connection,
    file_backed: bool,
) -> Result<(Connection, ConnectionDiagnostics), DatabaseError> {
    connection
        .pragma_update(None, "foreign_keys", true)
        .map_err(DatabaseError::Configuration)?;
    connection
        .busy_timeout(Duration::from_millis(u64::from(BUSY_TIMEOUT_MS)))
        .map_err(DatabaseError::Configuration)?;
    connection
        .pragma_update(None, "synchronous", 2_i64)
        .map_err(DatabaseError::Configuration)?;

    let journal_mode = if file_backed {
        connection
            .query_row("PRAGMA journal_mode = WAL", [], |row| {
                row.get::<_, String>(0)
            })
            .map_err(DatabaseError::Configuration)?
    } else {
        // SQLite in-memory databases cannot use WAL; MEMORY is their effective journal.
        connection
            .query_row("PRAGMA journal_mode = MEMORY", [], |row| {
                row.get::<_, String>(0)
            })
            .map_err(DatabaseError::Configuration)?
    };

    connection
        .pragma_update(
            None,
            "wal_autocheckpoint",
            i64::from(WAL_AUTOCHECKPOINT_PAGES),
        )
        .map_err(DatabaseError::Configuration)?;

    let diagnostics = ConnectionDiagnostics {
        sqlite_version: connection
            .query_row("SELECT sqlite_version()", [], |row| row.get(0))
            .map_err(DatabaseError::Configuration)?,
        foreign_keys: connection
            .pragma_query_value(None, "foreign_keys", |row| row.get::<_, i64>(0))
            .map_err(DatabaseError::Configuration)?
            == 1,
        journal_mode,
        synchronous: connection
            .pragma_query_value(None, "synchronous", |row| row.get(0))
            .map_err(DatabaseError::Configuration)?,
        busy_timeout_ms: connection
            .pragma_query_value(None, "busy_timeout", |row| row.get(0))
            .map_err(DatabaseError::Configuration)?,
        wal_autocheckpoint_pages: connection
            .pragma_query_value(None, "wal_autocheckpoint", |row| row.get(0))
            .map_err(DatabaseError::Configuration)?,
    };

    let expected_journal = if file_backed { "wal" } else { "memory" };
    if !diagnostics.foreign_keys
        || diagnostics.journal_mode.to_ascii_lowercase() != expected_journal
        || diagnostics.synchronous != 2
        || diagnostics.busy_timeout_ms != BUSY_TIMEOUT_MS
        || diagnostics.wal_autocheckpoint_pages != WAL_AUTOCHECKPOINT_PAGES
    {
        return Err(DatabaseError::InvalidInput(format!(
            "SQLite connection configuration did not take effect: {diagnostics:?}"
        )));
    }

    Ok((connection, diagnostics))
}
