use rusqlite::{
    Connection, OptionalExtension, Row, params,
    types::{FromSqlConversionFailure, Type},
};

use super::{
    AssetId, AssetState, CollectionId, ContentHash, DatabaseError, GameId, ImportJobState,
    ImportOperationId, ModId, PageLimit, TagId, Timestamp, normalize_tag,
};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GameRecord {
    pub id: GameId,
    pub name: String,
    pub slug: String,
    pub description: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GameSummary {
    pub id: GameId,
    pub name: String,
    pub slug: String,
    pub updated_at: Timestamp,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CollectionRecord {
    pub id: CollectionId,
    pub game_id: GameId,
    pub name: String,
    pub description: Option<String>,
    pub sort_order: i64,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ModRecord {
    pub id: ModId,
    pub game_id: GameId,
    pub name: String,
    pub description: Option<String>,
    pub source_url: Option<String>,
    pub source_name: Option<String>,
    pub version: Option<String>,
    pub author: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ModSummary {
    pub id: ModId,
    pub game_id: GameId,
    pub name: String,
    pub author: Option<String>,
    pub version: Option<String>,
    pub updated_at: Timestamp,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CollectionModRecord {
    pub mod_summary: ModSummary,
    pub sort_order: i64,
    pub added_at: Timestamp,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TagRecord {
    pub id: TagId,
    pub name: String,
    pub normalized: String,
    pub created_at: Timestamp,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SettingRecord {
    pub key: String,
    pub value_json: String,
    pub updated_at: Timestamp,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StoredAssetRecord {
    pub id: AssetId,
    pub content_hash: ContentHash,
    pub byte_size: i64,
    pub relative_path: String,
    pub state: AssetState,
    pub created_at: Timestamp,
    pub verified_at: Option<Timestamp>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NewImportJob<'a> {
    pub id: &'a ImportOperationId,
    pub state: ImportJobState,
    pub source_path: &'a str,
    pub staging_path: Option<&'a str>,
    pub expected_hash: Option<ContentHash>,
    pub byte_size: Option<i64>,
    pub resulting_asset_id: Option<AssetId>,
    pub error_code: Option<&'a str>,
    pub error_detail: Option<&'a str>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ImportJobRecord {
    pub id: String,
    pub state: ImportJobState,
    pub source_path: String,
    pub staging_path: Option<String>,
    pub expected_hash: Option<ContentHash>,
    pub byte_size: Option<i64>,
    pub resulting_asset_id: Option<AssetId>,
    pub error_code: Option<String>,
    pub error_detail: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

fn require_nonblank(field: &'static str, value: &str) -> Result<(), DatabaseError> {
    if value.trim().is_empty() {
        Err(DatabaseError::InvalidInput(format!("{field} must not be empty")))
    } else {
        Ok(())
    }
}

fn map_game(row: &Row<'_>) -> rusqlite::Result<GameRecord> {
    Ok(GameRecord {
        id: row.get(0)?,
        name: row.get(1)?,
        slug: row.get(2)?,
        description: row.get(3)?,
        created_at: row.get(4)?,
        updated_at: row.get(5)?,
    })
}

fn map_collection(row: &Row<'_>) -> rusqlite::Result<CollectionRecord> {
    Ok(CollectionRecord {
        id: row.get(0)?,
        game_id: row.get(1)?,
        name: row.get(2)?,
        description: row.get(3)?,
        sort_order: row.get(4)?,
        created_at: row.get(5)?,
        updated_at: row.get(6)?,
    })
}

fn map_mod(row: &Row<'_>) -> rusqlite::Result<ModRecord> {
    Ok(ModRecord {
        id: row.get(0)?,
        game_id: row.get(1)?,
        name: row.get(2)?,
        description: row.get(3)?,
        source_url: row.get(4)?,
        source_name: row.get(5)?,
        version: row.get(6)?,
        author: row.get(7)?,
        created_at: row.get(8)?,
        updated_at: row.get(9)?,
    })
}

fn map_mod_summary(row: &Row<'_>) -> rusqlite::Result<ModSummary> {
    Ok(ModSummary {
        id: row.get(0)?,
        game_id: row.get(1)?,
        name: row.get(2)?,
        author: row.get(3)?,
        version: row.get(4)?,
        updated_at: row.get(5)?,
    })
}

fn map_tag(row: &Row<'_>) -> rusqlite::Result<TagRecord> {
    Ok(TagRecord {
        id: row.get(0)?,
        name: row.get(1)?,
        normalized: row.get(2)?,
        created_at: row.get(3)?,
    })
}

fn map_asset(row: &Row<'_>) -> rusqlite::Result<StoredAssetRecord> {
    let bytes: Vec<u8> = row.get(1)?;
    let content_hash = ContentHash::from_slice(&bytes)
        .map_err(|error| FromSqlConversionFailure(1, Type::Blob, Box::new(error)))?;
    let state_value: String = row.get(4)?;
    let state = AssetState::parse(&state_value)
        .map_err(|error| FromSqlConversionFailure(4, Type::Text, Box::new(error)))?;

    Ok(StoredAssetRecord {
        id: row.get(0)?,
        content_hash,
        byte_size: row.get(2)?,
        relative_path: row.get(3)?,
        state,
        created_at: row.get(5)?,
        verified_at: row.get(6)?,
    })
}

fn map_import_job(row: &Row<'_>) -> rusqlite::Result<ImportJobRecord> {
    let state_value: String = row.get(1)?;
    let state = ImportJobState::parse(&state_value)
        .map_err(|error| FromSqlConversionFailure(1, Type::Text, Box::new(error)))?;
    let hash_bytes: Option<Vec<u8>> = row.get(4)?;
    let expected_hash = hash_bytes
        .as_deref()
        .map(ContentHash::from_slice)
        .transpose()
        .map_err(|error| FromSqlConversionFailure(4, Type::Blob, Box::new(error)))?;

    Ok(ImportJobRecord {
        id: row.get(0)?,
        state,
        source_path: row.get(2)?,
        staging_path: row.get(3)?,
        expected_hash,
        byte_size: row.get(5)?,
        resulting_asset_id: row.get(6)?,
        error_code: row.get(7)?,
        error_detail: row.get(8)?,
        created_at: row.get(9)?,
        updated_at: row.get(10)?,
    })
}

pub struct GameRepository<'a> {
    connection: &'a Connection,
}

impl<'a> GameRepository<'a> {
    pub(crate) const fn new(connection: &'a Connection) -> Self {
        Self { connection }
    }

    pub fn insert(
        &self,
        name: &str,
        slug: &str,
        description: Option<&str>,
        now: Timestamp,
    ) -> Result<GameId, DatabaseError> {
        require_nonblank("game name", name)?;
        require_nonblank("game slug", slug)?;
        self.connection
            .execute(
                "INSERT INTO games (name, slug, description, created_at, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?4)",
                params![name, slug, description, now],
            )
            .map_err(DatabaseError::from_sql)?;
        GameId::new(self.connection.last_insert_rowid())
            .map_err(|error| DatabaseError::InvalidInput(error.to_string()))
    }

    pub fn get(&self, id: GameId) -> Result<Option<GameRecord>, DatabaseError> {
        self.connection
            .query_row(
                "SELECT id, name, slug, description, created_at, updated_at
                 FROM games WHERE id = ?1",
                [id],
                map_game,
            )
            .optional()
            .map_err(DatabaseError::from_sql)
    }

    pub fn list_summaries(&self, limit: PageLimit) -> Result<Vec<GameSummary>, DatabaseError> {
        let mut statement = self
            .connection
            .prepare(
                "SELECT id, name, slug, updated_at FROM games
                 ORDER BY name COLLATE NOCASE, id LIMIT ?1",
            )
            .map_err(DatabaseError::from_sql)?;
        let rows = statement
            .query_map([limit.get()], |row| {
                Ok(GameSummary {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    slug: row.get(2)?,
                    updated_at: row.get(3)?,
                })
            })
            .map_err(DatabaseError::from_sql)?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(DatabaseError::from_sql)
    }

    pub fn update(
        &self,
        id: GameId,
        name: &str,
        slug: &str,
        description: Option<&str>,
        updated_at: Timestamp,
    ) -> Result<(), DatabaseError> {
        require_nonblank("game name", name)?;
        require_nonblank("game slug", slug)?;
        let changed = self
            .connection
            .execute(
                "UPDATE games SET name = ?1, slug = ?2, description = ?3, updated_at = ?4
                 WHERE id = ?5",
                params![name, slug, description, updated_at, id],
            )
            .map_err(DatabaseError::from_sql)?;
        if changed == 0 {
            return Err(DatabaseError::NotFound {
                entity: "game",
                id: id.get(),
            });
        }
        Ok(())
    }

    /// SQLite RESTRICT preserves games that still own collections or mods.
    pub fn delete(&self, id: GameId) -> Result<(), DatabaseError> {
        let changed = self
            .connection
            .execute("DELETE FROM games WHERE id = ?1", [id])
            .map_err(DatabaseError::from_sql)?;
        if changed == 0 {
            return Err(DatabaseError::NotFound {
                entity: "game",
                id: id.get(),
            });
        }
        Ok(())
    }
}

pub struct CollectionRepository<'a> {
    connection: &'a Connection,
}

impl<'a> CollectionRepository<'a> {
    pub(crate) const fn new(connection: &'a Connection) -> Self {
        Self { connection }
    }

    pub fn insert(
        &self,
        game_id: GameId,
        name: &str,
        description: Option<&str>,
        sort_order: i64,
        now: Timestamp,
    ) -> Result<CollectionId, DatabaseError> {
        require_nonblank("collection name", name)?;
        self.connection
            .execute(
                "INSERT INTO collections (game_id, name, description, sort_order, created_at, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?5)",
                params![game_id, name, description, sort_order, now],
            )
            .map_err(DatabaseError::from_sql)?;
        CollectionId::new(self.connection.last_insert_rowid())
            .map_err(|error| DatabaseError::InvalidInput(error.to_string()))
    }

    pub fn get(&self, id: CollectionId) -> Result<Option<CollectionRecord>, DatabaseError> {
        self.connection
            .query_row(
                "SELECT id, game_id, name, description, sort_order, created_at, updated_at
                 FROM collections WHERE id = ?1",
                [id],
                map_collection,
            )
            .optional()
            .map_err(DatabaseError::from_sql)
    }

    pub fn list_for_game(
        &self,
        game_id: GameId,
        limit: PageLimit,
    ) -> Result<Vec<CollectionRecord>, DatabaseError> {
        let mut statement = self
            .connection
            .prepare(
                "SELECT id, game_id, name, description, sort_order, created_at, updated_at
                 FROM collections WHERE game_id = ?1
                 ORDER BY sort_order, name COLLATE NOCASE, id LIMIT ?2",
            )
            .map_err(DatabaseError::from_sql)?;
        let rows = statement
            .query_map(params![game_id, limit.get()], map_collection)
            .map_err(DatabaseError::from_sql)?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(DatabaseError::from_sql)
    }

    pub fn update(
        &self,
        id: CollectionId,
        name: &str,
        description: Option<&str>,
        sort_order: i64,
        updated_at: Timestamp,
    ) -> Result<(), DatabaseError> {
        require_nonblank("collection name", name)?;
        let changed = self
            .connection
            .execute(
                "UPDATE collections SET name = ?1, description = ?2, sort_order = ?3, updated_at = ?4
                 WHERE id = ?5",
                params![name, description, sort_order, updated_at, id],
            )
            .map_err(DatabaseError::from_sql)?;
        if changed == 0 {
            return Err(DatabaseError::NotFound {
                entity: "collection",
                id: id.get(),
            });
        }
        Ok(())
    }

    /// Membership rows cascade away; game and mod rows are not owned by a collection.
    pub fn delete(&self, id: CollectionId) -> Result<(), DatabaseError> {
        let changed = self
            .connection
            .execute("DELETE FROM collections WHERE id = ?1", [id])
            .map_err(DatabaseError::from_sql)?;
        if changed == 0 {
            return Err(DatabaseError::NotFound {
                entity: "collection",
                id: id.get(),
            });
        }
        Ok(())
    }
}

pub struct ModRepository<'a> {
    connection: &'a Connection,
}

impl<'a> ModRepository<'a> {
    pub(crate) const fn new(connection: &'a Connection) -> Self {
        Self { connection }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn insert(
        &self,
        game_id: GameId,
        name: &str,
        description: Option<&str>,
        source_url: Option<&str>,
        source_name: Option<&str>,
        version: Option<&str>,
        author: Option<&str>,
        now: Timestamp,
    ) -> Result<ModId, DatabaseError> {
        require_nonblank("mod name", name)?;
        self.connection
            .execute(
                "INSERT INTO mods
                 (game_id, name, description, source_url, source_name, version, author, created_at, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?8)",
                params![game_id, name, description, source_url, source_name, version, author, now],
            )
            .map_err(DatabaseError::from_sql)?;
        ModId::new(self.connection.last_insert_rowid())
            .map_err(|error| DatabaseError::InvalidInput(error.to_string()))
    }

    pub fn get(&self, id: ModId) -> Result<Option<ModRecord>, DatabaseError> {
        self.connection
            .query_row(
                "SELECT id, game_id, name, description, source_url, source_name, version, author, created_at, updated_at
                 FROM mods WHERE id = ?1",
                [id],
                map_mod,
            )
            .optional()
            .map_err(DatabaseError::from_sql)
    }

    pub fn list_summaries_for_game(
        &self,
        game_id: GameId,
        limit: PageLimit,
    ) -> Result<Vec<ModSummary>, DatabaseError> {
        let mut statement = self
            .connection
            .prepare(
                "SELECT id, game_id, name, author, version, updated_at FROM mods
                 WHERE game_id = ?1 ORDER BY name COLLATE NOCASE, id LIMIT ?2",
            )
            .map_err(DatabaseError::from_sql)?;
        let rows = statement
            .query_map(params![game_id, limit.get()], map_mod_summary)
            .map_err(DatabaseError::from_sql)?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(DatabaseError::from_sql)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn update(
        &self,
        id: ModId,
        name: &str,
        description: Option<&str>,
        source_url: Option<&str>,
        source_name: Option<&str>,
        version: Option<&str>,
        author: Option<&str>,
        updated_at: Timestamp,
    ) -> Result<(), DatabaseError> {
        require_nonblank("mod name", name)?;
        let changed = self
            .connection
            .execute(
                "UPDATE mods SET name = ?1, description = ?2, source_url = ?3, source_name = ?4,
                 version = ?5, author = ?6, updated_at = ?7 WHERE id = ?8",
                params![name, description, source_url, source_name, version, author, updated_at, id],
            )
            .map_err(DatabaseError::from_sql)?;
        if changed == 0 {
            return Err(DatabaseError::NotFound {
                entity: "mod",
                id: id.get(),
            });
        }
        Ok(())
    }

    /// Associations cascade away; stored asset rows and physical files remain untouched.
    pub fn delete(&self, id: ModId) -> Result<(), DatabaseError> {
        let changed = self
            .connection
            .execute("DELETE FROM mods WHERE id = ?1", [id])
            .map_err(DatabaseError::from_sql)?;
        if changed == 0 {
            return Err(DatabaseError::NotFound {
                entity: "mod",
                id: id.get(),
            });
        }
        Ok(())
    }
}

pub struct CollectionMembershipRepository<'a> {
    connection: &'a Connection,
}

impl<'a> CollectionMembershipRepository<'a> {
    pub(crate) const fn new(connection: &'a Connection) -> Self {
        Self { connection }
    }

    /// The game_id inserted here comes from the mod row. The composite foreign
    /// keys independently reject a collection owned by a different game.
    pub fn add(
        &self,
        collection_id: CollectionId,
        mod_id: ModId,
        sort_order: i64,
        added_at: Timestamp,
    ) -> Result<(), DatabaseError> {
        let game_id: GameId = self
            .connection
            .query_row("SELECT game_id FROM mods WHERE id = ?1", [mod_id], |row| row.get(0))
            .optional()
            .map_err(DatabaseError::from_sql)?
            .ok_or(DatabaseError::NotFound {
                entity: "mod",
                id: mod_id.get(),
            })?;
        let collection_exists: bool = self
            .connection
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM collections WHERE id = ?1)",
                [collection_id],
                |row| row.get(0),
            )
            .map_err(DatabaseError::from_sql)?;
        if !collection_exists {
            return Err(DatabaseError::NotFound {
                entity: "collection",
                id: collection_id.get(),
            });
        }

        self.connection
            .execute(
                "INSERT INTO collection_mods (game_id, collection_id, mod_id, sort_order, added_at)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![game_id, collection_id, mod_id, sort_order, added_at],
            )
            .map_err(DatabaseError::from_sql)?;
        Ok(())
    }

    pub fn remove(
        &self,
        collection_id: CollectionId,
        mod_id: ModId,
    ) -> Result<(), DatabaseError> {
        let changed = self
            .connection
            .execute(
                "DELETE FROM collection_mods WHERE collection_id = ?1 AND mod_id = ?2",
                params![collection_id, mod_id],
            )
            .map_err(DatabaseError::from_sql)?;
        if changed == 0 {
            return Err(DatabaseError::NotFound {
                entity: "collection membership",
                id: mod_id.get(),
            });
        }
        Ok(())
    }

    pub fn contains(
        &self,
        collection_id: CollectionId,
        mod_id: ModId,
    ) -> Result<bool, DatabaseError> {
        self.connection
            .query_row(
                "SELECT EXISTS(
                    SELECT 1 FROM collection_mods WHERE collection_id = ?1 AND mod_id = ?2
                 )",
                params![collection_id, mod_id],
                |row| row.get(0),
            )
            .map_err(DatabaseError::from_sql)
    }

    pub fn list_for_collection(
        &self,
        collection_id: CollectionId,
        limit: PageLimit,
    ) -> Result<Vec<CollectionModRecord>, DatabaseError> {
        let mut statement = self
            .connection
            .prepare(
                "SELECT m.id, m.game_id, m.name, m.author, m.version, m.updated_at,
                        cm.sort_order, cm.added_at
                 FROM collection_mods cm
                 JOIN mods m ON m.id = cm.mod_id
                 WHERE cm.collection_id = ?1
                 ORDER BY cm.sort_order, m.name COLLATE NOCASE, m.id
                 LIMIT ?2",
            )
            .map_err(DatabaseError::from_sql)?;
        let rows = statement
            .query_map(params![collection_id, limit.get()], |row| {
                Ok(CollectionModRecord {
                    mod_summary: map_mod_summary(row)?,
                    sort_order: row.get(6)?,
                    added_at: row.get(7)?,
                })
            })
            .map_err(DatabaseError::from_sql)?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(DatabaseError::from_sql)
    }
}

pub struct TagRepository<'a> {
    connection: &'a Connection,
}

impl<'a> TagRepository<'a> {
    pub(crate) const fn new(connection: &'a Connection) -> Self {
        Self { connection }
    }

    /// A normalized-key collision deliberately returns the existing tag and
    /// preserves its original display spelling.
    pub fn create_or_get(
        &self,
        name: &str,
        now: Timestamp,
    ) -> Result<TagRecord, DatabaseError> {
        require_nonblank("tag name", name)?;
        let normalized = normalize_tag(name)?;
        self.connection
            .query_row(
                "INSERT INTO tags (name, normalized, created_at) VALUES (?1, ?2, ?3)
                 ON CONFLICT(normalized) DO UPDATE SET normalized = excluded.normalized
                 RETURNING id, name, normalized, created_at",
                params![name, normalized, now],
                map_tag,
            )
            .map_err(DatabaseError::from_sql)
    }

    pub fn get_by_name(&self, name: &str) -> Result<Option<TagRecord>, DatabaseError> {
        let normalized = normalize_tag(name)?;
        self.connection
            .query_row(
                "SELECT id, name, normalized, created_at FROM tags WHERE normalized = ?1",
                [normalized],
                map_tag,
            )
            .optional()
            .map_err(DatabaseError::from_sql)
    }

    pub fn attach_to_mod(&self, mod_id: ModId, tag_id: TagId) -> Result<(), DatabaseError> {
        self.connection
            .execute(
                "INSERT INTO mod_tags (mod_id, tag_id) VALUES (?1, ?2)",
                params![mod_id, tag_id],
            )
            .map_err(DatabaseError::from_sql)?;
        Ok(())
    }

    pub fn remove_from_mod(&self, mod_id: ModId, tag_id: TagId) -> Result<(), DatabaseError> {
        let changed = self
            .connection
            .execute(
                "DELETE FROM mod_tags WHERE mod_id = ?1 AND tag_id = ?2",
                params![mod_id, tag_id],
            )
            .map_err(DatabaseError::from_sql)?;
        if changed == 0 {
            return Err(DatabaseError::NotFound {
                entity: "mod-tag association",
                id: mod_id.get(),
            });
        }
        Ok(())
    }

    pub fn list_for_mod(
        &self,
        mod_id: ModId,
        limit: PageLimit,
    ) -> Result<Vec<TagRecord>, DatabaseError> {
        let mut statement = self
            .connection
            .prepare(
                "SELECT t.id, t.name, t.normalized, t.created_at
                 FROM mod_tags mt JOIN tags t ON t.id = mt.tag_id
                 WHERE mt.mod_id = ?1 ORDER BY t.normalized, t.id LIMIT ?2",
            )
            .map_err(DatabaseError::from_sql)?;
        let rows = statement
            .query_map(params![mod_id, limit.get()], map_tag)
            .map_err(DatabaseError::from_sql)?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(DatabaseError::from_sql)
    }
}

pub struct SettingsRepository<'a> {
    connection: &'a Connection,
}

impl<'a> SettingsRepository<'a> {
    pub(crate) const fn new(connection: &'a Connection) -> Self {
        Self { connection }
    }

    pub fn get(&self, key: &str) -> Result<Option<SettingRecord>, DatabaseError> {
        self.connection
            .query_row(
                "SELECT key, value_json, updated_at FROM settings WHERE key = ?1",
                [key],
                |row| {
                    Ok(SettingRecord {
                        key: row.get(0)?,
                        value_json: row.get(1)?,
                        updated_at: row.get(2)?,
                    })
                },
            )
            .optional()
            .map_err(DatabaseError::from_sql)
    }

    pub fn set(
        &self,
        key: &str,
        value_json: &str,
        updated_at: Timestamp,
    ) -> Result<(), DatabaseError> {
        require_nonblank("setting key", key)?;
        self.connection
            .execute(
                "INSERT INTO settings (key, value_json, updated_at) VALUES (?1, ?2, ?3)
                 ON CONFLICT(key) DO UPDATE SET value_json = excluded.value_json,
                                                   updated_at = excluded.updated_at",
                params![key, value_json, updated_at],
            )
            .map_err(DatabaseError::from_sql)?;
        Ok(())
    }

    pub fn remove(&self, key: &str) -> Result<bool, DatabaseError> {
        let changed = self
            .connection
            .execute("DELETE FROM settings WHERE key = ?1", [key])
            .map_err(DatabaseError::from_sql)?;
        Ok(changed != 0)
    }
}

pub struct StoredAssetRepository<'a> {
    connection: &'a Connection,
}

impl<'a> StoredAssetRepository<'a> {
    pub(crate) const fn new(connection: &'a Connection) -> Self {
        Self { connection }
    }

    /// Persists metadata only. Does not hash, inspect, create, move, or delete files.
    pub fn insert_metadata(
        &self,
        content_hash: ContentHash,
        byte_size: i64,
        relative_path: &str,
        state: AssetState,
        created_at: Timestamp,
        verified_at: Option<Timestamp>,
    ) -> Result<AssetId, DatabaseError> {
        if byte_size < 0 {
            return Err(DatabaseError::InvalidInput(
                "asset byte size must not be negative".into(),
            ));
        }
        require_nonblank("asset relative path", relative_path)?;
        self.connection
            .execute(
                "INSERT INTO stored_assets
                 (hash_algorithm, content_hash, byte_size, relative_path, state, created_at, verified_at)
                 VALUES ('blake3', ?1, ?2, ?3, ?4, ?5, ?6)",
                params![
                    content_hash.as_bytes().as_slice(),
                    byte_size,
                    relative_path,
                    state.as_str(),
                    created_at,
                    verified_at
                ],
            )
            .map_err(DatabaseError::from_sql)?;
        AssetId::new(self.connection.last_insert_rowid())
            .map_err(|error| DatabaseError::InvalidInput(error.to_string()))
    }

    pub fn get(&self, id: AssetId) -> Result<Option<StoredAssetRecord>, DatabaseError> {
        self.connection
            .query_row(
                "SELECT id, content_hash, byte_size, relative_path, state, created_at, verified_at
                 FROM stored_assets WHERE id = ?1",
                [id],
                map_asset,
            )
            .optional()
            .map_err(DatabaseError::from_sql)
    }
}

pub struct ImportJournalRepository<'a> {
    connection: &'a Connection,
}

