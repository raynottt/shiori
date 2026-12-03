use rusqlite::{Connection, OptionalExtension, Row};
use unicode_normalization::UnicodeNormalization;

use super::{
    error::{DatabaseError, EntityKind},
    ids::{CollectionId, GameId, ModId, TagId, UtcTimestamp},
    models::{
        Collection, CollectionMembership, CollectionSummary, CollectionUpdate, Game, GameSummary,
        GameUpdate, ModRecord, ModSummary, ModUpdate, NewCollection, NewGame, NewMod, Setting, Tag,
    },
};

pub const MAX_QUERY_LIMIT: usize = 200;
pub const MAX_SETTING_BYTES: usize = 65_536;
const MAX_NAME_BYTES: usize = 512;
const MAX_SLUG_BYTES: usize = 128;
const MAX_URL_BYTES: usize = 4_096;
const MAX_TEXT_BYTES: usize = 1_048_576;

pub struct GameRepository<'connection> {
    connection: &'connection Connection,
}
pub struct CollectionRepository<'connection> {
    connection: &'connection Connection,
}
pub struct ModRepository<'connection> {
    connection: &'connection Connection,
}
pub struct CollectionMembershipRepository<'connection> {
    connection: &'connection Connection,
}
pub struct TagRepository<'connection> {
    connection: &'connection Connection,
}
pub struct SettingsRepository<'connection> {
    connection: &'connection Connection,
}

impl<'connection> GameRepository<'connection> {
    pub(crate) fn new(connection: &'connection Connection) -> Self {
        Self { connection }
    }

    pub fn insert(&self, new_game: &NewGame) -> Result<Game, DatabaseError> {
        validate_required("game name", &new_game.name, MAX_NAME_BYTES)?;
        validate_required("game slug", &new_game.slug, MAX_SLUG_BYTES)?;
        validate_optional(
            "game description",
            new_game.description.as_deref(),
            MAX_TEXT_BYTES,
        )?;
        let now =
            UtcTimestamp::now().map_err(|error| DatabaseError::InvalidInput(error.to_string()))?;
        self.connection.execute(
            "INSERT INTO games (name, slug, description, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?4)",
            (&new_game.name, &new_game.slug, &new_game.description, now),
        )?;
        let id = typed_id::<GameId>(self.connection.last_insert_rowid())?;
        self.get(id)?
            .ok_or_else(|| DatabaseError::not_found(EntityKind::Game, id.get()))
    }

    pub fn get(&self, id: GameId) -> Result<Option<Game>, DatabaseError> {
        self.connection
            .query_row(
                "SELECT id, name, slug, description, created_at, updated_at
                 FROM games WHERE id = ?1",
                [id],
                map_game,
            )
            .optional()
            .map_err(DatabaseError::from_sqlite)
    }

    pub fn list_summaries(&self, limit: usize) -> Result<Vec<GameSummary>, DatabaseError> {
        let limit = query_limit(limit)?;
        let mut statement = self.connection.prepare(
            "SELECT id, name, slug, updated_at FROM games
             ORDER BY name COLLATE NOCASE ASC, id ASC LIMIT ?1",
        )?;
        let rows = statement.query_map([limit], |row| {
            Ok(GameSummary {
                id: row.get(0)?,
                name: row.get(1)?,
                slug: row.get(2)?,
                updated_at: row.get(3)?,
            })
        })?;
        rows.collect::<rusqlite::Result<Vec<_>>>()
            .map_err(DatabaseError::from_sqlite)
    }

    pub fn update(&self, id: GameId, update: &GameUpdate) -> Result<Game, DatabaseError> {
        validate_required("game name", &update.name, MAX_NAME_BYTES)?;
        validate_required("game slug", &update.slug, MAX_SLUG_BYTES)?;
        validate_optional(
            "game description",
            update.description.as_deref(),
            MAX_TEXT_BYTES,
        )?;
        let now =
            UtcTimestamp::now().map_err(|error| DatabaseError::InvalidInput(error.to_string()))?;
        let changed = self.connection.execute(
            "UPDATE games SET name = ?1, slug = ?2, description = ?3, updated_at = ?4
             WHERE id = ?5",
            (&update.name, &update.slug, &update.description, now, id),
        )?;
        if changed == 0 {
            return Err(DatabaseError::not_found(EntityKind::Game, id.get()));
        }
        self.get(id)?
            .ok_or_else(|| DatabaseError::not_found(EntityKind::Game, id.get()))
    }

