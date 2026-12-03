mod connection;
mod error;
mod ids;
mod migrations;
mod models;
mod repositories;
mod storage_repository;

#[cfg(test)]
mod tests;

use std::path::Path;

use rusqlite::Connection;

pub use connection::{BUSY_TIMEOUT_MS, ConnectionDiagnostics, WAL_AUTOCHECKPOINT_PAGES};
pub use error::{ConstraintKind, DatabaseError, EntityKind};
pub use ids::{
    AssetId, CollectionId, GameId, InvalidId, ModId, TagId, TimestampError, UtcTimestamp,
};
pub use migrations::LATEST_SCHEMA_VERSION;
pub use models::{
    Collection, CollectionMembership, CollectionSummary, CollectionUpdate, Game, GameSummary,
    GameUpdate, ModRecord, ModSummary, ModUpdate, NewCollection, NewGame, NewMod, Setting, Tag,
};
pub use repositories::{
    CollectionMembershipRepository, CollectionRepository, GameRepository, MAX_QUERY_LIMIT,
    MAX_SETTING_BYTES, ModRepository, SettingsRepository, TagRepository, normalize_tag_name,
};
pub use storage_repository::{
    AssetRole, ImportJob, ImportJobState, NewImportJob, RelocationJournal, StorageRepository,
    StoredAsset, StoredAssetState,
};

/// Owns one configured SQLite connection. It is deliberately neither global nor pooled.
pub struct Database {
    connection: Connection,
    diagnostics: ConnectionDiagnostics,
}

impl Database {
    /// Opens a file-backed SQLite database, configures WAL and verifies connection PRAGMAs.
    /// Schema migrations are explicit; call migrate() before repository access.
    pub fn open(path: impl AsRef<Path>) -> Result<Self, DatabaseError> {
        let (connection, diagnostics) = connection::open_file(path.as_ref())?;
        Ok(Self {
            connection,
            diagnostics,
        })
    }

    /// Opens an isolated in-memory SQLite database for tests and ephemeral use.
    pub fn open_in_memory() -> Result<Self, DatabaseError> {
        let (connection, diagnostics) = connection::open_memory()?;
        Ok(Self {
            connection,
            diagnostics,
        })
    }

    /// Applies all embedded migrations in order. Each migration and its user_version update
    /// is committed atomically; calling this more than once is safe.
    pub fn migrate(&mut self) -> Result<(), DatabaseError> {
        migrations::migrate_connection(&mut self.connection)
    }

    pub fn schema_version(&self) -> Result<i64, DatabaseError> {
        self.connection
            .pragma_query_value(None, "user_version", |row| row.get(0))
            .map_err(DatabaseError::from_sqlite)
    }

    pub fn diagnostics(&self) -> &ConnectionDiagnostics {
        &self.diagnostics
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

    pub fn memberships(&self) -> CollectionMembershipRepository<'_> {
        CollectionMembershipRepository::new(&self.connection)
    }

    pub fn tags(&self) -> TagRepository<'_> {
        TagRepository::new(&self.connection)
    }

    pub fn settings(&self) -> SettingsRepository<'_> {
        SettingsRepository::new(&self.connection)
    }

    /// Provides the storage journal and asset metadata repositories over this owned connection.
    pub fn storage(&self) -> StorageRepository<'_> {
        StorageRepository::new(&self.connection)
    }
}
