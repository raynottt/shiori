mod error;
mod migrations;
mod repositories;
mod types;

#[cfg(test)]
mod integrity_tests;

pub use error::DatabaseError;
pub use repositories::{
    CollectionMembershipRepository, CollectionModRecord, CollectionRecord, CollectionRepository,
    GameRecord, GameRepository, GameSummary, ImportJobRecord, ImportJournalRepository, ModRecord,
    ModRepository, ModSummary, NewImportJob, SettingRecord, SettingsRepository,
    StoredAssetRecord, StoredAssetRepository, TagRecord, TagRepository,
};
pub use types::{
    AssetId, AssetState, CollectionId, ContentHash, GameId, IdentifierError, ImportJobState,
    ImportOperationId, ModId, PageLimit, TagId, Timestamp, TimestampError, normalize_tag,
};

use std::{
    path::Path,
    time::Duration,
};

use rusqlite::Connection;

use self::migrations::{SCHEMA_VERSION, migrate};

const DEFAULT_BUSY_TIMEOUT: Duration = Duration::from_millis(5_000);
const MAX_BUSY_TIMEOUT: Duration = Duration::from_secs(30);
const WAL_AUTOCHECKPOINT_PAGES: u32 = 1_000;

/// Bounded connection settings. Journal mode and durability are fixed by policy.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DatabaseConfig {
    busy_timeout: Duration,
}

impl DatabaseConfig {
    pub fn new(busy_timeout: Duration) -> Result<Self, DatabaseError> {
        if busy_timeout.is_zero() || busy_timeout > MAX_BUSY_TIMEOUT {
            return Err(DatabaseError::InvalidInput(
                "busy timeout must be greater than zero and no more than 30 seconds".into(),
            ));
        }
        Ok(Self { busy_timeout })
    }

    pub const fn busy_timeout(self) -> Duration {
        self.busy_timeout
    }
}

impl Default for DatabaseConfig {
    fn default() -> Self {
        Self {
            busy_timeout: DEFAULT_BUSY_TIMEOUT,
        }
    }
}

/// A small snapshot of effective SQLite runtime/connection settings.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DatabaseDiagnostics {
    pub sqlite_runtime_version: String,
    pub schema_version: u32,
    pub foreign_keys_enabled: bool,
    pub journal_mode: String,
    /// SQLite's numeric synchronous value; 2 means FULL.
    pub synchronous: i64,
    pub busy_timeout_ms: i64,
    pub wal_autocheckpoint_pages: i64,
}

/// Owns exactly one connection. It is not global, pooled, or wrapped in a mutex.
/// The future database worker should own this value and serialize repository calls.
pub struct Database {
    connection: Connection,
}

impl Database {
    /// Opens a file-backed database, enables WAL, and configures FULL durability.
    /// The caller owns the path and must ensure its parent directory exists.
    pub fn open(path: impl AsRef<Path>) -> Result<Self, DatabaseError> {
        Self::open_with_config(path, DatabaseConfig::default())
    }

    pub fn open_with_config(
        path: impl AsRef<Path>,
        config: DatabaseConfig,
    ) -> Result<Self, DatabaseError> {
        let connection = Connection::open(path).map_err(DatabaseError::from_open)?;
        Self::configure(connection, config, true)
    }

    /// Opens an isolated in-memory SQLite database for tests and transient tools.
    /// SQLite reports MEMORY journal mode for this connection; WAL is file-backed only.
    pub fn open_in_memory() -> Result<Self, DatabaseError> {
        Self::open_in_memory_with_config(DatabaseConfig::default())
    }

    pub fn open_in_memory_with_config(
        config: DatabaseConfig,
    ) -> Result<Self, DatabaseError> {
        let connection = Connection::open_in_memory().map_err(DatabaseError::from_open)?;
        Self::configure(connection, config, false)
    }