    pub fn delete(&self, id: GameId) -> Result<(), DatabaseError> {
        let changed = self
            .connection
            .execute("DELETE FROM games WHERE id = ?1", [id])?;
        if changed == 0 {
            return Err(DatabaseError::not_found(EntityKind::Game, id.get()));
        }
        Ok(())
    }
}

impl<'connection> CollectionRepository<'connection> {
    pub(crate) fn new(connection: &'connection Connection) -> Self {
        Self { connection }
    }

    pub fn insert(&self, new_collection: &NewCollection) -> Result<Collection, DatabaseError> {
        validate_required("collection name", &new_collection.name, MAX_NAME_BYTES)?;
        validate_optional(
            "collection description",
            new_collection.description.as_deref(),
            MAX_TEXT_BYTES,
        )?;
        let now =
            UtcTimestamp::now().map_err(|error| DatabaseError::InvalidInput(error.to_string()))?;
        self.connection.execute(
            "INSERT INTO collections (game_id, name, description, sort_order, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?5)",
            (new_collection.game_id, &new_collection.name, &new_collection.description,
             new_collection.sort_order, now),
        )?;
        let id = typed_id::<CollectionId>(self.connection.last_insert_rowid())?;
        self.get(id)?
            .ok_or_else(|| DatabaseError::not_found(EntityKind::Collection, id.get()))
    }

    pub fn get(&self, id: CollectionId) -> Result<Option<Collection>, DatabaseError> {
        self.connection
            .query_row(
                "SELECT id, game_id, name, description, sort_order, created_at, updated_at
                 FROM collections WHERE id = ?1",
                [id],
                map_collection,
            )
            .optional()
            .map_err(DatabaseError::from_sqlite)
    }

    pub fn list_for_game(
        &self,
        game_id: GameId,
        limit: usize,
    ) -> Result<Vec<CollectionSummary>, DatabaseError> {
        let limit = query_limit(limit)?;
        let mut statement = self.connection.prepare(
            "SELECT id, game_id, name, sort_order, updated_at FROM collections
             WHERE game_id = ?1 ORDER BY sort_order ASC, name COLLATE NOCASE ASC, id ASC LIMIT ?2",
        )?;
        let rows = statement.query_map((game_id, limit), |row| {
            Ok(CollectionSummary {
                id: row.get(0)?,
                game_id: row.get(1)?,
                name: row.get(2)?,
                sort_order: row.get(3)?,
                updated_at: row.get(4)?,
            })
        })?;
        rows.collect::<rusqlite::Result<Vec<_>>>()
            .map_err(DatabaseError::from_sqlite)
    }

    pub fn update(
        &self,
        id: CollectionId,
        update: &CollectionUpdate,
    ) -> Result<Collection, DatabaseError> {
        validate_required("collection name", &update.name, MAX_NAME_BYTES)?;
        validate_optional(
            "collection description",
            update.description.as_deref(),
            MAX_TEXT_BYTES,
        )?;
        let now =
            UtcTimestamp::now().map_err(|error| DatabaseError::InvalidInput(error.to_string()))?;
        let changed = self.connection.execute(
            "UPDATE collections SET name = ?1, description = ?2, sort_order = ?3, updated_at = ?4
             WHERE id = ?5",
            (
                &update.name,
                &update.description,
                update.sort_order,
                now,
                id,
            ),
        )?;
        if changed == 0 {
            return Err(DatabaseError::not_found(EntityKind::Collection, id.get()));
        }
        self.get(id)?
            .ok_or_else(|| DatabaseError::not_found(EntityKind::Collection, id.get()))
    }

    /// Removes the collection and its membership rows. Its game and mods are preserved.
    pub fn delete(&self, id: CollectionId) -> Result<(), DatabaseError> {
        let changed = self
            .connection
            .execute("DELETE FROM collections WHERE id = ?1", [id])?;
        if changed == 0 {
            return Err(DatabaseError::not_found(EntityKind::Collection, id.get()));
        }
        Ok(())
    }
}

