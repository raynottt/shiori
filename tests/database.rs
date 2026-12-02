use std::{
    fs,
    path::PathBuf,
    sync::atomic::{AtomicU64, Ordering},
};

use shiori::database::{
    AssetState, CollectionId, ContentHash, Database, DatabaseError, GameId, ImportJobState,
    ImportOperationId, ModId, NewImportJob, PageLimit, Timestamp, normalize_tag,
};

static NEXT_FILE: AtomicU64 = AtomicU64::new(0);

fn now() -> Timestamp {
    Timestamp::from_unix_millis(1_800_000_000_000)
}

fn database() -> Database {
    let mut database = Database::open_in_memory().expect("open in-memory database");
    database.migrate().expect("apply schema");
    database
}

fn temporary_database_path() -> PathBuf {
    let sequence = NEXT_FILE.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!(
        "shiori-integration-{}-{sequence}.sqlite",
        std::process::id()
    ))
}

fn remove_database_files(path: &PathBuf) {
    let _ = fs::remove_file(path);
    let _ = fs::remove_file(format!("{}-wal", path.display()));
    let _ = fs::remove_file(format!("{}-shm", path.display()));
}

#[test]
fn game_collection_and_mod_round_trip_with_bounded_deterministic_lists() {
    let database = database();
    let zelda = database.games().insert("Zelda", "zelda", None, now()).expect("game");
    let hollow = database
        .games()
        .insert("Hollow Knight", "hollow-knight", Some("A metroidvania"), now())
        .expect("game");

    let summaries = database
        .games()
        .list_summaries(PageLimit::new(1).expect("valid page size"))
        .expect("bounded list");
    assert_eq!(summaries.len(), 1);
    assert_eq!(summaries[0].id, hollow);

    let collection = database
        .collections()
        .insert(zelda, "Visual", Some("Visual changes"), 10, now())
        .expect("insert collection");
    let mod_id = database
        .mods()
        .insert(
            zelda,
            "Quiet Forest",
            Some("A description"),
            Some("https://example.invalid/mod"),
            Some("Example"),
            Some("1.2"),
            Some("Author"),
            now(),
        )
        .expect("insert mod");

    assert_eq!(database.collections().get(collection).expect("get").unwrap().game_id, zelda);
    assert_eq!(database.mods().get(mod_id).expect("get").unwrap().name, "Quiet Forest");

    database
        .mods()
        .update(
            mod_id,
            "Quiet Forest Redux",
            Some("Updated"),
            None,
            None,
            Some("2.0"),
            Some("Author"),
            Timestamp::from_unix_millis(now().unix_millis() + 1),
        )
        .expect("update mod");
    assert_eq!(
        database.mods().get(mod_id).expect("read updated mod").unwrap().version.as_deref(),
        Some("2.0")
    );
}

#[test]
fn missing_parent_rows_and_case_insensitive_uniques_are_enforced() {
    let database = database();
    let nonexistent_game = GameId::new(99_999).expect("valid typed id");
    assert!(matches!(
        database.collections().insert(nonexistent_game, "Empty", None, 0, now()),
        Err(DatabaseError::Constraint(_))
    ));
    assert!(matches!(
        database.mods().insert(nonexistent_game, "Missing Game Mod", None, None, None, None, None, now()),
        Err(DatabaseError::Constraint(_))
    ));

    let game = database.games().insert("Game", "unique-game", None, now()).expect("game");
    database
        .collections()
        .insert(game, "Visuals", None, 0, now())
        .expect("collection");
    assert!(matches!(
        database.collections().insert(game, "visuals", None, 1, now()),
        Err(DatabaseError::Constraint(_))
    ));
    assert!(matches!(
        database.games().insert("Duplicate slug", "UNIQUE-GAME", None, now()),
        Err(DatabaseError::Constraint(_))
    ));
}

#[test]
fn sqlite_enforces_same_game_membership_and_duplicate_rejection() {
    let database = database();
    let first_game = database.games().insert("First", "first", None, now()).expect("game");
    let second_game = database.games().insert("Second", "second", None, now()).expect("game");
    let collection = database
        .collections()
        .insert(first_game, "First collection", None, 0, now())
        .expect("collection");
    let same_game_mod = database
        .mods()
        .insert(first_game, "Same game", None, None, None, None, None, now())
        .expect("mod");
    let other_game_mod = database
        .mods()
        .insert(second_game, "Other game", None, None, None, None, None, now())
        .expect("mod");

    assert!(matches!(
        database.collection_memberships().add(collection, other_game_mod, 0, now()),
        Err(DatabaseError::Constraint(_))
    ));
    database
        .collection_memberships()
        .add(collection, same_game_mod, 10, now())
        .expect("add valid membership");
    assert!(database
        .collection_memberships()
        .contains(collection, same_game_mod)
        .expect("membership check"));
    assert!(matches!(
        database.collection_memberships().add(collection, same_game_mod, 10, now()),
        Err(DatabaseError::Constraint(_))
    ));

    let members = database
        .collection_memberships()
        .list_for_collection(collection, PageLimit::default())
        .expect("list members");
    assert_eq!(members.len(), 1);
    assert_eq!(members[0].mod_summary.id, same_game_mod);
}

