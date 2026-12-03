use rusqlite::{Connection, TransactionBehavior};

use super::error::DatabaseError;

#[derive(Clone, Copy, Debug)]
pub(crate) struct Migration {
    pub version: i64,
    pub name: &'static str,
    pub sql: &'static str,
}

pub const LATEST_SCHEMA_VERSION: i64 = 2;

const MIGRATIONS: &[Migration] = &[
    Migration {
        version: 1,
        name: "initial_schema",
        sql: include_str!("../../migrations/0001_initial_schema.sql"),
    },
    Migration {
        version: 2,
        name: "storage_import_intent",
        sql: include_str!("../../migrations/0002_storage_import_intent.sql"),
    },
];

pub(crate) fn migrate_connection(connection: &mut Connection) -> Result<(), DatabaseError> {
    apply_migrations(connection, MIGRATIONS)
}

fn apply_migrations(
    connection: &mut Connection,
    migrations: &[Migration],
) -> Result<(), DatabaseError> {
    validate_registry(migrations)?;

    let current: i64 = connection
        .pragma_query_value(None, "user_version", |row| row.get(0))
        .map_err(DatabaseError::from_sqlite)?;
    let supported = migrations.last().map_or(0, |migration| migration.version);

    if current > supported {
        return Err(DatabaseError::UnsupportedSchemaVersion {
            found: current,
            supported,
        });
    }

    for migration in migrations
        .iter()
        .filter(|migration| migration.version > current)
    {
        let transaction = connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|source| DatabaseError::MigrationFailed {
                version: migration.version,
                source,
            })?;

        transaction.execute_batch(migration.sql).map_err(|source| {
            DatabaseError::MigrationFailed {
                version: migration.version,
                source,
            }
        })?;
        transaction
            .pragma_update(None, "user_version", migration.version)
            .map_err(|source| DatabaseError::MigrationFailed {
                version: migration.version,
                source,
            })?;
        transaction
            .commit()
            .map_err(|source| DatabaseError::MigrationFailed {
                version: migration.version,
                source,
            })?;
    }

    Ok(())
}