impl<'connection> ModRepository<'connection> {
    pub(crate) fn new(connection: &'connection Connection) -> Self {
        Self { connection }
    }

    pub fn insert(&self, new_mod: &NewMod) -> Result<ModRecord, DatabaseError> {
        validate_required("mod name", &new_mod.name, MAX_NAME_BYTES)?;
        validate_optional(
            "mod description",
            new_mod.description.as_deref(),
            MAX_TEXT_BYTES,
        )?;
        validate_optional("source URL", new_mod.source_url.as_deref(), MAX_URL_BYTES)?;
        validate_optional(
            "source name",
            new_mod.source_name.as_deref(),
            MAX_NAME_BYTES,
        )?;
        validate_optional("mod version", new_mod.version.as_deref(), MAX_NAME_BYTES)?;
        validate_optional("mod author", new_mod.author.as_deref(), MAX_NAME_BYTES)?;
        let now =
            UtcTimestamp::now().map_err(|error| DatabaseError::InvalidInput(error.to_string()))?;
        self.connection.execute(
            "INSERT INTO mods (game_id, name, description, source_url, source_name, version, author, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?8)",
            (new_mod.game_id, &new_mod.name, &new_mod.description, &new_mod.source_url,
             &new_mod.source_name, &new_mod.version, &new_mod.author, now),
        )?;
        let id = typed_id::<ModId>(self.connection.last_insert_rowid())?;
        self.get(id)?
            .ok_or_else(|| DatabaseError::not_found(EntityKind::Mod, id.get()))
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
            .map_err(DatabaseError::from_sqlite)
    }

    pub fn list_summaries_for_game(
        &self,
        game_id: GameId,
        limit: usize,
    ) -> Result<Vec<ModSummary>, DatabaseError> {
        let limit = query_limit(limit)?;
        let mut statement = self.connection.prepare(
            "SELECT id, game_id, name, version, author, updated_at FROM mods
             WHERE game_id = ?1 ORDER BY name COLLATE NOCASE ASC, id ASC LIMIT ?2",
        )?;
        let rows = statement.query_map((game_id, limit), |row| {
            Ok(ModSummary {
                id: row.get(0)?,
                game_id: row.get(1)?,
                name: row.get(2)?,
                version: row.get(3)?,
                author: row.get(4)?,
                updated_at: row.get(5)?,
            })
        })?;
        rows.collect::<rusqlite::Result<Vec<_>>>()
            .map_err(DatabaseError::from_sqlite)
    }

    pub fn update(&self, id: ModId, update: &ModUpdate) -> Result<ModRecord, DatabaseError> {
        validate_required("mod name", &update.name, MAX_NAME_BYTES)?;
        validate_optional(
            "mod description",
            update.description.as_deref(),
            MAX_TEXT_BYTES,
        )?;
        validate_optional("source URL", update.source_url.as_deref(), MAX_URL_BYTES)?;
        validate_optional("source name", update.source_name.as_deref(), MAX_NAME_BYTES)?;
        validate_optional("mod version", update.version.as_deref(), MAX_NAME_BYTES)?;
        validate_optional("mod author", update.author.as_deref(), MAX_NAME_BYTES)?;
        let now =
            UtcTimestamp::now().map_err(|error| DatabaseError::InvalidInput(error.to_string()))?;
        let changed = self.connection.execute(
            "UPDATE mods SET name = ?1, description = ?2, source_url = ?3, source_name = ?4,
             version = ?5, author = ?6, updated_at = ?7 WHERE id = ?8",
            (
                &update.name,
                &update.description,
                &update.source_url,
                &update.source_name,
                &update.version,
                &update.author,
                now,
                id,
            ),
        )?;
        if changed == 0 {
            return Err(DatabaseError::not_found(EntityKind::Mod, id.get()));
        }
        self.get(id)?
            .ok_or_else(|| DatabaseError::not_found(EntityKind::Mod, id.get()))
    }

