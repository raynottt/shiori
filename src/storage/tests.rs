use std::{
    fs::{self, File},
    io::Write,
    path::{Path, PathBuf},
    sync::{
        Arc, Barrier,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
    thread,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use crate::database::{AssetRole, Database, NewGame, NewMod};

use super::{
    AssetTarget, ImportResult, StorageEngine, StorageEvent, StorageOutcome, StorageWorker,
    VerificationResult,
    engine::ImportFailPoint,
    paths::{StorageRoot, resolve_relative_object_path},
};

static NEXT_TEMP: AtomicU64 = AtomicU64::new(1);

struct TempDirectory(PathBuf);

impl TempDirectory {
    fn new() -> Self {
        let sequence = NEXT_TEMP.fetch_add(1, Ordering::Relaxed);
        let timestamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |duration| duration.as_nanos());
        let path = std::env::temp_dir().join(format!(
            "shiori-storage-{}-{timestamp}-{sequence}",
            std::process::id()
        ));
        fs::create_dir_all(&path).expect("create isolated test directory");
        Self(path)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDirectory {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn engine_at(temp: &TempDirectory) -> StorageEngine {
    let database = Database::open_in_memory().expect("open in-memory SQLite");
    let mut engine = StorageEngine::open(database).expect("open storage engine and migrate");
    engine
        .configure_root(&temp.path().join("managed-store"))
        .expect("configure isolated storage root");
    engine
}

fn write_large_file(path: &Path, size: usize, byte: u8) -> [u8; 32] {
    let mut file = File::create(path).expect("create large source");
    let mut hasher = blake3::Hasher::new();
    let block = vec![byte; 64 * 1024];
    let mut remaining = size;
    while remaining > 0 {
        let length = remaining.min(block.len());
        file.write_all(&block[..length])
            .expect("write source chunk");
        hasher.update(&block[..length]);
        remaining -= length;
    }
    file.sync_all().expect("flush source fixture");
    *hasher.finalize().as_bytes()
}

fn import(engine: &mut StorageEngine, source: &Path) -> ImportResult {
    let cancellation = AtomicBool::new(false);
    engine
        .import_file(source, None, &cancellation, |_| {})
        .expect("import source file")
}

fn wait_for_completion(
    worker: &StorageWorker,
    expected_id: &str,
) -> Result<StorageOutcome, super::StorageError> {
    loop {
        match worker.recv_event_timeout(Duration::from_secs(30))? {
            StorageEvent::Finished {
                operation_id,
                result,
            } if operation_id == expected_id => return result,
            StorageEvent::Ready { .. }
            | StorageEvent::Progress { .. }
            | StorageEvent::Finished { .. } => {}
            StorageEvent::Stopped => return Err(super::StorageError::WorkerStopped),
        }
    }
}

#[test]
fn empty_import_is_content_addressed_and_preserves_source() {
    let temp = TempDirectory::new();
    let source = temp.path().join("empty.bin");
    File::create(&source).expect("create empty source");

    let mut engine = engine_at(&temp);
    let result = import(&mut engine, &source);
    assert_eq!(result.asset.byte_size, 0);
    assert_eq!(result.asset.content_hash, *blake3::hash(b"").as_bytes());
    assert_eq!(
        result.asset.state,
        crate::database::StoredAssetState::Available
    );
    assert!(source.is_file());

    let root = engine.configured_root().expect("configured root");
    let object = root.join(&result.asset.relative_path);
    assert!(object.is_file());
    assert_eq!(fs::metadata(object).expect("object metadata").len(), 0);
    assert!(matches!(
        engine
            .verify_asset(result.asset.id, &AtomicBool::new(false))
            .expect("verify empty object"),
        VerificationResult::Valid { byte_size: 0, .. }
    ));
}

#[test]
fn large_import_streams_content_and_records_the_exact_digest_and_size() {
    let temp = TempDirectory::new();
    let source = temp.path().join("large-archive.bin");
    let expected_size = 18 * 1024 * 1024 + 37;
    let expected_hash = write_large_file(&source, expected_size, 0x5a);
    let source_before = fs::metadata(&source).expect("source metadata");

    let mut engine = engine_at(&temp);
    let result = import(&mut engine, &source);
    assert_eq!(result.asset.byte_size, expected_size as u64);
    assert_eq!(result.asset.content_hash, expected_hash);
    assert_eq!(
        fs::metadata(&source).expect("source after import").len(),
        source_before.len()
    );

    let root = engine.configured_root().expect("configured root");
    let object = root.join(&result.asset.relative_path);
    assert_eq!(
        fs::metadata(object).expect("managed object").len(),
        expected_size as u64
    );
    assert!(matches!(
        engine.verify_asset(result.asset.id, &AtomicBool::new(false)).expect("verify large object"),
        VerificationResult::Valid { byte_size, .. } if byte_size == expected_size as u64
    ));
}

#[test]
fn identical_content_reuses_one_object_and_tracks_multiple_mod_references() {
    let temp = TempDirectory::new();
    let database_path = temp.path().join("catalog.sqlite");
    let source_a = temp.path().join("first-name.zip");
    let source_b = temp.path().join("different-name.dat");
    fs::write(&source_a, b"identical-content-for-deduplication").expect("write first source");
    fs::write(&source_b, b"identical-content-for-deduplication").expect("write second source");

    let mut database = Database::open(&database_path).expect("open file database");
    database.migrate().expect("migrate database");
    let game = database
        .games()
        .insert(&NewGame {
            name: "Test Game".to_owned(),
            slug: "test-game".to_owned(),
            description: None,
        })
        .expect("insert game");
    let mod_a = database
        .mods()
        .insert(&NewMod {
            game_id: game.id,
            name: "First Mod".to_owned(),
            description: None,
            source_url: None,
            source_name: None,
            version: None,
            author: None,
        })
        .expect("insert first mod");
    let mod_b = database
        .mods()
        .insert(&NewMod {
            game_id: game.id,
            name: "Second Mod".to_owned(),
            description: None,
            source_url: None,
            source_name: None,
            version: None,
            author: None,
        })
        .expect("insert second mod");
    drop(database);

    let mut engine =
        StorageEngine::open(Database::open(&database_path).expect("open database for storage"))
            .expect("open storage engine");
    engine
        .configure_root(&temp.path().join("managed-store"))
        .expect("configure root");

    let cancellation = AtomicBool::new(false);
    let first = engine
        .import_file(
            &source_a,
            Some(AssetTarget {
                mod_id: mod_a.id,
                role: AssetRole::Archive,
                original_name: "first-name.zip".to_owned(),
            }),
            &cancellation,
            |_| {},
        )
        .expect("first import");
    let second = engine
        .import_file(
            &source_b,
            Some(AssetTarget {
                mod_id: mod_b.id,
                role: AssetRole::Archive,
                original_name: "different-name.dat".to_owned(),
            }),
            &cancellation,
            |_| {},
        )
        .expect("duplicate import");

    assert_eq!(first.asset.id, second.asset.id);
    assert!(!first.reused_existing_object);
    assert!(second.reused_existing_object);
    assert_eq!(
        engine
            .verify_assets(200, &cancellation)
            .expect("verify assets")
            .len(),
        1
    );
    assert_eq!(engine.database_for_tests_reference_count(first.asset.id), 2);

    assert!(matches!(
        engine.trash_asset(first.asset.id, &cancellation),
        Err(super::StorageError::ReferencedAsset {
            reference_count: 2,
            ..
        })
    ));

    drop(engine);
    let database = Database::open(&database_path).expect("reopen database to remove one reference");
    database
        .mods()
        .delete(mod_a.id)
        .expect("remove first mod relationship");
    drop(database);

    let engine =
        StorageEngine::open(Database::open(&database_path).expect("reopen after one reference"))
            .expect("reopen storage engine after one mod deletion");
    assert_eq!(engine.database_for_tests_reference_count(first.asset.id), 1);
    let shared_object = engine
        .configured_root()
        .expect("active root")
        .join(&first.asset.relative_path);
    assert!(
        shared_object.is_file(),
        "one remaining mod reference must preserve shared bytes"
    );
    drop(engine);

    let database =
        Database::open(&database_path).expect("reopen database to remove final reference");
    database
        .mods()
        .delete(mod_b.id)
        .expect("remove second mod relationship");
    drop(database);

    let mut engine =
        StorageEngine::open(Database::open(&database_path).expect("reopen storage database"))
            .expect("reopen storage engine");
    let trash = engine
        .trash_asset(first.asset.id, &cancellation)
        .expect("trash unreferenced asset");
    assert!(trash.is_file());
    let object = engine
        .configured_root()
        .expect("active root")
        .join(&first.asset.relative_path);
    assert!(!object.exists());
}

#[test]
fn verification_distinguishes_hash_mismatch_and_quarantines_without_deleting() {
    let temp = TempDirectory::new();
    let source = temp.path().join("verify.bin");
    fs::write(&source, b"original bytes").expect("write source");
    let mut engine = engine_at(&temp);
    let imported = import(&mut engine, &source);
    let root = engine.configured_root().expect("root").to_path_buf();
    let object = root.join(&imported.asset.relative_path);
    fs::write(&object, b"tampered bytes").expect("tamper object");

    assert!(matches!(
        engine
            .verify_asset(imported.asset.id, &AtomicBool::new(false))
            .expect("verify tampered object"),
        VerificationResult::HashMismatch { .. } | VerificationResult::SizeMismatch { .. }
    ));
    assert!(
        object.is_file(),
        "verification must not delete or overwrite a corrupted object"
    );
}

#[test]
fn recovery_completes_staged_and_finalized_imports_idempotently() {
    let cases = [
        (ImportFailPoint::AfterStaged, true),
        (ImportFailPoint::AfterObjectFinalized, true),
        (ImportFailPoint::AfterDatabaseCommit, false),
    ];

    for (index, (failpoint, expected_completion)) in cases.into_iter().enumerate() {
        let temp = TempDirectory::new();
        let source = temp.path().join(format!("recover-{index}.bin"));
        fs::write(&source, b"crash-window-payload").expect("write source");
        let mut engine = engine_at(&temp);
        let cancellation = AtomicBool::new(false);

        let interrupted =
            engine.import_with_failure_injection(&source, None, &cancellation, |_| {}, failpoint);
        assert!(matches!(interrupted, Err(super::StorageError::Interrupted)));

        let report = engine
            .recover(&cancellation, |_| {})
            .expect("first recovery");
        assert_eq!(report.completed_imports, u64::from(expected_completion));
        let after_first = engine
            .verify_assets(200, &cancellation)
            .expect("verify recovered assets");
        assert_eq!(after_first.len(), 1);
        assert!(matches!(after_first[0], VerificationResult::Valid { .. }));

        let second = engine
            .recover(&cancellation, |_| {})
            .expect("second recovery");
        assert_eq!(second.completed_imports, 0);
        assert!(
            engine
                .verify_assets(200, &cancellation)
                .expect("verify after second recovery")[0]
                .clone()
                .eq(&after_first[0])
        );
    }
}

#[test]
fn recovery_cleans_only_owned_partial_staging_for_pre_hash_crashes() {
    let cases = [
        ImportFailPoint::AfterJobCreated,
        ImportFailPoint::DuringCopy,
    ];
    for (index, failpoint) in cases.into_iter().enumerate() {
        let temp = TempDirectory::new();
        let source = temp.path().join(format!("partial-{index}.bin"));
        write_large_file(&source, 2 * 1024 * 1024, 0x2a);
        let mut engine = engine_at(&temp);
        let cancellation = AtomicBool::new(false);

        let interrupted =
            engine.import_with_failure_injection(&source, None, &cancellation, |_| {}, failpoint);
        assert!(matches!(interrupted, Err(super::StorageError::Interrupted)));

        let report = engine
            .recover(&cancellation, |_| {})
            .expect("recover partial import");
        assert_eq!(report.failed_incomplete_copies, 1);
        assert!(
            engine
                .verify_assets(200, &cancellation)
                .expect("list assets")
                .is_empty()
        );
        let repeated = engine
            .recover(&cancellation, |_| {})
            .expect("repeat recovery");
        assert_eq!(repeated.failed_incomplete_copies, 0);
    }
}

#[test]
fn relocation_verifies_destination_keeps_original_and_preserves_unrelated_files() {
    let temp = TempDirectory::new();
    let source = temp.path().join("relocation-source.bin");
    fs::write(&source, b"relocation-payload").expect("write source");
    let mut engine = engine_at(&temp);
    let imported = import(&mut engine, &source);
    let old_root = engine.configured_root().expect("old root").to_path_buf();
    let old_object = old_root.join(&imported.asset.relative_path);

    let destination = temp.path().join("relocated-store");
    fs::create_dir_all(&destination).expect("create destination");
    let unrelated = destination.join("user-file.txt");
    fs::write(&unrelated, b"unrelated user data").expect("write unrelated file");
    let cancellation = AtomicBool::new(false);

    let result = engine
        .relocate_to(&destination, &cancellation, |_| {})
        .expect("relocate storage root");
    assert_eq!(result.source_root, old_root);
    assert!(result.old_root_retained);
    assert!(old_object.is_file());
    assert_eq!(
        fs::read(&unrelated).expect("unrelated preserved"),
        b"unrelated user data"
    );
    assert!(matches!(
        engine
            .verify_asset(imported.asset.id, &cancellation)
            .expect("verify relocated object"),
        VerificationResult::Valid { .. }
    ));
}

#[test]
fn relocation_rejects_nested_roots_before_creating_destination() {
    let temp = TempDirectory::new();
    let mut engine = engine_at(&temp);
    let configured = engine
        .configured_root()
        .expect("configured root")
        .to_path_buf();

    let nested = configured.join("nested-destination");
    assert!(matches!(
        engine.relocate_to(&nested, &AtomicBool::new(false), |_| {}),
        Err(super::StorageError::InvalidPath(_))
    ));
    assert!(
        !nested.exists(),
        "nested destination must be rejected before any directory is created"
    );

    let parent = configured.parent().expect("source parent");
    assert!(matches!(
        engine.relocate_to(parent, &AtomicBool::new(false), |_| {}),
        Err(super::StorageError::InvalidPath(_))
    ));
}

#[test]
fn trash_is_recoverable_and_reference_checked() {
    let temp = TempDirectory::new();
    let source = temp.path().join("trash.bin");
    fs::write(&source, b"trash-payload").expect("write source");
    let mut engine = engine_at(&temp);
    let imported = import(&mut engine, &source);
    let root = engine.configured_root().expect("root").to_path_buf();
    let canonical = root.join(&imported.asset.relative_path);
    let cancellation = AtomicBool::new(false);

    let trash = engine
        .trash_asset(imported.asset.id, &cancellation)
        .expect("move unreferenced object to trash");
    assert!(trash.is_file());
    assert!(!canonical.exists());
    let report = engine
        .recover(&cancellation, |_| {})
        .expect("recover pending delete");
    assert!(report.warnings.is_empty());
    assert!(trash.is_file());
}

#[test]
fn trash_reports_missing_object_and_keeps_database_state_explicit() {
    let temp = TempDirectory::new();
    let source = temp.path().join("missing-before-trash.bin");
    fs::write(&source, b"the object will disappear before trash").expect("write source");
    let mut engine = engine_at(&temp);
    let imported = import(&mut engine, &source);
    let root = engine.configured_root().expect("root").to_path_buf();
    let canonical = root.join(&imported.asset.relative_path);
    fs::remove_file(&canonical).expect("simulate external object loss");

    let result = engine.trash_asset(imported.asset.id, &AtomicBool::new(false));
    assert!(matches!(
        result,
        Err(super::StorageError::AssetObjectMissing(_))
    ));
    let metadata = engine
        .database_for_tests_asset(imported.asset.id)
        .expect("retained asset metadata");
    assert_eq!(metadata.state, crate::database::StoredAssetState::Missing);
    assert!(!canonical.exists());
    let trash = root.join(".shiori").join("trash");
    assert_eq!(fs::read_dir(trash).expect("inspect trash").count(), 0);
}

#[test]
fn storage_worker_executes_filesystem_work_off_the_calling_thread() {
    let temp = TempDirectory::new();
    let source = temp.path().join("worker.bin");
    fs::write(&source, b"worker-thread-payload").expect("write worker source");

    let database = Database::open_in_memory().expect("open database");
    let worker = StorageWorker::spawn(database).expect("spawn worker");
    assert!(matches!(
        worker
            .recv_event_timeout(Duration::from_secs(10))
            .expect("worker ready"),
        StorageEvent::Ready { .. }
    ));

    let configure = worker
        .submit_configure_root(temp.path().join("worker-store"))
        .expect("enqueue root configuration");
    assert!(matches!(
        wait_for_completion(&worker, &configure.id).expect("configure root result"),
        StorageOutcome::RootConfigured(_)
    ));

    let import = worker.submit_import(&source, None).expect("enqueue import");
    let imported = match wait_for_completion(&worker, &import.id).expect("worker import result") {
        StorageOutcome::Imported(result) => result,
        other => panic!("unexpected worker outcome: {other:?}"),
    };

    let status = worker
        .submit_import_job_status(imported.job_id.clone())
        .expect("enqueue durable import-journal query");
    match wait_for_completion(&worker, &status.id).expect("import-journal query result") {
        StorageOutcome::ImportJob(Some(job)) => {
            assert_eq!(job.id, imported.job_id);
            assert_eq!(job.state, crate::database::ImportJobState::Committed);
        }
        other => panic!("unexpected import-journal outcome: {other:?}"),
    }
    worker.shutdown();
}

#[test]
fn concurrent_identical_imports_create_one_asset_and_one_physical_object() {
    let temp = TempDirectory::new();
    let database_path = temp.path().join("concurrent.sqlite");
    let source_a = temp.path().join("parallel-a.zip");
    let source_b = temp.path().join("parallel-b.bin");
    let expected_hash = write_large_file(&source_a, 3 * 1024 * 1024 + 17, 0x6d);
    fs::copy(&source_a, &source_b).expect("copy identical parallel source");

    let mut database = Database::open(&database_path).expect("open concurrent database");
    database.migrate().expect("migrate concurrent database");
    drop(database);
    let mut initial =
        StorageEngine::open(Database::open(&database_path).expect("open initial engine"))
            .expect("initialize storage engine");
    let root = initial
        .configure_root(&temp.path().join("concurrent-store"))
        .expect("configure root");
    drop(initial);

    let barrier = Arc::new(Barrier::new(2));
    let spawn_import = |source: PathBuf| {
        let database_path = database_path.clone();
        let barrier = Arc::clone(&barrier);
        thread::spawn(move || {
            let database = Database::open(database_path).expect("open concurrent connection");
            let mut engine = StorageEngine::open(database).expect("open concurrent storage engine");
            let cancellation = AtomicBool::new(false);
            barrier.wait();
            engine.import_file(&source, None, &cancellation, |_| {})
        })
    };

    let first = spawn_import(source_a);
    let second = spawn_import(source_b);
    let first = first
        .join()
        .expect("first import thread did not panic")
        .expect("first concurrent import");
    let second = second
        .join()
        .expect("second import thread did not panic")
        .expect("second concurrent import");

    assert_eq!(first.asset.id, second.asset.id);
    assert_eq!(first.asset.content_hash, expected_hash);
    assert_ne!(first.reused_existing_object, second.reused_existing_object);

    let database = Database::open(&database_path).expect("reopen concurrent database");
    let assets = database
        .storage()
        .list_assets_after(None, 200)
        .expect("list deduplicated assets");
    assert_eq!(
        assets.len(),
        1,
        "unique hash identity must serialize concurrent imports"
    );
    assert_eq!(
        database
            .storage()
            .asset_reference_count(first.asset.id)
            .expect("read references"),
        0
    );
    let object = root.join(&assets[0].relative_path);
    assert!(object.is_file());
    assert_eq!(
        fs::metadata(object).expect("object metadata").len(),
        3 * 1024 * 1024 + 17
    );
}

#[test]
fn cancellation_during_streaming_import_removes_only_its_staging_file() {
    let temp = TempDirectory::new();
    let source = temp.path().join("cancel-large.bin");
    let expected_hash = write_large_file(&source, 14 * 1024 * 1024 + 9, 0x31);
    let mut engine = engine_at(&temp);
    let root = engine
        .configured_root()
        .expect("configured root")
        .to_path_buf();
    let cancellation = AtomicBool::new(false);
    let original = fs::metadata(&source).expect("source metadata").len();

    let result = engine.import_file(&source, None, &cancellation, |progress| {
        if progress.phase == super::ImportPhase::Copying
            && progress.bytes_processed >= 4 * 1024 * 1024
        {
            cancellation.store(true, Ordering::Release);
        }
    });
    assert!(matches!(result, Err(super::StorageError::Cancelled)));
    assert_eq!(
        fs::metadata(&source).expect("source retained").len(),
        original
    );
    assert_eq!(
        blake3::hash(&fs::read(&source).expect("read unchanged source")).as_bytes(),
        &expected_hash
    );
    assert_eq!(engine.database_for_tests_asset_count(), 0);
    let staging = root.join(".shiori").join("staging");
    assert_eq!(fs::read_dir(staging).expect("list staging").count(), 0);
    assert_eq!(
        engine
            .recover(&AtomicBool::new(false), |_| {})
            .expect("recover cancellation")
            .failed_incomplete_copies,
        0
    );
}

#[test]
fn missing_asset_verification_is_reported_without_recreating_or_deleting_metadata() {
    let temp = TempDirectory::new();
    let source = temp.path().join("vanishing.bin");
    fs::write(&source, b"file will be externally removed").expect("write source");
    let mut engine = engine_at(&temp);
    let imported = import(&mut engine, &source);
    let object = engine
        .configured_root()
        .expect("root")
        .join(&imported.asset.relative_path);
    fs::remove_file(&object).expect("simulate externally removed object");

    let result = engine
        .verify_asset(imported.asset.id, &AtomicBool::new(false))
        .expect("verify missing asset");
    assert_eq!(
        result,
        VerificationResult::Missing {
            asset_id: imported.asset.id
        }
    );
    let asset = engine
        .database_for_tests_asset(imported.asset.id)
        .expect("read retained metadata");
    assert_eq!(asset.state, crate::database::StoredAssetState::Missing);
    assert!(!object.exists());
}

#[test]
fn configured_storage_root_survives_database_reopen() {
    let temp = TempDirectory::new();
    let database_path = temp.path().join("settings.sqlite");
    let selected = temp.path().join("selected-library");
    let database = Database::open(&database_path).expect("open database");
    let mut engine = StorageEngine::open(database).expect("open engine");
    let configured = engine
        .configure_root(&selected)
        .expect("configure initial root");
    drop(engine);

    let database = Database::open(&database_path).expect("reopen database");
    let engine = StorageEngine::open(database).expect("load persisted root");
    assert_eq!(engine.configured_root(), Some(configured.as_path()));
    assert!(engine.unavailable_root().is_none());
}

#[test]
fn relocation_recovery_activates_a_fully_verified_destination_when_source_is_unavailable() {
    let temp = TempDirectory::new();
    let database_path = temp.path().join("relocation-recovery.sqlite");
    let source = temp.path().join("relocation-recovery-source.bin");
    fs::write(&source, b"verified relocation recovery payload").expect("write source");

    let database = Database::open(&database_path).expect("open database");
    let mut engine = StorageEngine::open(database).expect("open engine");
    let old_root = engine
        .configure_root(&temp.path().join("old-storage-root"))
        .expect("configure source root");
    let imported = import(&mut engine, &source);
    drop(engine);

    let destination = temp.path().join("recovery-destination");
    let destination_root = StorageRoot::create(&destination).expect("create destination root");
    let destination_object = destination_root
        .ensure_object_parent(&imported.asset.content_hash)
        .expect("create destination object parent");
    fs::copy(
        old_root.join(&imported.asset.relative_path),
        &destination_object,
    )
    .expect("copy fully verified destination object");

    let relocation_id = "relocation-recovery-test";
    let database = Database::open(&database_path).expect("open database to journal relocation");
    database
        .storage()
        .begin_relocation(
            &super::paths::encode_json_string(relocation_id),
            &super::paths::encode_json_string(old_root.to_str().expect("UTF-8 source root")),
            &super::paths::encode_json_string(
                destination.to_str().expect("UTF-8 destination root"),
            ),
            &super::paths::encode_json_string("verified"),
        )
        .expect("persist relocation intent");
    drop(database);

    let unavailable_old_root = temp.path().join("old-storage-root-offline");
    fs::rename(&old_root, &unavailable_old_root)
        .expect("simulate source root becoming unavailable");

    let database = Database::open(&database_path).expect("reopen database after simulated crash");
    let mut recovered = StorageEngine::open(database).expect("open engine with unavailable source");
    assert!(recovered.configured_root().is_none());
    assert_eq!(recovered.unavailable_root(), Some(old_root.as_path()));

    let report = recovered
        .recover(&AtomicBool::new(false), |_| {})
        .expect("recover verified relocation");
    assert!(report.pending_recovery.is_empty());
    assert_eq!(
        recovered.configured_root(),
        Some(destination_root.canonical_path())
    );
    assert!(
        unavailable_old_root.exists(),
        "relocation recovery must not purge old data"
    );
    assert!(matches!(
        recovered
            .verify_asset(imported.asset.id, &AtomicBool::new(false))
            .expect("verify active destination"),
        VerificationResult::Valid { .. }
    ));
}

#[test]
fn existing_corrupt_canonical_object_is_never_overwritten_by_import() {
    let temp = TempDirectory::new();
    let source = temp.path().join("source-of-truth.bin");
    fs::write(&source, b"the valid imported bytes").expect("write original source");
    let mut engine = engine_at(&temp);
    let root = engine.configured_root().expect("active root").to_path_buf();
    let hash = *blake3::hash(b"the valid imported bytes").as_bytes();
    let canonical = StorageRoot::open_existing(&root)
        .expect("reopen storage layout")
        .ensure_object_parent(&hash)
        .expect("create canonical object parent");
    fs::write(&canonical, b"corrupted data at expected digest path")
        .expect("plant conflicting object");

    let result = engine.import_file(&source, None, &AtomicBool::new(false), |_| {});
    assert!(matches!(
        result,
        Err(super::StorageError::CorruptExistingObject(_))
    ));
    assert_eq!(
        fs::read(&canonical).expect("corrupt object preserved"),
        b"corrupted data at expected digest path"
    );
    let asset = engine
        .database_for_tests_asset_by_hash(&hash)
        .expect("read quarantined asset metadata");
    assert_eq!(asset.state, crate::database::StoredAssetState::Quarantined);

    let repeated = engine.import_file(&source, None, &AtomicBool::new(false), |_| {});
    assert!(
        repeated.is_err(),
        "quarantined content identity must not be silently reused"
    );
    assert_eq!(
        fs::read(&canonical).expect("quarantined object retained"),
        b"corrupted data at expected digest path"
    );
    let report = engine
        .recover(&AtomicBool::new(false), |_| {})
        .expect("report quarantined recovery");
    assert!(!report.pending_recovery.is_empty());
    assert_eq!(
        engine
            .database_for_tests_asset_by_hash(&hash)
            .expect("quarantined row remains")
            .state,
        crate::database::StoredAssetState::Quarantined
    );
}

#[test]
fn externally_moved_root_requires_explicit_verified_rebinding() {
    let temp = TempDirectory::new();
    let database_path = temp.path().join("external-move.sqlite");
    let source = temp.path().join("external-move-source.bin");
    fs::write(&source, b"restorable asset bytes").expect("write source");

    let database = Database::open(&database_path).expect("open database");
    let mut engine = StorageEngine::open(database).expect("open engine");
    let old_root = engine
        .configure_root(&temp.path().join("original-root"))
        .expect("configure root");
    let imported = import(&mut engine, &source);
    drop(engine);

    let moved_root = temp.path().join("moved-outside-the-app");
    fs::rename(&old_root, &moved_root).expect("simulate external directory move");

    let database = Database::open(&database_path).expect("reopen database");
    let mut unavailable = StorageEngine::open(database).expect("load unavailable root state");
    assert!(unavailable.configured_root().is_none());
    assert_eq!(unavailable.unavailable_root(), Some(old_root.as_path()));

    let rebound = unavailable
        .restore_unavailable_root(&moved_root)
        .expect("explicitly verify and restore moved root");
    assert_eq!(unavailable.configured_root(), Some(rebound.as_path()));
    assert!(unavailable.unavailable_root().is_none());
    assert!(matches!(
        unavailable
            .verify_asset(imported.asset.id, &AtomicBool::new(false))
            .expect("verify rebound asset"),
        VerificationResult::Valid { .. }
    ));
}

#[test]
fn externally_moved_root_rebind_rejects_a_partial_object_set() {
    let temp = TempDirectory::new();
    let database_path = temp.path().join("partial-rebind.sqlite");
    let source = temp.path().join("partial-rebind-source.bin");
    fs::write(&source, b"asset expected in replacement root").expect("write source");

    let database = Database::open(&database_path).expect("open database");
    let mut engine = StorageEngine::open(database).expect("open engine");
    let old_root = engine
        .configure_root(&temp.path().join("partial-original-root"))
        .expect("configure root");
    let imported = import(&mut engine, &source);
    let relative = imported.asset.relative_path.clone();
    drop(engine);

    let moved_root = temp.path().join("partial-moved-root");
    fs::rename(&old_root, &moved_root).expect("move storage root");
    fs::remove_file(moved_root.join(relative)).expect("remove one required object");

    let database = Database::open(&database_path).expect("reopen database");
    let mut unavailable = StorageEngine::open(database).expect("open unavailable storage engine");
    assert!(unavailable.restore_unavailable_root(&moved_root).is_err());
    assert!(unavailable.configured_root().is_none());
    assert_eq!(unavailable.unavailable_root(), Some(old_root.as_path()));
}

#[test]
fn recovery_preserves_unknown_files_in_managed_directories() {
    let temp = TempDirectory::new();
    let mut engine = engine_at(&temp);
    let root = engine.configured_root().expect("root").to_path_buf();
    let unknown = root
        .join(".shiori")
        .join("staging")
        .join("unowned-user-file.txt");
    fs::write(&unknown, b"unknown data must be preserved").expect("write unknown file");

    engine
        .recover(&AtomicBool::new(false), |_| {})
        .expect("recovery without journal ownership");
    assert_eq!(
        fs::read(&unknown).expect("unknown file preserved"),
        b"unknown data must be preserved"
    );
}

#[test]
fn unsafe_managed_symlink_is_rejected_and_hash_path_cannot_be_traversed() {
    let temp = TempDirectory::new();
    let root_path = temp.path().join("secure-store");
    let root = StorageRoot::create(&root_path).expect("create root");
    let hash = [0x44_u8; 32];
    assert!(resolve_relative_object_path(&root, "../../outside", &hash).is_err());

    #[cfg(unix)]
    {
        use std::os::unix::fs::symlink;
        let staging = root_path.join(".shiori").join("staging");
        let outside = temp.path().join("outside");
        fs::create_dir(&outside).expect("create outside target");
        let backup = root_path.join(".shiori").join("staging-original");
        fs::rename(&staging, &backup).expect("move managed staging directory");
        symlink(&outside, &staging).expect("replace staging directory with symlink");
        assert!(matches!(
            StorageRoot::open_existing(&root_path),
            Err(super::StorageError::UnsafePath(_))
        ));
    }
}