fn validate_registry(migrations: &[Migration]) -> Result<(), DatabaseError> {
    let mut expected = 1_i64;
    for migration in migrations {
        if migration.version != expected {
            return Err(DatabaseError::InvalidMigrationRegistry(format!(
                "expected migration version {expected}, found {} ({})",
                migration.version, migration.name
            )));
        }
        if migration.sql.trim().is_empty() {
            return Err(DatabaseError::InvalidMigrationRegistry(format!(
                "migration {} has empty SQL",
                migration.version
            )));
        }
        expected += 1;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use rusqlite::Connection;

    use super::*;

    #[test]
    fn fresh_database_migrates_to_latest_and_repeated_runs_are_idempotent() {
        let mut connection = Connection::open_in_memory().expect("memory database");
        assert_eq!(schema_version(&connection), 0);

        apply_migrations(&mut connection, MIGRATIONS).expect("initial migration");
        assert_eq!(schema_version(&connection), LATEST_SCHEMA_VERSION);

        apply_migrations(&mut connection, MIGRATIONS).expect("repeat migration");
        assert_eq!(schema_version(&connection), LATEST_SCHEMA_VERSION);

        let games: i64 = connection
            .query_row(
                "SELECT count(*) FROM sqlite_master WHERE type = 'table' AND name = 'games'",
                [],
                |row| row.get(0),
            )
            .expect("inspect schema");
        assert_eq!(games, 1);
    }

    #[test]
    fn migration_failure_rolls_back_ddl_and_keeps_previous_user_version() {
        let mut connection = Connection::open_in_memory().expect("memory database");
        let failing = [Migration {
            version: 1,
            name: "forced_failure",
            sql: "CREATE TABLE partial_migration (id INTEGER PRIMARY KEY); INSERT INTO partial_migration VALUES (1); THIS IS NOT SQL;",
        }];

        let result = apply_migrations(&mut connection, &failing);
        assert!(matches!(
            result,
            Err(DatabaseError::MigrationFailed { version: 1, .. })
        ));
        assert_eq!(schema_version(&connection), 0);

        let table_count: i64 = connection
            .query_row(
                "SELECT count(*) FROM sqlite_master WHERE type='table' AND name='partial_migration'",
                [],
                |row| row.get(0),
            )
            .expect("inspect rolled-back schema");
        assert_eq!(table_count, 0);
    }

    #[test]
    fn valid_upgrade_preserves_pre_existing_rows() {
        let mut connection = Connection::open_in_memory().expect("memory database");
        let migrations = [
            Migration {
                version: 1,
                name: "legacy_fixture",
                sql: "CREATE TABLE legacy_items (id INTEGER PRIMARY KEY, name TEXT NOT NULL); INSERT INTO legacy_items VALUES (7, 'preserved');",
            },
            Migration {
                version: 2,
                name: "add_description",
                sql: "ALTER TABLE legacy_items ADD COLUMN description TEXT;",
            },
        ];

        apply_migrations(&mut connection, &migrations).expect("apply two-step upgrade");
        let row: (i64, String, Option<String>) = connection
            .query_row(
                "SELECT id, name, description FROM legacy_items",
                [],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .expect("read preserved row");
        assert_eq!(row, (7, "preserved".to_owned(), None));
        assert_eq!(schema_version(&connection), 2);
    }

    #[test]
    fn failed_follow_up_migration_preserves_the_previous_version_and_rows() {
        let mut connection = Connection::open_in_memory().expect("memory database");
        let migrations = [
            Migration {
                version: 1,
                name: "initial_fixture",
                sql: "CREATE TABLE preserved_items (id INTEGER PRIMARY KEY, name TEXT NOT NULL); INSERT INTO preserved_items VALUES (5, 'kept');",
            },
            Migration {
                version: 2,
                name: "failing_follow_up",
                sql: "ALTER TABLE preserved_items ADD COLUMN note TEXT; INSERT INTO preserved_items(id, name, note) VALUES (6, 'partial', 'partial'); THIS IS NOT SQL;",
            },
        ];

        let result = apply_migrations(&mut connection, &migrations);
        assert!(matches!(
            result,
            Err(DatabaseError::MigrationFailed { version: 2, .. })
        ));
        assert_eq!(schema_version(&connection), 1);

        let row: (i64, String) = connection
            .query_row("SELECT id, name FROM preserved_items", [], |row| {
                Ok((row.get(0)?, row.get(1)?))
            })
            .expect("read previous-version row");
        assert_eq!(row, (5, "kept".to_owned()));

        let has_note: i64 = connection
            .query_row(
                "SELECT count(*) FROM pragma_table_info('preserved_items') WHERE name = 'note'",
                [],
                |row| row.get(0),
            )
            .expect("inspect rolled-back column");
        assert_eq!(has_note, 0);
    }

    #[test]
    fn newer_database_schema_is_rejected_without_modification() {
        let mut connection = Connection::open_in_memory().expect("memory database");
        connection
            .execute_batch(
                "CREATE TABLE future_table (id INTEGER PRIMARY KEY); PRAGMA user_version = 99;",
            )
            .expect("create future database");

        let result = apply_migrations(&mut connection, MIGRATIONS);
        assert!(matches!(
            result,
            Err(DatabaseError::UnsupportedSchemaVersion {
                found: 99,
                supported: 2
            })
        ));
        let table_count: i64 = connection
            .query_row(
                "SELECT count(*) FROM sqlite_master WHERE type='table' AND name='future_table'",
                [],
                |row| row.get(0),
            )
            .expect("confirm future table remains");
        assert_eq!(table_count, 1);
        assert_eq!(schema_version(&connection), 99);
    }

    fn schema_version(connection: &Connection) -> i64 {
        connection
            .pragma_query_value(None, "user_version", |row| row.get(0))
            .expect("read schema version")
    }
}