    /// Deletes catalogue metadata and link rows, never the referenced stored asset records/files.
    pub fn delete(&self, id: ModId) -> Result<(), DatabaseError> {
        let changed = self
            .connection
            .execute("DELETE FROM mods WHERE id = ?1", [id])?;
        if changed == 0 {
            return Err(DatabaseError::not_found(EntityKind::Mod, id.get()));
        }
        Ok(())
    }
}

impl<'connection> CollectionMembershipRepository<'connection> {
    pub(crate) fn new(connection: &'connection Connection) -> Self {
        Self { connection }
    }

    /// Inserts a membership. SQLite's composite foreign keys—not this method—enforce same-game membership.
    pub fn add(
        &self,
        collection_id: CollectionId,
        mod_id: ModId,
        sort_order: i64,
    ) -> Result<(), DatabaseError> {
        let transaction = self.connection.unchecked_transaction()?;
        let game_id: Option<GameId> = transaction
            .query_row(
                "SELECT game_id FROM collections WHERE id = ?1",
                [collection_id],
                |row| row.get(0),
            )
            .optional()?;
        let game_id = game_id
            .ok_or_else(|| DatabaseError::not_found(EntityKind::Collection, collection_id.get()))?;
        let mod_exists: bool = transaction.query_row(
            "SELECT EXISTS(SELECT 1 FROM mods WHERE id = ?1)",
            [mod_id],
            |row| row.get(0),
        )?;
        if !mod_exists {
            return Err(DatabaseError::not_found(EntityKind::Mod, mod_id.get()));
        }

        let now =
            UtcTimestamp::now().map_err(|error| DatabaseError::InvalidInput(error.to_string()))?;
        transaction.execute(
            "INSERT INTO collection_mods (game_id, collection_id, mod_id, sort_order, added_at)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            (game_id, collection_id, mod_id, sort_order, now),
        )?;
        transaction.commit()?;
        Ok(())
    }

    pub fn remove(
        &self,
        collection_id: CollectionId,
        mod_id: ModId,
    ) -> Result<bool, DatabaseError> {
        let changed = self.connection.execute(
            "DELETE FROM collection_mods WHERE collection_id = ?1 AND mod_id = ?2",
            (collection_id, mod_id),
        )?;
        Ok(changed != 0)
    }

    pub fn contains(
        &self,
        collection_id: CollectionId,
        mod_id: ModId,
    ) -> Result<bool, DatabaseError> {
        self.connection
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM collection_mods WHERE collection_id = ?1 AND mod_id = ?2)",
                (collection_id, mod_id),
                |row| row.get(0),
            )
            .map_err(DatabaseError::from_sqlite)
    }

    pub fn list_for_collection(
        &self,
        collection_id: CollectionId,
        limit: usize,
    ) -> Result<Vec<CollectionMembership>, DatabaseError> {
        let limit = query_limit(limit)?;
        let mut statement = self.connection.prepare(
            "SELECT collection_id, mod_id, sort_order, added_at FROM collection_mods
             WHERE collection_id = ?1 ORDER BY sort_order ASC, mod_id ASC LIMIT ?2",
        )?;
        let rows = statement.query_map((collection_id, limit), |row| {
            Ok(CollectionMembership {
                collection_id: row.get(0)?,
                mod_id: row.get(1)?,
                sort_order: row.get(2)?,
                added_at: row.get(3)?,
            })
        })?;
        rows.collect::<rusqlite::Result<Vec<_>>>()
            .map_err(DatabaseError::from_sqlite)
    }
}

impl<'connection> TagRepository<'connection> {
    pub(crate) fn new(connection: &'connection Connection) -> Self {
        Self { connection }
    }

    pub fn create_or_get(&self, name: &str) -> Result<Tag, DatabaseError> {
        let (display_name, normalized) = normalize_tag_name(name)?;
        let now =
            UtcTimestamp::now().map_err(|error| DatabaseError::InvalidInput(error.to_string()))?;
        self.connection.execute(
            "INSERT INTO tags (name, normalized, created_at) VALUES (?1, ?2, ?3)
             ON CONFLICT(normalized) DO NOTHING",
            (&display_name, &normalized, now),
        )?;
        self.get_normalized(&normalized)?.ok_or_else(|| {
            DatabaseError::InvalidInput("tag insert/read did not produce a row".to_owned())
        })
    }

