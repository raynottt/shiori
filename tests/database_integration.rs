use std::{
    fs,
    path::PathBuf,
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

use shiori::database::{
    ConstraintKind, Database, DatabaseError, GameId, LATEST_SCHEMA_VERSION, ModId, NewCollection,
    NewGame, NewMod,
};

static NEXT_DATABASE_ID: AtomicU64 = AtomicU64::new(1);

struct TemporaryDatabase(PathBuf);

impl TemporaryDatabase {
    fn new() -> Self {
        let sequence = NEXT_DATABASE_ID.fetch_add(1, Ordering::Relaxed);
        let timestamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |duration| duration.as_nanos());
        let path = std::env::temp_dir().join(format!(
            "shiori-database-integration-{}-{timestamp}-{sequence}.sqlite",
            std::process::id()
        ));
        Self(path)
    }

    fn path(&self) -> &std::path::Path {
        &self.0
    }
}

impl Drop for TemporaryDatabase {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
        let _ = fs::remove_file(self.0.with_extension("sqlite-wal"));
        let _ = fs::remove_file(self.0.with_extension("sqlite-shm"));
    }
}

fn insert_game(database: &Database, name: &str, slug: &str) -> GameId {
    database
        .games()
        .insert(&NewGame {
            name: name.to_owned(),
            slug: slug.to_owned(),
            description: None,
        })
        .expect("insert game")
        .id
}

#[test]
fn file_database_migrates_idempotently_and_persists_settings_after_reopen() {
    let file = TemporaryDatabase::new();
    {
        let mut database = Database::open(file.path()).expect("open file database");
        assert_eq!(database.schema_version().expect("schema version"), 0);
        database.migrate().expect("apply migration");
        assert_eq!(
            database.schema_version().expect("latest schema version"),
            LATEST_SCHEMA_VERSION
        );
        database
            .settings()
            .set("theme", "\"japanese_archive\"")
            .expect("persist theme");
    }

    let mut reopened = Database::open(file.path()).expect("reopen file database");
    reopened.migrate().expect("repeated migration is safe");
    assert_eq!(
        reopened
            .settings()
            .get("theme")
            .expect("read theme")
            .expect("theme exists")
            .value_json,
        "\"japanese_archive\""
    );
    assert!(reopened.diagnostics().foreign_keys);
    assert_eq!(
        reopened.diagnostics().journal_mode.to_ascii_lowercase(),
        "wal"
    );
    assert_eq!(reopened.diagnostics().synchronous, 2);
}

#[test]
fn public_repositories_cannot_create_cross_game_membership() {
    let mut database = Database::open_in_memory().expect("open memory database");
    database.migrate().expect("apply migration");

    let game_a = insert_game(&database, "Game A", "game-a");
    let game_b = insert_game(&database, "Game B", "game-b");
    let collection_a = database
        .collections()
        .insert(&NewCollection {
            game_id: game_a,
            name: "Collection A".to_owned(),
            description: None,
            sort_order: 0,
        })
        .expect("insert collection")
        .id;
    let mod_b = database
        .mods()
        .insert(&NewMod {
            game_id: game_b,
            name: "Mod B".to_owned(),
            description: None,
            source_url: None,
            source_name: None,
            version: None,
            author: None,
        })
        .expect("insert foreign-game mod");

    let result = database.memberships().add(collection_a, mod_b.id, 0);
    assert!(matches!(
        result,
        Err(DatabaseError::Constraint {
            kind: ConstraintKind::ForeignKey,
            ..
        })
    ));
}

#[test]
fn failed_public_tag_association_does_not_leave_a_tag_row() {
    let mut database = Database::open_in_memory().expect("open memory database");
    database.migrate().expect("apply migration");
    let missing_mod = ModId::new(77).expect("positive ID");

    let result = database.tags().attach_to_mod(missing_mod, "rollback tag");
    assert!(matches!(
        result,
        Err(DatabaseError::Constraint {
            kind: ConstraintKind::ForeignKey,
            ..
        })
    ));
    assert!(
        database
            .tags()
            .get_normalized("rollback tag")
            .expect("tag lookup")
            .is_none()
    );
}
