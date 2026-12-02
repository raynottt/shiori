use rusqlite::{Connection, TransactionBehavior};

use super::DatabaseError;

pub const SCHEMA_VERSION: u32 = 1;

#[derive(Clone, Copy)]
pub(crate) struct Migration {
    pub version: u32,
    pub name: &'static str,
    pub sql: &'static str,
}

const MIGRATIONS: &[Migration] = &[Migration {
    version: 1,
    name: "initial relational catalogue",
    sql: include_str!("../../migrations/0001_initial_schema.sql"),
}];

pub(crate) fn migrate(connection: &mut Connection) -> Result<(), DatabaseError> {
    run_migrations(connection, MIGRATIONS)
}

fn run_migrations(
    connection: &mut Connection,
    migrations: &[Migration],
) -> Result<(), DatabaseError> {
    for (index, migration) in migrations.iter().enumerate() {
        let expected = u32::try_from(index + 1).map_err(|_| {
            DatabaseError::Configuration("migration registry exceeds u32 versions".into())
        })?;
        if migration.version != expected {
            return Err(DatabaseError::Configuration(format!(
                "migration registry is not contiguous: expected version {expected}, found {} ({})",
                migration.version, migration.name
            )));
        }
    }

    let supported = migrations.last().map_or(0, |migration| migration.version);
    let current: u32 = connection
        .pragma_query_value(None, "user_version", |row| row.get(0))
        .map_err(DatabaseError::from_sql)?;

    if current > supported {
        return Err(DatabaseError::UnsupportedSchemaVersion {
            found: current,
            supported,
        });
    }

    for migration in migrations.iter().filter(|migration| migration.version > current) {
        let transaction = connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|source| DatabaseError::Migration {
                version: migration.version,
                source,
            })?;

        if let Err(source) = transaction.execute_batch(migration.sql) {
            drop(transaction);
            return Err(DatabaseError::Migration {
                version: migration.version,
                source,
            });
        }

        if let Err(source) = transaction.pragma_update(None, "user_version", migration.version) {
            drop(transaction);
            return Err(DatabaseError::Migration {
                version: migration.version,
                source,
            });
        }

        transaction
            .commit()
            .map_err(|source| DatabaseError::Migration {
                version: migration.version,
                source,
            })?;
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use rusqlite::Connection;

    use super::{Migration, SCHEMA_VERSION, migrate, run_migrations};
    use crate::database::DatabaseError;

    #[test]
    fn fresh_database_migrates_to_latest_and_is_idempotent() {
        let mut connection = Connection::open_in_memory().expect("open test database");
        migrate(&mut connection).expect("apply initial schema");
        let first: u32 = connection
            .pragma_query_value(None, "user_version", |row| row.get(0))
            .expect("read schema version");
        assert_eq!(first, SCHEMA_VERSION);

        migrate(&mut connection).expect("repeat migration initialization");
        let second: u32 = connection
            .pragma_query_value(None, "user_version", |row| row.get(0))
            .expect("read repeated schema version");
        assert_eq!(second, SCHEMA_VERSION);
    }

    #[test]
    fn failing_migration_rolls_back_ddl_and_version() {
        let mut connection = Connection::open_in_memory().expect("open test database");
        let migrations = [
            Migration {
                version: 1,
                name: "base",
                sql: "CREATE TABLE base_rows (id INTEGER PRIMARY KEY) STRICT;",
            },
            Migration {
                version: 2,
                name: "intentional failure",
                sql: "CREATE TABLE must_rollback (id INTEGER PRIMARY KEY); INSERT INTO missing_table VALUES (1);",
            },
        ];

        let error = run_migrations(&mut connection, &migrations)
            .expect_err("the deliberately invalid migration must fail");
        assert!(matches!(error, DatabaseError::Migration { version: 2, .. }));

        let version: u32 = connection
            .pragma_query_value(None, "user_version", |row| row.get(0))
            .expect("read schema version after rollback");
        assert_eq!(version, 1);

        let table_count: i64 = connection
            .query_row(
                "SELECT count(*) FROM sqlite_schema WHERE type = 'table' AND name = 'must_rollback'",
                [],
                |row| row.get(0),
            )
            .expect("check rolled-back DDL");
        assert_eq!(table_count, 0);
    }

    #[test]
    fn valid_upgrade_preserves_existing_rows() {
        let mut connection = Connection::open_in_memory().expect("open test database");
        let version_one = [Migration {
            version: 1,
            name: "base",
            sql: "CREATE TABLE notes (id INTEGER PRIMARY KEY, body TEXT NOT NULL) STRICT;",
        }];
        run_migrations(&mut connection, &version_one).expect("apply version one");
        connection
            .execute("INSERT INTO notes (body) VALUES (?1)", ["preserve me"])
            .expect("insert pre-upgrade row");

        let upgrade = [
            version_one[0],
            Migration {
                version: 2,
                name: "add annotation",
                sql: "ALTER TABLE notes ADD COLUMN annotation TEXT;",
            },
        ];
        run_migrations(&mut connection, &upgrade).expect("apply additive upgrade");

        let (body, annotation): (String, Option<String>) = connection
            .query_row("SELECT body, annotation FROM notes WHERE id = 1", [], |row| {
                Ok((row.get(0)?, row.get(1)?))
            })
            .expect("read preserved row");
        assert_eq!(body, "preserve me");
        assert_eq!(annotation, None);
    }

    #[test]
    fn newer_schema_version_is_rejected_without_rewriting_it() {
        let mut connection = Connection::open_in_memory().expect("open test database");
        connection
            .pragma_update(None, "user_version", SCHEMA_VERSION + 1)
            .expect("mark database as newer");

        let error = migrate(&mut connection).expect_err("future schema must be rejected");
        assert!(matches!(
            error,
            DatabaseError::UnsupportedSchemaVersion {
                found: 2,
                supported: 1
            }
        ));
        let version: u32 = connection
            .pragma_query_value(None, "user_version", |row| row.get(0))
            .expect("read unchanged version");
        assert_eq!(version, SCHEMA_VERSION + 1);
    }
}