    pub fn get_normalized(&self, normalized: &str) -> Result<Option<Tag>, DatabaseError> {
        self.connection
            .query_row(
                "SELECT id, name, normalized, created_at FROM tags WHERE normalized = ?1",
                [normalized],
                map_tag,
            )
            .optional()
            .map_err(DatabaseError::from_sqlite)
    }

    /// Atomically creates/reuses a tag and attaches it. A failed association rolls back tag creation.
    pub fn attach_to_mod(&self, mod_id: ModId, name: &str) -> Result<Tag, DatabaseError> {
        let (display_name, normalized) = normalize_tag_name(name)?;
        let transaction = self.connection.unchecked_transaction()?;
        let now =
            UtcTimestamp::now().map_err(|error| DatabaseError::InvalidInput(error.to_string()))?;
        transaction.execute(
            "INSERT INTO tags (name, normalized, created_at) VALUES (?1, ?2, ?3)
             ON CONFLICT(normalized) DO NOTHING",
            (&display_name, &normalized, now),
        )?;
        let tag = transaction.query_row(
            "SELECT id, name, normalized, created_at FROM tags WHERE normalized = ?1",
            [&normalized],
            map_tag,
        )?;
        transaction.execute(
            "INSERT INTO mod_tags (mod_id, tag_id) VALUES (?1, ?2)",
            (mod_id, tag.id),
        )?;
        transaction.commit()?;
        Ok(tag)
    }

    pub fn remove_from_mod(&self, mod_id: ModId, tag_id: TagId) -> Result<bool, DatabaseError> {
        let changed = self.connection.execute(
            "DELETE FROM mod_tags WHERE mod_id = ?1 AND tag_id = ?2",
            (mod_id, tag_id),
        )?;
        Ok(changed != 0)
    }

    pub fn list_for_mod(&self, mod_id: ModId, limit: usize) -> Result<Vec<Tag>, DatabaseError> {
        let limit = query_limit(limit)?;
        let mut statement = self.connection.prepare(
            "SELECT t.id, t.name, t.normalized, t.created_at
             FROM tags t INNER JOIN mod_tags mt ON mt.tag_id = t.id
             WHERE mt.mod_id = ?1 ORDER BY t.normalized ASC, t.id ASC LIMIT ?2",
        )?;
        let rows = statement.query_map((mod_id, limit), map_tag)?;
        rows.collect::<rusqlite::Result<Vec<_>>>()
            .map_err(DatabaseError::from_sqlite)
    }
}

impl<'connection> SettingsRepository<'connection> {
    pub(crate) fn new(connection: &'connection Connection) -> Self {
        Self { connection }
    }

    pub fn get(&self, key: &str) -> Result<Option<Setting>, DatabaseError> {
        validate_required("setting key", key, 128)?;
        self.connection
            .query_row(
                "SELECT setting_key, value_json, updated_at FROM settings WHERE setting_key = ?1",
                [key],
                |row| {
                    Ok(Setting {
                        key: row.get(0)?,
                        value_json: row.get(1)?,
                        updated_at: row.get(2)?,
                    })
                },
            )
            .optional()
            .map_err(DatabaseError::from_sqlite)
    }

    /// Stores one setting only. Interpretation/JSON validation belongs to its owning application component.
    pub fn set(&self, key: &str, value_json: &str) -> Result<Setting, DatabaseError> {
        validate_required("setting key", key, 128)?;
        if value_json.len() > MAX_SETTING_BYTES {
            return Err(DatabaseError::InvalidInput(format!(
                "setting value exceeds the {MAX_SETTING_BYTES}-byte limit"
            )));
        }
        let now =
            UtcTimestamp::now().map_err(|error| DatabaseError::InvalidInput(error.to_string()))?;
        self.connection.execute(
            "INSERT INTO settings (setting_key, value_json, updated_at) VALUES (?1, ?2, ?3)
             ON CONFLICT(setting_key) DO UPDATE SET value_json = excluded.value_json, updated_at = excluded.updated_at",
            (key, value_json, now),
        )?;
        self.get(key)?.ok_or_else(|| {
            DatabaseError::InvalidInput("setting upsert did not produce a row".to_owned())
        })
    }