#[test]
fn collection_delete_preserves_mod_and_game_delete_is_restricted() {
    let database = database();
    let game = database.games().insert("Game", "game", None, now()).expect("game");
    let collection = database
        .collections()
        .insert(game, "Collection", None, 0, now())
        .expect("collection");
    let mod_id = database
        .mods()
        .insert(game, "Mod", None, None, None, None, None, now())
        .expect("mod");
    database
        .collection_memberships()
        .add(collection, mod_id, 0, now())
        .expect("membership");

    assert!(matches!(database.games().delete(game), Err(DatabaseError::Constraint(_))));
    database.collections().delete(collection).expect("delete collection");
    assert!(database.mods().get(mod_id).expect("read mod").is_some());
    assert!(!database
        .collection_memberships()
        .contains(collection, mod_id)
        .expect("membership check"));

    database.mods().delete(mod_id).expect("delete mod");
    database.games().delete(game).expect("delete now-empty game");
}

#[test]
fn tag_normalization_and_association_are_deterministic() {
    assert_eq!(normalize_tag("  HD   Texture  ").expect("normalize"), "hd texture");
    assert_eq!(normalize_tag("東京  Texture").expect("unicode normalize"), "東京 texture");

    let database = database();
    let game = database.games().insert("Game", "game", None, now()).expect("game");
    let mod_id = database
        .mods()
        .insert(game, "Mod", None, None, None, None, None, now())
        .expect("mod");
    let tag = database.tags().create_or_get("HD   Texture", now()).expect("create tag");
    let same_tag = database.tags().create_or_get(" hd texture ", now()).expect("retrieve tag");
    assert_eq!(tag.id, same_tag.id);
    assert_eq!(same_tag.name, "HD   Texture");

    database.tags().attach_to_mod(mod_id, tag.id).expect("attach");
    assert_eq!(database.tags().list_for_mod(mod_id, PageLimit::default()).expect("list").len(), 1);
    database.tags().remove_from_mod(mod_id, tag.id).expect("detach");
    assert!(database.tags().list_for_mod(mod_id, PageLimit::default()).expect("list").is_empty());
}

#[test]
fn settings_upsert_by_key_and_survive_database_reopening() {
    let path = temporary_database_path();
    {
        let mut database = Database::open(&path).expect("open database");
        database.migrate().expect("migrate");
        database
            .settings()
            .set("theme_id", "\"japanese_archive\"", now())
            .expect("write setting");
        database
            .settings()
            .set("theme_id", "\"ink_mono\"", Timestamp::from_unix_millis(now().unix_millis() + 1))
            .expect("replace setting");
        assert_eq!(
            database.settings().get("theme_id").expect("read setting").unwrap().value_json,
            "\"ink_mono\""
        );
    }
    {
        let database = Database::open(&path).expect("reopen database");
        let diagnostics = database.diagnostics().expect("diagnostics");
        assert_eq!(diagnostics.schema_version, 1);
        assert!(diagnostics.foreign_keys_enabled);
        assert_eq!(diagnostics.journal_mode.to_ascii_lowercase(), "wal");
        assert_eq!(
            database.settings().get("theme_id").expect("read setting").unwrap().value_json,
            "\"ink_mono\""
        );
        assert!(database.settings().remove("theme_id").expect("remove setting"));
        assert!(!database.settings().remove("theme_id").expect("remove absent setting"));
    }
    remove_database_files(&path);
}

#[test]
fn metadata_only_asset_and_import_journal_apis_round_trip() {
    let database = database();
    let digest = ContentHash::from_bytes([7; 32]);
    let asset = database
        .stored_assets()
        .insert_metadata(digest, 12_345, "objects/07/example", AssetState::Available, now(), None)
        .expect("insert asset metadata");
    assert_eq!(database.stored_assets().get(asset).expect("get asset").unwrap().byte_size, 12_345);
    assert!(matches!(
        database.stored_assets().insert_metadata(
            digest,
            12_345,
            "objects/07/duplicate",
            AssetState::Available,
            now(),
            None
        ),
        Err(DatabaseError::Constraint(_))
    ));

    let operation = ImportOperationId::new("operation-001").expect("operation id");
    let job = NewImportJob {
        id: &operation,
        state: ImportJobState::Queued,
        source_path: "D:/source/archive.zip",
        staging_path: None,
        expected_hash: Some(digest),
        byte_size: Some(12_345),
        resulting_asset_id: Some(asset),
        error_code: None,
        error_detail: None,
        created_at: now(),
        updated_at: now(),
    };
    database.import_journal().insert(&job).expect("insert journal metadata");
    let stored = database.import_journal().get(&operation).expect("get journal").unwrap();
    assert_eq!(stored.state, ImportJobState::Queued);
    assert_eq!(stored.expected_hash, Some(digest));
}

#[test]
fn query_limits_and_missing_record_results_are_explicit() {
    assert!(PageLimit::new(0).is_err());
    assert!(PageLimit::new(PageLimit::MAX + 1).is_err());

    let database = database();
    let absent_game = GameId::new(123).expect("typed id");
    assert!(database.games().get(absent_game).expect("missing is not SQL failure").is_none());
    assert!(matches!(
        database.games().update(absent_game, "x", "x", None, now()),
        Err(DatabaseError::NotFound { entity: "game", .. })
    ));
    let absent_collection = CollectionId::new(124).expect("typed id");
    let absent_mod = ModId::new(125).expect("typed id");
    assert!(matches!(
        database.collection_memberships().remove(absent_collection, absent_mod),
        Err(DatabaseError::NotFound { entity: "collection membership", .. })
    ));
}
