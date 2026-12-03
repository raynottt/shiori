use std::{
    fs,
    path::PathBuf,
    sync::atomic::{AtomicU64, Ordering},
    time::{Duration, Instant},
};

use rusqlite::{Connection, TransactionBehavior};

use super::{
    CollectionUpdate, ConstraintKind, Database, DatabaseError, EntityKind, GameId, GameUpdate,
    MAX_QUERY_LIMIT, ModUpdate, NewCollection, NewGame, NewMod, UtcTimestamp,
};

static NEXT_TEMP_ID: AtomicU64 = AtomicU64::new(1);

struct TempDatabase(PathBuf);

impl TempDatabase {
    fn new() -> Self {
        let id = NEXT_TEMP_ID.fetch_add(1, Ordering::Relaxed);
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |duration| duration.as_nanos());
        Self(std::env::temp_dir().join(format!(
            "shiori-stage05-{}-{stamp}-{id}.sqlite",
            std::process::id()
        )))
    }

    fn path(&self) -> &std::path::Path {
        &self.0
    }
}

impl Drop for TempDatabase {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
        let _ = fs::remove_file(self.0.with_extension("sqlite-wal"));
        let _ = fs::remove_file(self.0.with_extension("sqlite-shm"));
    }
}

fn migrated_memory_database() -> Database {
    let mut database = Database::open_in_memory().expect("open memory database");
    database.migrate().expect("apply initial schema");
    database
}

fn add_game(database: &Database, name: &str, slug: &str) -> super::Game {
    database
        .games()
        .insert(&NewGame {
            name: name.to_owned(),
            slug: slug.to_owned(),
            description: None,
        })
        .expect("insert game")
}

fn add_mod(database: &Database, game_id: GameId, name: &str) -> super::ModRecord {
    database
        .mods()
        .insert(&NewMod {
            game_id,
            name: name.to_owned(),
            description: None,
            source_url: None,
            source_name: None,
            version: None,
            author: None,
        })
        .expect("insert mod")
}

#[test]
fn connection_pragmas_runtime_and_file_reopen_are_verified() {
    let file = TempDatabase::new();
    {
        let mut database = Database::open(file.path()).expect("open file database");
        let diagnostics = database.diagnostics();
        assert!(diagnostics.foreign_keys);
        assert_eq!(diagnostics.journal_mode.to_ascii_lowercase(), "wal");
        assert_eq!(diagnostics.synchronous, 2);
        assert_eq!(diagnostics.busy_timeout_ms, super::BUSY_TIMEOUT_MS);
        assert_eq!(
            diagnostics.wal_autocheckpoint_pages,
            super::WAL_AUTOCHECKPOINT_PAGES
        );
        assert!(!diagnostics.sqlite_version.is_empty());
        database.migrate().expect("migrate file database");
        database
            .settings()
            .set("theme", "\"japanese_archive\"")
            .expect("persist theme");
    }
    {
        let mut reopened = Database::open(file.path()).expect("reopen file database");
        assert_eq!(
            reopened.diagnostics().journal_mode.to_ascii_lowercase(),
            "wal"
        );
        reopened.migrate().expect("idempotent reopen migration");
        assert_eq!(
            reopened.schema_version().expect("schema version"),
            super::LATEST_SCHEMA_VERSION
        );
        assert_eq!(
            reopened
                .settings()
                .get("theme")
                .expect("read setting")
                .expect("theme exists")
                .value_json,
            "\"japanese_archive\""
        );
    }

    let memory = Database::open_in_memory().expect("open memory database");
    assert!(memory.diagnostics().foreign_keys);
    assert_eq!(
        memory.diagnostics().journal_mode.to_ascii_lowercase(),
        "memory"
    );
    assert_eq!(memory.diagnostics().synchronous, 2);
}