    pub fn remove(&self, key: &str) -> Result<bool, DatabaseError> {
        validate_required("setting key", key, 128)?;
        let changed = self
            .connection
            .execute("DELETE FROM settings WHERE setting_key = ?1", [key])?;
        Ok(changed != 0)
    }
}

fn query_limit(limit: usize) -> Result<i64, DatabaseError> {
    if !(1..=MAX_QUERY_LIMIT).contains(&limit) {
        return Err(DatabaseError::InvalidInput(format!(
            "query limit must be between 1 and {MAX_QUERY_LIMIT}"
        )));
    }
    i64::try_from(limit)
        .map_err(|_| DatabaseError::InvalidInput("query limit out of range".to_owned()))
}

fn validate_required(field: &str, value: &str, max_bytes: usize) -> Result<(), DatabaseError> {
    if value.trim().is_empty() {
        return Err(DatabaseError::InvalidInput(format!(
            "{field} must not be empty"
        )));
    }
    if value.len() > max_bytes {
        return Err(DatabaseError::InvalidInput(format!(
            "{field} exceeds {max_bytes} bytes"
        )));
    }
    Ok(())
}

fn validate_optional(
    field: &str,
    value: Option<&str>,
    max_bytes: usize,
) -> Result<(), DatabaseError> {
    if let Some(value) = value {
        if value.len() > max_bytes {
            return Err(DatabaseError::InvalidInput(format!(
                "{field} exceeds {max_bytes} bytes"
            )));
        }
    }
    Ok(())
}

fn typed_id<T>(value: i64) -> Result<T, DatabaseError>
where
    T: TryFrom<i64>,
    <T as TryFrom<i64>>::Error: std::fmt::Display,
{
    T::try_from(value).map_err(|error| DatabaseError::InvalidInput(error.to_string()))
}

fn map_game(row: &Row<'_>) -> rusqlite::Result<Game> {
    Ok(Game {
        id: row.get(0)?,
        name: row.get(1)?,
        slug: row.get(2)?,
        description: row.get(3)?,
        created_at: row.get(4)?,
        updated_at: row.get(5)?,
    })
}

fn map_collection(row: &Row<'_>) -> rusqlite::Result<Collection> {
    Ok(Collection {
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

fn map_tag(row: &Row<'_>) -> rusqlite::Result<Tag> {
    Ok(Tag {
        id: row.get(0)?,
        name: row.get(1)?,
        normalized: row.get(2)?,
        created_at: row.get(3)?,
    })
}

/// NFKC compatibility normalization, Unicode lowercase, and Unicode-whitespace collapsing.
/// Display spelling is stored separately (trimmed only); full Unicode case folding is not applied.
pub fn normalize_tag_name(name: &str) -> Result<(String, String), DatabaseError> {
    validate_required("tag name", name, MAX_NAME_BYTES)?;
    let display_name = name.trim().to_owned();
    let compatibility_normalized: String = display_name.nfkc().collect();
    let lowercased = compatibility_normalized.to_lowercase();
    let normalized_nfkc: String = lowercased.nfkc().collect();
    let normalized = normalized_nfkc
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    if normalized.is_empty() {
        return Err(DatabaseError::InvalidInput(
            "tag name normalizes to an empty value".to_owned(),
        ));
    }
    Ok((display_name, normalized))
}

#[cfg(test)]
mod normalization_tests {
    use super::normalize_tag_name;

    #[test]
    fn normalization_is_stable_for_unicode_compatibility_and_whitespace() {
        let (_, a) = normalize_tag_name("  ＳＨＩＯＲＩ	 Archive  ").expect("normalization");
        let (_, b) = normalize_tag_name("shiori archive").expect("normalization");
        assert_eq!(a, "shiori archive");
        assert_eq!(a, b);
    }

    #[test]
    fn display_spelling_is_not_replaced_by_normalized_value() {
        let (display, normalized) =
            normalize_tag_name("  HD Texture Pack  ").expect("normalization");
        assert_eq!(display, "HD Texture Pack");
        assert_eq!(normalized, "hd texture pack");
    }
}
