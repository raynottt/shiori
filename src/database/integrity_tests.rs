use rusqlite::params;

use super::{
    AssetState, ContentHash, Database, DatabaseError, GameId, Timestamp,
};

#[test]
fn hash_length_asset_state_import_state_and_asset_reference_constraints_live_in_sqlite() {
    let mut database = Database::open_in_memory().expect("open database");
    database.migrate().expect("migrate database");

    let invalid_hash = vec![0_u8; 31];
    let hash_error = database.connection.execute(
        "INSERT INTO stored_assets
         (hash_algorithm, content_hash, byte_size, relative_path, state, created_at)
         VALUES ('blake3', ?1, 1, 'bad/hash', 'available', 1)",
        params![invalid_hash],
    ).expect_err("31-byte hash must fail in SQLite");
    assert!(matches!(DatabaseError::from_sql(hash_error), DatabaseError::Constraint(_)));

    let invalid_state = database.connection.execute(
        "INSERT INTO stored_assets
         (hash_algorithm, content_hash, byte_size, relative_path, state, created_at)
         VALUES ('blake3', ?1, 1, 'bad/state', 'unknown', 1)",
        params![vec![1_u8; 32]],
    ).expect_err("unknown asset state must fail in SQLite");
    assert!(matches!(DatabaseError::from_sql(invalid_state), DatabaseError::Constraint(_)));

    let invalid_job = database.connection.execute(
        "INSERT INTO import_jobs (id, state, source_path, created_at, updated_at)
         VALUES ('bad-job', 'unknown', 'source', 1, 1)",
        [],
    ).expect_err("unknown import state must fail in SQLite");
    assert!(matches!(DatabaseError::from_sql(invalid_job), DatabaseError::Constraint(_)));

    let game = database.games().insert("Game", "game", None, Timestamp::from_unix_millis(1))
        .expect("insert game");
    let mod_id = database.mods().insert(
        game, "Mod", None, None, None, None, None, Timestamp::from_unix_millis(1)
    ).expect("insert mod");
    let asset = database.stored_assets().insert_metadata(
        ContentHash::from_bytes([9; 32]), 10, "objects/09/test", AssetState::Available,
        Timestamp::from_unix_millis(1), None
    ).expect("insert asset metadata");

    database.connection.execute(
        "INSERT INTO mod_assets (mod_id, asset_id, role, original_name, added_at)
         VALUES (?1, ?2, 'archive', 'mod.zip', 1)",
        params![mod_id, asset],
    ).expect("attach asset metadata");

    let delete_error = database.connection.execute(
        "DELETE FROM stored_assets WHERE id = ?1",
        [asset],
    ).expect_err("referenced asset row must be restricted");
    assert!(matches!(DatabaseError::from_sql(delete_error), DatabaseError::Constraint(_)));

    database.mods().delete(mod_id).expect("delete mod associations");
    assert!(database.stored_assets().get(asset).expect("asset survives").is_some());
    // No filesystem path was opened or mutated by this test or repository API.
    let _ = GameId::new(game.get()).expect("round-trip typed game id");
}