#[test]
fn bounded_busy_timeout_returns_a_classified_busy_error() {
    let file = TempDatabase::new();
    let mut database = Database::open(file.path()).expect("application connection");
    database.migrate().expect("migrate file database");
    let mut lock_holder = Connection::open(file.path()).expect("lock-holder connection");
    let transaction = lock_holder
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .expect("acquire write reservation");

    let started = Instant::now();
    let result = database
        .connection
        .execute_batch("BEGIN IMMEDIATE")
        .map_err(DatabaseError::from_sqlite);
    let elapsed = started.elapsed();
    drop(transaction);

    assert!(matches!(result, Err(DatabaseError::Busy(_))));
    assert!(
        elapsed >= Duration::from_millis(2_500),
        "busy timeout returned too early: {elapsed:?}"
    );
    assert!(
        elapsed < Duration::from_secs(6),
        "busy timeout was not bounded: {elapsed:?}"
    );
}

#[test]
fn games_collections_and_mods_support_crud_and_bounded_deterministic_lists() {
    let database = migrated_memory_database();
    let first = add_game(&database, "Zelda", "zelda");
    let second = add_game(&database, "Aster", "aster");
    assert_eq!(
        database.games().get(first.id).expect("get").expect("game"),
        first
    );
    assert_eq!(
        database.games().list_summaries(2).expect("list")[0].id,
        second.id
    );
    assert!(
        database
            .games()
            .list_summaries(MAX_QUERY_LIMIT + 1)
            .is_err()
    );
    assert!(
        database
            .games()
            .get(GameId::new(999).expect("valid id"))
            .expect("missing is explicit")
            .is_none()
    );

    let updated = database
        .games()
        .update(
            first.id,
            &GameUpdate {
                name: "The Legend of Zelda".to_owned(),
                slug: "the-legend-of-zelda".to_owned(),
                description: Some("Curated profile".to_owned()),
            },
        )
        .expect("update game");
    assert_eq!(updated.name, "The Legend of Zelda");

    let collection = database
        .collections()
        .insert(&NewCollection {
            game_id: first.id,
            name: "Graphics".to_owned(),
            description: None,
            sort_order: 12,
        })
        .expect("insert collection");
    let second_collection = database
        .collections()
        .insert(&NewCollection {
            game_id: first.id,
            name: "Gameplay".to_owned(),
            description: None,
            sort_order: 2,
        })
        .expect("insert second collection");
    assert_eq!(
        database
            .collections()
            .list_for_game(first.id, 10)
            .expect("collections")[0]
            .id,
        second_collection.id
    );
    let moved = database
        .collections()
        .update(
            collection.id,
            &CollectionUpdate {
                name: "Visuals".to_owned(),
                description: Some("Visual changes".to_owned()),
                sort_order: 0,
            },
        )
        .expect("update collection");
    assert_eq!(moved.name, "Visuals");

    let mod_record = add_mod(&database, first.id, "HD textures");
    let summary = database
        .mods()
        .list_summaries_for_game(first.id, 10)
        .expect("mod summaries");
    assert_eq!(summary.len(), 1);
    assert_eq!(summary[0].id, mod_record.id);
    let updated_mod = database
        .mods()
        .update(
            mod_record.id,
            &ModUpdate {
                name: "HD texture pack".to_owned(),
                description: None,
                source_url: Some("https://example.invalid/mod".to_owned()),
                source_name: Some("Manual".to_owned()),
                version: Some("1.0".to_owned()),
                author: Some("Author".to_owned()),
            },
        )
        .expect("update mod");
    assert_eq!(updated_mod.version.as_deref(), Some("1.0"));

    database
        .collections()
        .delete(collection.id)
        .expect("delete collection");
    assert!(
        database
            .mods()
            .get(mod_record.id)
            .expect("get preserved mod")
            .is_some()
    );
    assert!(
        database
            .collections()
            .get(collection.id)
            .expect("deleted collection")
            .is_none()
    );
}