    fn configure(
        connection: Connection,
        config: DatabaseConfig,
        file_backed: bool,
    ) -> Result<Self, DatabaseError> {
        connection
            .busy_timeout(config.busy_timeout)
            .map_err(DatabaseError::from_sql)?;

        connection
            .pragma_update(None, "foreign_keys", "ON")
            .map_err(DatabaseError::from_sql)?;
        let foreign_keys: i64 = connection
            .pragma_query_value(None, "foreign_keys", |row| row.get(0))
            .map_err(DatabaseError::from_sql)?;
        if foreign_keys != 1 {
            return Err(DatabaseError::Configuration(
                "SQLite foreign-key enforcement did not become active".into(),
            ));
        }

        let requested_journal = if file_backed { "WAL" } else { "MEMORY" };
        connection
            .pragma_update(None, "journal_mode", requested_journal)
            .map_err(DatabaseError::from_sql)?;
        let actual_journal: String = connection
            .pragma_query_value(None, "journal_mode", |row| row.get(0))
            .map_err(DatabaseError::from_sql)?;
        if !actual_journal.eq_ignore_ascii_case(requested_journal) {
            return Err(DatabaseError::Configuration(format!(
                "requested journal mode {requested_journal}, SQLite selected {actual_journal}"
            )));
        }

        // FULL (2) asks SQLite to sync the WAL at each transaction commit.
        connection
            .pragma_update(None, "synchronous", "FULL")
            .map_err(DatabaseError::from_sql)?;
        let synchronous: i64 = connection
            .pragma_query_value(None, "synchronous", |row| row.get(0))
            .map_err(DatabaseError::from_sql)?;
        if synchronous != 2 {
            return Err(DatabaseError::Configuration(format!(
                "expected synchronous=FULL (2), received {synchronous}"
            )));
        }

        if file_backed {
            connection
                .pragma_update(None, "wal_autocheckpoint", WAL_AUTOCHECKPOINT_PAGES)
                .map_err(DatabaseError::from_sql)?;
        }

        Ok(Self { connection })
    }

    /// Applies all pending immutable migrations. Safe to call more than once.
    pub fn migrate(&mut self) -> Result<(), DatabaseError> {
        migrate(&mut self.connection)
    }

    pub fn diagnostics(&self) -> Result<DatabaseDiagnostics, DatabaseError> {
        let schema_version: u32 = self
            .connection
            .pragma_query_value(None, "user_version", |row| row.get(0))
            .map_err(DatabaseError::from_sql)?;
        let foreign_keys: i64 = self
            .connection
            .pragma_query_value(None, "foreign_keys", |row| row.get(0))
            .map_err(DatabaseError::from_sql)?;
        let journal_mode: String = self
            .connection
            .pragma_query_value(None, "journal_mode", |row| row.get(0))
            .map_err(DatabaseError::from_sql)?;
        let synchronous: i64 = self
            .connection
            .pragma_query_value(None, "synchronous", |row| row.get(0))
            .map_err(DatabaseError::from_sql)?;
        let busy_timeout_ms: i64 = self
            .connection
            .pragma_query_value(None, "busy_timeout", |row| row.get(0))
            .map_err(DatabaseError::from_sql)?;
        let wal_autocheckpoint_pages: i64 = self
            .connection
            .pragma_query_value(None, "wal_autocheckpoint", |row| row.get(0))
            .map_err(DatabaseError::from_sql)?;

        Ok(DatabaseDiagnostics {
            sqlite_runtime_version: rusqlite::version().to_owned(),
            schema_version,
            foreign_keys_enabled: foreign_keys == 1,
            journal_mode,
            synchronous,
            busy_timeout_ms,
            wal_autocheckpoint_pages,
        })
    }

    pub const fn supported_schema_version(&self) -> u32 {
        SCHEMA_VERSION
    }

    pub fn games(&self) -> GameRepository<'_> {
        GameRepository::new(&self.connection)
    }

    pub fn collections(&self) -> CollectionRepository<'_> {
        CollectionRepository::new(&self.connection)
    }

    pub fn mods(&self) -> ModRepository<'_> {
        ModRepository::new(&self.connection)
    }

    pub fn collection_memberships(&self) -> CollectionMembershipRepository<'_> {
        CollectionMembershipRepository::new(&self.connection)
    }

    pub fn tags(&self) -> TagRepository<'_> {
        TagRepository::new(&self.connection)
    }

    pub fn settings(&self) -> SettingsRepository<'_> {
        SettingsRepository::new(&self.connection)
    }

    pub fn stored_assets(&self) -> StoredAssetRepository<'_> {
        StoredAssetRepository::new(&self.connection)
    }

    pub fn import_journal(&self) -> ImportJournalRepository<'_> {
        ImportJournalRepository::new(&self.connection)
    }

    /// Consumes and closes the owned connection, preserving any close error.
    pub fn close(self) -> Result<(), DatabaseError> {
        self.connection
            .close()
            .map_err(|(_, error)| DatabaseError::from_sql(error))
    }
}