impl<'a> ImportJournalRepository<'a> {
    pub(crate) const fn new(connection: &'a Connection) -> Self {
        Self { connection }
    }

    /// Inserts a journal record only. No import, staging, hashing, or recovery is performed.
    pub fn insert(&self, job: &NewImportJob<'_>) -> Result<(), DatabaseError> {
        require_nonblank("import source path", job.source_path)?;
        if job.byte_size.is_some_and(|size| size < 0) {
            return Err(DatabaseError::InvalidInput(
                "import byte size must not be negative".into(),
            ));
        }
        self.connection
            .execute(
                "INSERT INTO import_jobs
                 (id, state, source_path, staging_path, expected_hash, byte_size,
                  resulting_asset_id, error_code, error_detail, created_at, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
                params![
                    job.id.as_str(),
                    job.state.as_str(),
                    job.source_path,
                    job.staging_path,
                    job.expected_hash.as_ref().map(|hash| hash.as_bytes().as_slice()),
                    job.byte_size,
                    job.resulting_asset_id,
                    job.error_code,
                    job.error_detail,
                    job.created_at,
                    job.updated_at
                ],
            )
            .map_err(DatabaseError::from_sql)?;
        Ok(())
    }

    pub fn get(
        &self,
        id: &ImportOperationId,
    ) -> Result<Option<ImportJobRecord>, DatabaseError> {
        self.connection
            .query_row(
                "SELECT id, state, source_path, staging_path, expected_hash, byte_size,
                        resulting_asset_id, error_code, error_detail, created_at, updated_at
                 FROM import_jobs WHERE id = ?1",
                [id.as_str()],
                map_import_job,
            )
            .optional()
            .map_err(DatabaseError::from_sql)
    }
}