#[test]
fn sqlite_enforces_parent_and_same_game_membership_constraints() {
    let database = migrated_memory_database();
    let game_a = add_game(&database, "Game A", "game-a");
    let game_b = add_game(&database, "Game B", "game-b");
    let collection_a = database
        .collections()
        .insert(&NewCollection {
            game_id: game_a.id,
            name: "A collection".to_owned(),
            description: None,
            sort_order: 0,
        })
        .expect("collection A");
    let mod_a = add_mod(&database, game_a.id, "Mod A");
    let mod_b = add_mod(&database, game_b.id, "Mod B");

    let cross_game = database.memberships().add(collection_a.id, mod_b.id, 0);
    assert!(matches!(
        cross_game,
        Err(DatabaseError::Constraint {
            kind: ConstraintKind::ForeignKey,
            ..
        })
    ));
    database
        .memberships()
        .add(collection_a.id, mod_a.id, 0)
        .expect("same-game membership");
    assert!(
        database
            .memberships()
            .contains(collection_a.id, mod_a.id)
            .expect("membership exists")
    );
    assert_eq!(
        database
            .memberships()
            .list_for_collection(collection_a.id, 10)
            .expect("list membership")
            .len(),
        1
    );
    assert!(matches!(
        database.memberships().add(collection_a.id, mod_a.id, 1),
        Err(DatabaseError::Constraint {
            kind: ConstraintKind::Unique | ConstraintKind::PrimaryKey,
            ..
        })
    ));
    assert!(matches!(
        database.memberships().add(
            collection_a.id,
            super::ModId::new(999).expect("valid missing id"),
            0
        ),
        Err(DatabaseError::NotFound {
            entity: EntityKind::Mod,
            ..
        })
    ));

    let missing_game = GameId::new(999).expect("valid missing id");
    let fk_collection = database.collections().insert(&NewCollection {
        game_id: missing_game,
        name: "Orphan".to_owned(),
        description: None,
        sort_order: 0,
    });
    assert!(matches!(
        fk_collection,
        Err(DatabaseError::Constraint {
            kind: ConstraintKind::ForeignKey,
            ..
        })
    ));
    let fk_mod = database.mods().insert(&NewMod {
        game_id: missing_game,
        name: "Orphan mod".to_owned(),
        description: None,
        source_url: None,
        source_name: None,
        version: None,
        author: None,
    });
    assert!(matches!(
        fk_mod,
        Err(DatabaseError::Constraint {
            kind: ConstraintKind::ForeignKey,
            ..
        })
    ));

    let _ = game_b;
}