#[cfg(test)]
mod tests {
    use std::{
        fs,
        path::PathBuf,
        sync::atomic::{AtomicU64, Ordering},
        time::{Duration, Instant},
    };

    use rusqlite::Connection;

    use super::{Database, DatabaseConfig, DatabaseError, Timestamp};

    static NEXT_FILE: AtomicU64 = AtomicU64::new(0);

    fn temporary_database_path() -> PathBuf {
        let sequence = NEXT_FILE.fetch_add(1, Ordering::Relaxed);
        std::env::temp_dir().join(format!(
            "shiori-database-{}-{sequence}.sqlite",
            std::process::id()
        ))
    }

    fn remove_database_files(path: &PathBuf) {
        let _ = fs::remove_file(path);
        let _ = fs::remove_file(format!("{}-wal", path.display()));
        let _ = fs::remove_file(format!("{}-shm", path.display()));
    }

    #[test]
    fn connection_pragmas_are_effective() {
        let path = temporary_database_path();
        let database = Database::open(&path).expect("open file database");
        let diagnostics = database.diagnostics().expect("read diagnostics");
        assert!(diagnostics.foreign_keys_enabled);
        assert_eq!(diagnostics.journal_mode.to_ascii_lowercase(), "wal");
        assert_eq!(diagnostics.synchronous, 2);
        assert_eq!(diagnostics.busy_timeout_ms, 5_000);
        assert_eq!(diagnostics.wal_autocheckpoint_pages, 1_000);
        assert!(!diagnostics.sqlite_runtime_version.is_empty());
        drop(database);
        remove_database_files(&path);
    }

    #[test]
    fn in_memory_connection_enables_foreign_keys_without_claiming_wal() {
        let database = Database::open_in_memory().expect("open memory database");
        let diagnostics = database.diagnostics().expect("read diagnostics");
        assert!(diagnostics.foreign_keys_enabled);
        assert_eq!(diagnostics.journal_mode.to_ascii_lowercase(), "memory");
        assert_eq!(diagnostics.synchronous, 2);
    }

    #[test]
    fn busy_timeout_is_bounded_and_reported() {
        let path = temporary_database_path();
        let config = DatabaseConfig::new(Duration::from_millis(80)).expect("valid timeout");
        let mut database =
            Database::open_with_config(&path, config).expect("open database with custom timeout");
        database.migrate().expect("migrate database");

        let blocker = Connection::open(&path).expect("open competing connection");
        blocker
            .execute_batch("BEGIN IMMEDIATE;")
            .expect("hold writer reservation");

        let started = Instant::now();
        let error = database
            .connection
            .execute(
                "INSERT INTO games (name, slug, created_at, updated_at) VALUES ('Locked', 'locked', 1, 1)",
                [],
            )
            .expect_err("competing writer must time out");
        assert!(matches!(DatabaseError::from_sql(error), DatabaseError::Busy(_)));
        assert!(started.elapsed() >= Duration::from_millis(50));
        assert_eq!(
            database.diagnostics().expect("diagnostics").busy_timeout_ms,
            80
        );

        blocker.execute_batch("ROLLBACK;").expect("release writer lock");
        drop(blocker);
        drop(database);
        remove_database_files(&path);
    }

    #[test]
    fn invalid_timeouts_are_rejected() {
        assert!(DatabaseConfig::new(Duration::ZERO).is_err());
        assert!(DatabaseConfig::new(Duration::from_secs(31)).is_err());
    }

    #[test]
    fn timestamp_round_trips_system_time_and_negative_values() {
        let original = Timestamp::from_unix_millis(-1);
        assert_eq!(
            Timestamp::from_system_time(original.to_system_time().expect("convert time"))
                .expect("convert back"),
            original
        );
    }
}
