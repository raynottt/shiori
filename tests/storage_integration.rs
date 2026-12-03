use std::{
    fs,
    path::{Path, PathBuf},
    sync::atomic::AtomicBool,
    time::{SystemTime, UNIX_EPOCH},
};

use shiori::{
    database::Database,
    storage::{StorageEngine, VerificationResult},
};

struct TestRoot(PathBuf);

impl TestRoot {
    fn create() -> Self {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |duration| duration.as_nanos());
        let path = std::env::temp_dir().join(format!(
            "shiori-storage-integration-{}-{stamp}",
            std::process::id()
        ));
        fs::create_dir_all(&path).expect("create isolated integration directory");
        Self(path)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TestRoot {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn imported_asset_and_root_setting_survive_database_reopen() {
    let temp = TestRoot::create();
    let database_path = temp.path().join("shiori.sqlite");
    let source_path = temp.path().join("source-file.zip");
    let bytes = b"public storage api integration fixture";
    fs::write(&source_path, bytes).expect("write import source");
    let expected_hash = *blake3::hash(bytes).as_bytes();

    let database = Database::open(&database_path).expect("open file-backed database");
    let mut storage = StorageEngine::open(database).expect("open storage engine");
    let selected_root = temp.path().join("managed-archive");
    let configured = storage
        .configure_root(&selected_root)
        .expect("persist selected storage root");

    let imported = storage
        .import_file(
            &source_path,
            None,
            &AtomicBool::new(false),
            |_| {},
        )
        .expect("import source");
    assert_eq!(imported.asset.content_hash, expected_hash);
    assert_eq!(imported.asset.byte_size, bytes.len() as u64);
    drop(storage);

    let reopened = Database::open(&database_path).expect("reopen file-backed database");
    let storage = StorageEngine::open(reopened).expect("reopen storage engine");
    assert_eq!(storage.configured_root(), Some(configured.as_path()));
    assert_eq!(
        storage
            .verify_asset(imported.asset.id, &AtomicBool::new(false))
            .expect("verify persisted object"),
        VerificationResult::Valid {
            asset_id: imported.asset.id,
            byte_size: bytes.len() as u64,
        }
    );
}