#[test]
fn unique_constraints_and_delete_restrictions_preserve_asset_records_and_files() {
    let database = migrated_memory_database();
    let game = add_game(&database, "Integrity", "integrity");
    let duplicate_slug = database.games().insert(&NewGame {
        name: "Another game".to_owned(),
        slug: "integrity".to_owned(),
        description: None,
    });
    assert!(matches!(
        duplicate_slug,
        Err(DatabaseError::Constraint {
            kind: ConstraintKind::Unique,
            ..
        })
    ));

    let collection = database
        .collections()
        .insert(&NewCollection {
            game_id: game.id,
            name: "Same name".to_owned(),
            description: None,
            sort_order: 0,
        })
        .expect("first collection");
    let duplicate_collection = database.collections().insert(&NewCollection {
        game_id: game.id,
        name: "Same name".to_owned(),
        description: None,
        sort_order: 1,
    });
    assert!(matches!(
        duplicate_collection,
        Err(DatabaseError::Constraint {
            kind: ConstraintKind::Unique,
            ..
        })
    ));

    let mod_record = add_mod(&database, game.id, "File-backed mod");
    assert!(matches!(
        database.games().delete(game.id),
        Err(DatabaseError::Constraint {
            kind: ConstraintKind::ForeignKey,
            ..
        })
    ));

    let marker_id = NEXT_TEMP_ID.fetch_add(1, Ordering::Relaxed);
    let marker = std::env::temp_dir().join(format!(
        "shiori-asset-must-remain-{}-{marker_id}",
        std::process::id()
    ));
    let relative = marker
        .file_name()
        .expect("filename")
        .to_string_lossy()
        .to_string();
    fs::write(&marker, b"not managed by database").expect("create marker asset");
    let now = UtcTimestamp::now().expect("timestamp");
    database.connection.execute(
        "INSERT INTO stored_assets (hash_algorithm, content_hash, byte_size, relative_path, state, created_at)
         VALUES ('blake3', ?1, 23, ?2, 'available', ?3)",
        (vec![7_u8; 32], &relative, now),
    ).expect("insert asset metadata");
    let asset_id: i64 = database.connection.last_insert_rowid();
    database
        .connection
        .execute(
            "INSERT INTO mod_assets (mod_id, asset_id, role, original_name, added_at)
         VALUES (?1, ?2, 'archive', 'archive.zip', ?3)",
            (mod_record.id, asset_id, now),
        )
        .expect("attach asset");

    let restricted_asset_delete = database
        .connection
        .execute("DELETE FROM stored_assets WHERE id = ?1", [asset_id]);
    assert!(matches!(
        restricted_asset_delete,
        Err(rusqlite::Error::SqliteFailure(_, _))
    ));

    database
        .mods()
        .delete(mod_record.id)
        .expect("delete mod row");
    let asset_count: i64 = database
        .connection
        .query_row(
            "SELECT count(*) FROM stored_assets WHERE id = ?1",
            [asset_id],
            |row| row.get(0),
        )
        .expect("asset remains");
    assert_eq!(asset_count, 1);
    assert!(
        marker.exists(),
        "database deletion must not touch physical files"
    );

    database
        .collections()
        .delete(collection.id)
        .expect("delete remaining collection");
    database
        .games()
        .delete(game.id)
        .expect("delete now-unreferenced game");
    fs::remove_file(marker).expect("cleanup marker");
}

#[test]
fn asset_and_import_metadata_constraints_are_enforced_without_filesystem_work() {
    let database = migrated_memory_database();
    let game = add_game(&database, "Assets", "assets");
    let mod_record = add_mod(&database, game.id, "Asset mod");
    let now = UtcTimestamp::now().expect("timestamp");

    let invalid_hash = database.connection.execute(
        "INSERT INTO stored_assets (hash_algorithm, content_hash, byte_size, relative_path, state, created_at)
         VALUES ('blake3', ?1, 0, 'objects/invalid', 'available', ?2)",
        (vec![0_u8; 31], now),
    );
    assert!(matches!(
        invalid_hash,
        Err(rusqlite::Error::SqliteFailure(_, _))
    ));

    let hash = vec![9_u8; 32];
    database.connection.execute(
        "INSERT INTO stored_assets (hash_algorithm, content_hash, byte_size, relative_path, state, created_at)
         VALUES ('blake3', ?1, 0, 'objects/valid', 'available', ?2)",
        (&hash, now),
    ).expect("valid asset metadata");
    let asset_id = database.connection.last_insert_rowid();
    let duplicate_hash = database.connection.execute(
        "INSERT INTO stored_assets (hash_algorithm, content_hash, byte_size, relative_path, state, created_at)
         VALUES ('blake3', ?1, 0, 'objects/duplicate', 'available', ?2)",
        (&hash, now),
    );
    assert!(matches!(
        duplicate_hash,
        Err(rusqlite::Error::SqliteFailure(_, _))
    ));

    let invalid_state = database.connection.execute(
        "INSERT INTO stored_assets (hash_algorithm, content_hash, byte_size, relative_path, state, created_at)
         VALUES ('blake3', ?1, 0, 'objects/invalid-state', 'importing', ?2)",
        (vec![8_u8; 32], now),
    );
    assert!(matches!(
        invalid_state,
        Err(rusqlite::Error::SqliteFailure(_, _))
    ));

    let invalid_import = database.connection.execute(
        "INSERT INTO import_jobs (id, state, source_path, created_at, updated_at) VALUES ('job-invalid', 'importing', 'source', ?1, ?1)",
        [now],
    );
    assert!(matches!(
        invalid_import,
        Err(rusqlite::Error::SqliteFailure(_, _))
    ));
    database.connection.execute(
        "INSERT INTO import_jobs (id, state, source_path, expected_hash, byte_size, resulting_asset_id, created_at, updated_at)
         VALUES ('job-valid', 'queued', 'source-path-only', ?1, 0, ?2, ?3, ?3)",
        (hash, asset_id, now),
    ).expect("valid import journal metadata");

    database.connection.execute(
        "INSERT INTO mod_assets (mod_id, asset_id, role, original_name, added_at) VALUES (?1, ?2, 'archive', 'original.zip', ?3)",
        (mod_record.id, asset_id, now),
    ).expect("attach asset");
    let _ = database
        .mods()
        .delete(mod_record.id)
        .expect("delete catalogue mod");
    let remaining: i64 = database
        .connection
        .query_row(
            "SELECT count(*) FROM stored_assets WHERE id = ?1",
            [asset_id],
            |row| row.get(0),
        )
        .expect("stored asset remains");
    assert_eq!(remaining, 1);
}

#[test]
fn tags_normalize_deterministically_preserve_display_and_attach_atomically() {
    let database = migrated_memory_database();
    let game = add_game(&database, "Tags", "tags");
    let mod_record = add_mod(&database, game.id, "Tagged mod");
    let tag = database
        .tags()
        .create_or_get("  ＳＨＩＯＲＩ  ")
        .expect("create tag");
    assert_eq!(tag.name, "ＳＨＩＯＲＩ");
    assert_eq!(tag.normalized, "shiori");
    let same = database
        .tags()
        .create_or_get("shiori")
        .expect("get normalized tag");
    assert_eq!(same.id, tag.id);
    assert_eq!(same.name, tag.name);

    database
        .tags()
        .attach_to_mod(mod_record.id, "SHIORI")
        .expect("attach tag");
    assert_eq!(
        database
            .tags()
            .list_for_mod(mod_record.id, 10)
            .expect("list tags")
            .len(),
        1
    );
    assert!(matches!(
        database.tags().attach_to_mod(mod_record.id, "shiori"),
        Err(DatabaseError::Constraint {
            kind: ConstraintKind::Unique | ConstraintKind::PrimaryKey,
            ..
        })
    ));

    let before: i64 = database
        .connection
        .query_row("SELECT count(*) FROM tags", [], |row| row.get(0))
        .expect("tag count");
    let missing_mod = super::ModId::new(9876).expect("valid missing mod id");
    assert!(matches!(
        database
            .tags()
            .attach_to_mod(missing_mod, "transaction rollback tag"),
        Err(DatabaseError::Constraint {
            kind: ConstraintKind::ForeignKey,
            ..
        })
    ));
    let after: i64 = database
        .connection
        .query_row("SELECT count(*) FROM tags", [], |row| row.get(0))
        .expect("tag count after rollback");
    assert_eq!(
        before, after,
        "failed multi-row tag operation must roll back tag creation"
    );
    assert!(
        database
            .tags()
            .remove_from_mod(mod_record.id, tag.id)
            .expect("remove tag")
    );
}

#[test]
fn settings_are_independent_bounded_and_deletable() {
    let database = migrated_memory_database();
    database
        .settings()
        .set("theme", "\"japanese_archive\"")
        .expect("save theme");
    database
        .settings()
        .set("theme", "\"warm_washi\"")
        .expect("update theme");
    assert_eq!(
        database
            .settings()
            .get("theme")
            .expect("get setting")
            .expect("exists")
            .value_json,
        "\"warm_washi\""
    );
    assert!(
        database
            .settings()
            .set("oversized", &"x".repeat(super::MAX_SETTING_BYTES + 1))
            .is_err()
    );
    assert!(database.settings().remove("theme").expect("remove setting"));
    assert!(
        database
            .settings()
            .get("theme")
            .expect("missing setting")
            .is_none()
    );
    assert!(
        !database
            .settings()
            .remove("theme")
            .expect("idempotent explicit remove")
    );
}
