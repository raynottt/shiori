use std::{
    fs::{self, File, OpenOptions},
    io::{self, Read, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

use blake3::Hasher;

use crate::database::{
    AssetId, AssetRole, Database, ImportJob, ImportJobState, ModId, NewImportJob, StoredAsset,
    StoredAssetState,
};

use super::{
    COPY_BUFFER_BYTES, StorageError,
    paths::{StorageRoot, decode_json_string, encode_json_string, resolve_relative_object_path},
};

static NEXT_OPERATION_ID: AtomicU64 = AtomicU64::new(1);

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AssetTarget {
    pub mod_id: ModId,
    pub role: AssetRole,
    pub original_name: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ImportProgress {
    pub job_id: String,
    pub phase: ImportPhase,
    pub bytes_processed: u64,
    pub total_bytes: Option<u64>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ImportPhase {
    Copying,
    Verifying,
    Finalizing,
    Relocating,
    Cleaning,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ImportResult {
    pub job_id: String,
    pub asset: StoredAsset,
    pub reused_existing_object: bool,
    pub cleanup_warning: Option<String>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum VerificationResult {
    Valid {
        asset_id: AssetId,
        byte_size: u64,
    },
    Missing {
        asset_id: AssetId,
    },
    SizeMismatch {
        asset_id: AssetId,
        expected: u64,
        actual: u64,
    },
    HashMismatch {
        asset_id: AssetId,
    },
    Unreadable {
        asset_id: AssetId,
        detail: String,
    },
    StorageUnavailable {
        root: PathBuf,
    },
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct RecoveryReport {
    pub completed_imports: u64,
    pub failed_incomplete_copies: u64,
    pub cleaned_staging_files: u64,
    pub recovered_deletions: u64,
    pub pending_recovery: Vec<String>,
    pub warnings: Vec<String>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RelocationResult {
    pub source_root: PathBuf,
    pub destination_root: PathBuf,
    pub copied_assets: u64,
    pub reused_destination_assets: u64,
    /// The old root is intentionally retained; this engine never purges it automatically.
    pub old_root_retained: bool,
}

pub struct StorageEngine {
    database: Database,
    root: Option<StorageRoot>,
    unavailable_root: Option<PathBuf>,
}

impl StorageEngine {
    pub fn open(mut database: Database) -> Result<Self, StorageError> {
        database.migrate()?;
        let version = database.schema_version()?;
        if version < 2 {
            return Err(StorageError::SchemaNotMigrated {
                found: version,
                required: 2,
            });
        }

        let setting = database.storage().active_storage_root_json()?;
        let (root, unavailable_root) = match setting {
            Some(value) => {
                let path_string = decode_json_string(&value)?;
                let path = PathBuf::from(path_string);
                match StorageRoot::open_existing(&path) {
                    Ok(root) => (Some(root), None),
                    Err(StorageError::StorageUnavailable(_)) => (None, Some(path)),
                    Err(error) => return Err(error),
                }
            }
            None => (None, None),
        };

        Ok(Self {
            database,
            root,
            unavailable_root,
        })
    }

    /// Explicitly rebinds a root that was moved or restored outside SHIORI.
    /// Every database asset still marked available must match its recorded BLAKE3 digest
    /// before the new path can replace the unavailable settings value.
    pub fn restore_unavailable_root(
        &mut self,
        destination: &Path,
    ) -> Result<PathBuf, StorageError> {
        if self.root.is_some() {
            return Err(StorageError::InvalidPath(
                "the active storage root is already available; use relocate_to for a controlled move".to_owned(),
            ));
        }
        let expected_root = self
            .unavailable_root
            .as_ref()
            .ok_or(StorageError::StorageNotConfigured)?;
        if self.database.storage().relocation_journal()?.is_some() {
            return Err(StorageError::InvalidPath(
                "a relocation journal exists; recover that operation before rebinding a storage root".to_owned(),
            ));
        }

        let expected_json = encode_json_string(
            expected_root
                .to_str()
                .ok_or_else(|| StorageError::UnsupportedPathEncoding(expected_root.clone()))?,
        );
        let target = StorageRoot::open_existing(destination)?;
        let mut after = None;
        loop {
            let assets = self.database.storage().list_assets_after(after, 200)?;
            if assets.is_empty() {
                break;
            }
            for asset in assets {
                after = Some(asset.id);
                if asset.state != StoredAssetState::Available {
                    continue;
                }
                let path = resolve_relative_object_path(
                    &target,
                    &asset.relative_path,
                    &asset.content_hash,
                )?;
                let (hash, size) = match hash_existing_file(&target, &path, |_| {}) {
                    Ok(value) => value,
                    Err(StorageError::Io { source, .. })
                        if source.kind() == io::ErrorKind::NotFound =>
                    {
                        return Err(StorageError::InvalidPath(format!(
                            "replacement root is missing available asset {}",
                            asset.id.get()
                        )));
                    }
                    Err(error) => return Err(error),
                };
                if hash != asset.content_hash || size != asset.byte_size {
                    return Err(StorageError::CorruptExistingObject(path));
                }
            }
        }

        let replacement_json =
            encode_json_string(target.canonical_path().to_str().ok_or_else(|| {
                StorageError::UnsupportedPathEncoding(target.canonical_path().to_path_buf())
            })?);
        if !self
            .database
            .storage()
            .restore_storage_root_json(&expected_json, &replacement_json)?
        {
            return Err(StorageError::InvalidStorageSetting(
                "configured storage root changed while the replacement was being verified"
                    .to_owned(),
            ));
        }
        let result = target.canonical_path().to_path_buf();
        self.root = Some(target);
        self.unavailable_root = None;
        Ok(result)
    }

    pub fn configured_root(&self) -> Option<&Path> {
        self.root.as_ref().map(StorageRoot::canonical_path)
    }

    pub fn unavailable_root(&self) -> Option<&Path> {
        self.unavailable_root.as_deref()
    }

    /// Sets the root only once. An existing or unavailable configured root must be handled
    /// explicitly through relocation/recovery; it is never silently replaced.
    pub fn configure_root(&mut self, path: &Path) -> Result<PathBuf, StorageError> {
        if let Some(root) = &self.root {
            return Err(StorageError::StorageRootAlreadyConfigured(
                root.canonical_path().to_path_buf(),
            ));
        }
        if let Some(root) = &self.unavailable_root {
            return Err(StorageError::StorageRootAlreadyConfigured(root.clone()));
        }
        if self
            .database
            .storage()
            .active_storage_root_json()?
            .is_some()
        {
            return Err(StorageError::InvalidStorageSetting(
                "a storage root is already recorded but is unavailable; use an explicit restore workflow".to_owned(),
            ));
        }

        let root = StorageRoot::create(path)?;
        let encoded = encode_json_string(root.canonical_path().to_str().ok_or_else(|| {
            StorageError::UnsupportedPathEncoding(root.canonical_path().to_path_buf())
        })?);
        let inserted = self
            .database
            .storage()
            .set_initial_storage_root_json(&encoded)?;
        if !inserted {
            return Err(StorageError::StorageRootAlreadyConfigured(
                root.canonical_path().to_path_buf(),
            ));
        }
        let result = root.canonical_path().to_path_buf();
        self.root = Some(root);
        Ok(result)
    }

    pub fn import_file<F>(
        &mut self,
        source: &Path,
        target: Option<AssetTarget>,
        cancellation: &AtomicBool,
        mut progress: F,
    ) -> Result<ImportResult, StorageError>
    where
        F: FnMut(ImportProgress),
    {
        self.import_file_inner(source, target, cancellation, &mut progress, None)
    }

    #[cfg(test)]
    pub(super) fn database_for_tests_asset_count(&self) -> usize {
        self.database
            .storage()
            .list_assets_after(None, 200)
            .expect("list test assets")
            .len()
    }

    #[cfg(test)]
    pub(super) fn database_for_tests_asset(&self, asset_id: AssetId) -> Option<StoredAsset> {
        self.database
            .storage()
            .get_asset(asset_id)
            .expect("read test asset")
    }

    #[cfg(test)]
    pub(super) fn database_for_tests_asset_by_hash(&self, hash: &[u8; 32]) -> Option<StoredAsset> {
        self.database
            .storage()
            .find_asset_by_hash(hash)
            .expect("find test asset by hash")
    }

    #[cfg(test)]
    pub(super) fn database_for_tests_reference_count(&self, asset_id: AssetId) -> u64 {
        self.database
            .storage()
            .asset_reference_count(asset_id)
            .expect("read test asset reference count")
    }

    #[cfg(test)]
    pub(super) fn import_with_failure_injection<F>(
        &mut self,
        source: &Path,
        target: Option<AssetTarget>,
        cancellation: &AtomicBool,
        progress: F,
        failpoint: ImportFailPoint,
    ) -> Result<ImportResult, StorageError>
    where
        F: FnMut(ImportProgress),
    {
        let mut progress = progress;
        self.import_file_inner(source, target, cancellation, &mut progress, Some(failpoint))
    }

    fn import_file_inner<F>(
        &mut self,
        source: &Path,
        target: Option<AssetTarget>,
        cancellation: &AtomicBool,
        progress: &mut F,
        failpoint: Option<ImportFailPoint>,
    ) -> Result<ImportResult, StorageError>
    where
        F: FnMut(ImportProgress),
    {
        let root = self.require_root()?.clone();
        if cancellation.load(Ordering::Acquire) {
            return Err(StorageError::Cancelled);
        }

        let source = canonical_source(source)?;
        let source_string = source
            .to_str()
            .ok_or_else(|| StorageError::UnsupportedPathEncoding(source.clone()))?
            .to_owned();
        let job_id = next_operation_id();
        let staging_path = StorageRoot::relative_stage_path(&job_id)?;
        let target_mod_id = target.as_ref().map(|value| value.mod_id);
        let role = target.as_ref().map(|value| value.role);
        let original_name = target.as_ref().map(|value| value.original_name.clone());

        if let Some(name) = original_name.as_deref() {
            validate_original_name(name)?;
        }

        let storage = self.database.storage();
        storage.create_import_job(&NewImportJob {
            id: job_id.clone(),
            source_path: source_string,
            staging_path: staging_path.clone(),
            target_mod_id,
            asset_role: role,
            original_name,
        })?;

        if failpoint == Some(ImportFailPoint::AfterJobCreated) {
            storage.mark_import_needs_recovery(
                &job_id,
                "injected_crash",
                "failure injected after job creation",
            )?;
            return Err(StorageError::Interrupted);
        }

        let stage_path = root.stage_path(&job_id)?;
        if let Err(error) = storage.mark_import_copying(&job_id, &staging_path) {
            return Err(StorageError::Database(error));
        }

        let copied = match copy_source_to_stage(
            &source,
            &stage_path,
            cancellation,
            &job_id,
            progress,
            failpoint == Some(ImportFailPoint::DuringCopy),
        ) {
            Ok(value) => value,
            Err(StorageError::Interrupted) => {
                storage.mark_import_needs_recovery(
                    &job_id,
                    "interrupted_copy",
                    "operation stopped during source copy; recovery will remove only its journal-owned staging file",
                )?;
                return Err(StorageError::Interrupted);
            }
            Err(StorageError::Cancelled) => {
                storage.mark_import_cancelled(&job_id)?;
                if let Err(cleanup) = cleanup_stage(&root, &stage_path) {
                    return Err(StorageError::OperationAndCleanup {
                        operation: Box::new(StorageError::Cancelled),
                        cleanup: Box::new(cleanup),
                    });
                }
                storage.clear_import_staging_path(&job_id)?;
                return Err(StorageError::Cancelled);
            }
            Err(error) => {
                storage.mark_import_failed(&job_id, "copy_failed", &error.to_string())?;
                if let Err(cleanup) = cleanup_stage(&root, &stage_path) {
                    return Err(StorageError::OperationAndCleanup {
                        operation: Box::new(error),
                        cleanup: Box::new(cleanup),
                    });
                }
                storage.clear_import_staging_path(&job_id)?;
                return Err(error);
            }
        };

        storage.mark_import_staged(&job_id, &staging_path, &copied.hash, copied.byte_size)?;

        if failpoint == Some(ImportFailPoint::AfterStaged) {
            storage.mark_import_needs_recovery(
                &job_id,
                "injected_crash",
                "failure injected after staged file was flushed and journaled",
            )?;
            return Err(StorageError::Interrupted);
        }

        let relative_object = StorageRoot::relative_object_path(&copied.hash);
        let asset = match storage.prepare_finalization(
            &job_id,
            &copied.hash,
            copied.byte_size,
            &relative_object,
        ) {
            Ok(value) => value,
            Err(error) => {
                storage.mark_import_needs_recovery(
                    &job_id,
                    "metadata_prepare_failed",
                    &error.to_string(),
                )?;
                return Err(StorageError::Database(error));
            }
        };

        let reused_existing_object = match self.ensure_canonical_object(
            &root,
            &asset,
            Some(&stage_path),
            Some(cancellation),
            &job_id,
            progress,
        ) {
            Ok(value) => value,
            Err(error) => {
                storage.mark_import_needs_recovery(
                    &job_id,
                    "object_finalize_failed",
                    &error.to_string(),
                )?;
                return Err(error);
            }
        };

        if failpoint == Some(ImportFailPoint::AfterObjectFinalized) {
            storage.mark_import_needs_recovery(
                &job_id,
                "injected_crash",
                "failure injected after canonical object creation and verification",
            )?;
            return Err(StorageError::Interrupted);
        }

        let completed = match storage.complete_import(&job_id) {
            Ok(value) => value,
            Err(error) => {
                storage.mark_import_needs_recovery(
                    &job_id,
                    "metadata_commit_failed",
                    &error.to_string(),
                )?;
                return Err(StorageError::Database(error));
            }
        };

        if failpoint == Some(ImportFailPoint::AfterDatabaseCommit) {
            return Err(StorageError::Interrupted);
        }

        progress(ImportProgress {
            job_id: job_id.clone(),
            phase: ImportPhase::Cleaning,
            bytes_processed: copied.byte_size,
            total_bytes: Some(copied.byte_size),
        });

        let cleanup_warning = match cleanup_stage(&root, &stage_path) {
            Ok(()) => {
                storage.clear_import_staging_path(&job_id)?;
                None
            }
            Err(error) => Some(error.to_string()),
        };

        Ok(ImportResult {
            job_id,
            asset: completed,
            reused_existing_object,
            cleanup_warning,
        })
    }

    fn ensure_canonical_object<F>(
        &self,
        root: &StorageRoot,
        asset: &StoredAsset,
        staging: Option<&Path>,
        cancellation: Option<&AtomicBool>,
        job_id: &str,
        progress: &mut F,
    ) -> Result<bool, StorageError>
    where
        F: FnMut(ImportProgress),
    {
        let canonical =
            resolve_relative_object_path(root, &asset.relative_path, &asset.content_hash)?;
        let parent = root.ensure_object_parent(&asset.content_hash)?;
        if parent != canonical {
            return Err(StorageError::InvalidAssetPath(asset.id));
        }

        match fs::symlink_metadata(&canonical) {
            Ok(_) => {
                let (hash, size) =
                    hash_existing_file_cancellable(&root, &canonical, cancellation, |bytes| {
                        progress(ImportProgress {
                            job_id: job_id.to_owned(),
                            phase: ImportPhase::Verifying,
                            bytes_processed: bytes,
                            total_bytes: Some(asset.byte_size),
                        });
                    })?;
                if size != asset.byte_size || hash != asset.content_hash {
                    self.database
                        .storage()
                        .set_asset_state(asset.id, StoredAssetState::Quarantined)?;
                    return Err(StorageError::CorruptExistingObject(canonical));
                }
                Ok(true)
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                let stage = staging.ok_or_else(|| {
                    StorageError::InvalidPath(
                        "staged source is required to create a missing object".to_owned(),
                    )
                })?;
                root.verify_regular_file(stage)?;
                if let Some(flag) = cancellation {
                    if flag.load(Ordering::Acquire) {
                        return Err(StorageError::Cancelled);
                    }
                }
                match fs::hard_link(stage, &canonical) {
                    Ok(()) => {}
                    Err(source) if source.kind() == io::ErrorKind::AlreadyExists => {
                        let (hash, size) =
                            hash_existing_file_cancellable(root, &canonical, cancellation, |_| {})?;
                        if size != asset.byte_size || hash != asset.content_hash {
                            self.database
                                .storage()
                                .set_asset_state(asset.id, StoredAssetState::Quarantined)?;
                            return Err(StorageError::CorruptExistingObject(canonical));
                        }
                        return Ok(true);
                    }
                    Err(source) => {
                        return Err(StorageError::UnsupportedFilesystem {
                            path: canonical,
                            source,
                        });
                    }
                }

                let (hash, size) =
                    hash_existing_file_cancellable(root, &canonical, cancellation, |_| {})?;
                if size != asset.byte_size || hash != asset.content_hash {
                    self.database
                        .storage()
                        .set_asset_state(asset.id, StoredAssetState::Quarantined)?;
                    return Err(StorageError::CorruptExistingObject(canonical));
                }
                Ok(false)
            }
            Err(source) => Err(StorageError::io(
                "inspect canonical object",
                canonical,
                source,
            )),
        }
    }

    pub fn recover<F>(
        &mut self,
        cancellation: &AtomicBool,
        mut progress: F,
    ) -> Result<RecoveryReport, StorageError>
    where
        F: FnMut(ImportProgress),
    {
        let mut report = RecoveryReport::default();
        self.recover_relocation(cancellation, &mut report, &mut progress)?;
        if cancellation.load(Ordering::Acquire) {
            return Err(StorageError::Cancelled);
        }
        let root = match self.root.clone() {
            Some(root) => root,
            None => {
                let missing = self
                    .unavailable_root
                    .clone()
                    .ok_or(StorageError::StorageNotConfigured)?;
                return Err(StorageError::StorageUnavailable(missing));
            }
        };

        self.cleanup_terminal_staging(&root, &mut report)?;
        self.recover_import_jobs(&root, cancellation, &mut report, &mut progress)?;
        self.recover_pending_deletions(&root, cancellation, &mut report)?;
        Ok(report)
    }

    fn recover_import_jobs<F>(
        &mut self,
        root: &StorageRoot,
        cancellation: &AtomicBool,
        report: &mut RecoveryReport,
        progress: &mut F,
    ) -> Result<(), StorageError>
    where
        F: FnMut(ImportProgress),
    {
        loop {
            let jobs = self.database.storage().list_incomplete_import_jobs(200)?;
            if jobs.is_empty() {
                break;
            }
            let mut changed = false;
            for job in jobs {
                if cancellation.load(Ordering::Acquire) {
                    return Err(StorageError::Cancelled);
                }
                match job.state {
                    ImportJobState::Queued | ImportJobState::Copying | ImportJobState::Hashed => {
                        let stage = if job.staging_path.is_some() {
                            Some(root.stage_from_journal(&job.id, job.staging_path.as_deref())?)
                        } else {
                            None
                        };
                        if let Some(path) = stage {
                            match cleanup_stage(root, &path) {
                                Ok(()) => {}
                                Err(error) => {
                                    report.pending_recovery.push(job.id.clone());
                                    report.warnings.push(error.to_string());
                                    continue;
                                }
                            }
                        }
                        self.database.storage().mark_import_failed(
                            &job.id,
                            "interrupted_before_staging",
                            "application stopped before the import had a durable hash and staged object; the source was not removed",
                        )?;
                        if job.staging_path.is_some() {
                            self.database.storage().clear_import_staging_path(&job.id)?;
                        }
                        report.failed_incomplete_copies += 1;
                        changed = true;
                    }
                    ImportJobState::Staged
                    | ImportJobState::Finalizing
                    | ImportJobState::NeedsRecovery => {
                        if self.recover_one_import(root, cancellation, &job, report, progress)? {
                            changed = true;
                        }
                    }
                    ImportJobState::Committed
                    | ImportJobState::Cancelled
                    | ImportJobState::Failed => {}
                }
            }
            if !changed {
                break;
            }
        }
        Ok(())
    }

    fn recover_one_import<F>(
        &mut self,
        root: &StorageRoot,
        cancellation: &AtomicBool,
        job: &ImportJob,
        report: &mut RecoveryReport,
        progress: &mut F,
    ) -> Result<bool, StorageError>
    where
        F: FnMut(ImportProgress),
    {
        let (Some(expected_hash), Some(expected_size)) = (job.expected_hash, job.byte_size) else {
            let staging = match job.staging_path.as_deref() {
                Some(_) => Some(root.stage_from_journal(&job.id, job.staging_path.as_deref())?),
                None => None,
            };
            if let Some(stage) = staging {
                cleanup_stage(root, &stage)?;
            }
            self.database.storage().mark_import_failed(
                &job.id,
                "interrupted_before_hash",
                "import stopped before a durable digest and byte size were journaled; source file remains unchanged",
            )?;
            if job.staging_path.is_some() {
                self.database.storage().clear_import_staging_path(&job.id)?;
            }
            report.failed_incomplete_copies += 1;
            return Ok(true);
        };

        if let Some(asset_id) = job.resulting_asset_id {
            let existing = self
                .database
                .storage()
                .get_asset(asset_id)?
                .ok_or(StorageError::AssetNotFound(asset_id))?;
            if existing.content_hash != expected_hash || existing.byte_size != expected_size {
                self.database
                    .storage()
                    .set_asset_state(asset_id, StoredAssetState::Quarantined)?;
                self.database.storage().mark_import_needs_recovery(
                    &job.id,
                    "asset_journal_mismatch",
                    "stored asset metadata does not match the import journal; it was quarantined",
                )?;
                report.pending_recovery.push(job.id.clone());
                return Ok(false);
            }
        }

        let canonical = root.object_path(&expected_hash);
        let staging = match job.staging_path.as_deref() {
            Some(_) => Some(root.stage_from_journal(&job.id, job.staging_path.as_deref())?),
            None => None,
        };
        let mut object_ready = false;

        match fs::symlink_metadata(&canonical) {
            Ok(_) => match hash_existing_file(root, &canonical, |_| {}) {
                Ok((hash, size)) if hash == expected_hash && size == expected_size => {
                    object_ready = true;
                }
                Ok(_) => {
                    if let Some(asset_id) = job.resulting_asset_id {
                        self.database
                            .storage()
                            .set_asset_state(asset_id, StoredAssetState::Quarantined)?;
                    }
                    self.database.storage().mark_import_needs_recovery(
                            &job.id,
                            "canonical_object_mismatch",
                            "canonical object exists but its content does not match the import journal; it was preserved",
                        )?;
                    report.pending_recovery.push(job.id.clone());
                    return Ok(false);
                }
                Err(error) => {
                    self.database.storage().mark_import_needs_recovery(
                        &job.id,
                        "canonical_object_unreadable",
                        &error.to_string(),
                    )?;
                    report.pending_recovery.push(job.id.clone());
                    return Ok(false);
                }
            },
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(source) => {
                self.database.storage().mark_import_needs_recovery(
                    &job.id,
                    "canonical_object_inspection_failed",
                    &source.to_string(),
                )?;
                report.pending_recovery.push(job.id.clone());
                return Ok(false);
            }
        }

        if !object_ready {
            let Some(stage) = staging.as_deref() else {
                self.database.storage().mark_import_needs_recovery(
                    &job.id,
                    "staging_missing",
                    "neither a valid canonical object nor the journal-owned staging file exists",
                )?;
                report.pending_recovery.push(job.id.clone());
                return Ok(false);
            };
            match hash_existing_file_cancellable(root, stage, Some(cancellation), |_| {}) {
                Ok((hash, size)) if hash == expected_hash && size == expected_size => {}
                Ok(_) => {
                    self.database.storage().mark_import_needs_recovery(
                        &job.id,
                        "staging_mismatch",
                        "staging file does not match the durable hash and size; file was preserved",
                    )?;
                    report.pending_recovery.push(job.id.clone());
                    return Ok(false);
                }
                Err(error) => {
                    self.database.storage().mark_import_needs_recovery(
                        &job.id,
                        "staging_unreadable",
                        &error.to_string(),
                    )?;
                    report.pending_recovery.push(job.id.clone());
                    return Ok(false);
                }
            }
        }

        let asset = match self.database.storage().prepare_finalization(
            &job.id,
            &expected_hash,
            expected_size,
            &StorageRoot::relative_object_path(&expected_hash),
        ) {
            Ok(asset) => asset,
            Err(error) => {
                self.database.storage().mark_import_needs_recovery(
                    &job.id,
                    "asset_metadata_not_finalizable",
                    &error.to_string(),
                )?;
                report.pending_recovery.push(job.id.clone());
                return Ok(false);
            }
        };
        let job_id = job.id.clone();
        self.ensure_canonical_object(
            root,
            &asset,
            staging.as_deref(),
            Some(cancellation),
            &job_id,
            progress,
        )?;
        self.database.storage().complete_import(&job.id)?;
        if let Some(stage) = staging {
            match cleanup_stage(root, &stage) {
                Ok(()) => {
                    self.database.storage().clear_import_staging_path(&job.id)?;
                    report.cleaned_staging_files += 1;
                }
                Err(error) => report.warnings.push(format!(
                    "import {} committed, but staging cleanup failed: {error}",
                    job.id
                )),
            }
        }
        report.completed_imports += 1;
        Ok(true)
    }

    fn cleanup_terminal_staging(
        &self,
        root: &StorageRoot,
        report: &mut RecoveryReport,
    ) -> Result<(), StorageError> {
        loop {
            let jobs = self
                .database
                .storage()
                .list_terminal_import_jobs_with_staging(200)?;
            if jobs.is_empty() {
                break;
            }
            let mut cleaned = false;
            for job in jobs {
                let stage = root.stage_from_journal(&job.id, job.staging_path.as_deref())?;
                match cleanup_stage(root, &stage) {
                    Ok(()) => {
                        self.database.storage().clear_import_staging_path(&job.id)?;
                        report.cleaned_staging_files += 1;
                        cleaned = true;
                    }
                    Err(error) => report.warnings.push(format!(
                        "terminal import {} has an unremoved staging file: {error}",
                        job.id
                    )),
                }
            }
            if !cleaned {
                break;
            }
        }
        Ok(())
    }

    pub fn get_import_job(&self, job_id: &str) -> Result<Option<ImportJob>, StorageError> {
        self.database
            .storage()
            .get_import_job(job_id)
            .map_err(StorageError::from)
    }

    pub fn verify_asset(
        &self,
        asset_id: AssetId,
        cancellation: &AtomicBool,
    ) -> Result<VerificationResult, StorageError> {
        let Some(root) = &self.root else {
            let root = self.unavailable_root.clone().unwrap_or_default();
            return Ok(VerificationResult::StorageUnavailable { root });
        };
        let Some(asset) = self.database.storage().get_asset(asset_id)? else {
            return Err(StorageError::AssetNotFound(asset_id));
        };

        let path = resolve_relative_object_path(root, &asset.relative_path, &asset.content_hash)?;
        match fs::symlink_metadata(&path) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                self.database
                    .storage()
                    .set_asset_state(asset.id, StoredAssetState::Missing)?;
                return Ok(VerificationResult::Missing { asset_id });
            }
            Err(error) => {
                return Ok(VerificationResult::Unreadable {
                    asset_id,
                    detail: error.to_string(),
                });
            }
            Ok(_) => {}
        }

        match hash_existing_file_cancellable(root, &path, Some(cancellation), |_| {}) {
            Ok((_hash, size)) if size != asset.byte_size => {
                self.database
                    .storage()
                    .set_asset_state(asset.id, StoredAssetState::Quarantined)?;
                Ok(VerificationResult::SizeMismatch {
                    asset_id,
                    expected: asset.byte_size,
                    actual: size,
                })
            }
            Ok((hash, _)) if hash != asset.content_hash => {
                self.database
                    .storage()
                    .set_asset_state(asset.id, StoredAssetState::Quarantined)?;
                Ok(VerificationResult::HashMismatch { asset_id })
            }
            Ok((_, size)) => {
                self.database.storage().mark_asset_verified(
                    asset.id,
                    crate::database::UtcTimestamp::now()
                        .map_err(|error| StorageError::InvalidStorageSetting(error.to_string()))?,
                )?;
                Ok(VerificationResult::Valid {
                    asset_id,
                    byte_size: size,
                })
            }
            Err(StorageError::Cancelled) => Err(StorageError::Cancelled),
            Err(error) => Ok(VerificationResult::Unreadable {
                asset_id,
                detail: error.to_string(),
            }),
        }
    }

    pub fn verify_assets(
        &self,
        limit: usize,
        cancellation: &AtomicBool,
    ) -> Result<Vec<VerificationResult>, StorageError> {
        let mut results = Vec::new();
        let mut after = None;
        loop {
            let assets = self.database.storage().list_assets_after(after, limit)?;
            if assets.is_empty() {
                break;
            }
            for asset in assets {
                results.push(self.verify_asset(asset.id, cancellation)?);
                after = Some(asset.id);
            }
        }
        Ok(results)
    }

    pub fn relocate_to<F>(
        &mut self,
        destination: &Path,
        cancellation: &AtomicBool,
        mut progress: F,
    ) -> Result<RelocationResult, StorageError>
    where
        F: FnMut(ImportProgress),
    {
        let source = self.require_root()?.clone();
        if cancellation.load(Ordering::Acquire) {
            return Err(StorageError::Cancelled);
        }
        if !self
            .database
            .storage()
            .list_incomplete_import_jobs(1)?
            .is_empty()
        {
            return Err(StorageError::InvalidPath(
                "finish or recover active imports before relocation".to_owned(),
            ));
        }
        let candidate = canonicalize_future_path(destination)?;
        if candidate == source.canonical_path()
            || candidate.starts_with(source.canonical_path())
            || source.canonical_path().starts_with(&candidate)
        {
            return Err(StorageError::InvalidPath(
                "relocation source and destination must be disjoint directories; nested storage roots are not supported".to_owned(),
            ));
        }
        let target = StorageRoot::create(destination)?;
        if source.canonical_path() == target.canonical_path() {
            return Err(StorageError::InvalidPath(
                "destination is already the active storage root".to_owned(),
            ));
        }

        let relocation_id = next_operation_id();
        let source_json =
            encode_json_string(source.canonical_path().to_str().ok_or_else(|| {
                StorageError::UnsupportedPathEncoding(source.canonical_path().to_path_buf())
            })?);
        let target_json =
            encode_json_string(target.canonical_path().to_str().ok_or_else(|| {
                StorageError::UnsupportedPathEncoding(target.canonical_path().to_path_buf())
            })?);
        let id_json = encode_json_string(&relocation_id);
        self.database.storage().begin_relocation(
            &id_json,
            &source_json,
            &target_json,
            &encode_json_string("copying"),
        )?;

        let (copied, reused) = match self.copy_assets_for_relocation(
            &source,
            &target,
            &relocation_id,
            cancellation,
            &mut progress,
        ) {
            Ok(value) => value,
            Err(error) => {
                self.database
                    .storage()
                    .update_relocation_state(&encode_json_string("needs_recovery"))?;
                return Err(error);
            }
        };

        self.database
            .storage()
            .update_relocation_state(&encode_json_string("verified"))?;
        self.database.storage().activate_relocation(&target_json)?;
        let source_path = source.canonical_path().to_path_buf();
        let target_path = target.canonical_path().to_path_buf();
        self.root = Some(target);
        self.unavailable_root = None;

        Ok(RelocationResult {
            source_root: source_path,
            destination_root: target_path,
            copied_assets: copied,
            reused_destination_assets: reused,
            old_root_retained: true,
        })
    }

    fn copy_assets_for_relocation<F>(
        &self,
        source: &StorageRoot,
        target: &StorageRoot,
        relocation_id: &str,
        cancellation: &AtomicBool,
        progress: &mut F,
    ) -> Result<(u64, u64), StorageError>
    where
        F: FnMut(ImportProgress),
    {
        let mut after = None;
        let mut copied = 0_u64;
        let mut reused = 0_u64;
        loop {
            let assets = self.database.storage().list_assets_after(after, 200)?;
            if assets.is_empty() {
                break;
            }
            for asset in assets {
                if cancellation.load(Ordering::Acquire) {
                    return Err(StorageError::Cancelled);
                }
                after = Some(asset.id);
                if asset.state != StoredAssetState::Available {
                    return Err(StorageError::InvalidPath(format!(
                        "relocation stopped because asset {} is in state {:?}; verify or resolve it before retrying",
                        asset.id.get(),
                        asset.state
                    )));
                }

                let source_path = resolve_relative_object_path(
                    source,
                    &asset.relative_path,
                    &asset.content_hash,
                )?;
                let (source_hash, source_size) = hash_existing_file_cancellable(
                    source,
                    &source_path,
                    Some(cancellation),
                    |_| {},
                )?;
                if source_hash != asset.content_hash || source_size != asset.byte_size {
                    return Err(StorageError::CorruptExistingObject(source_path));
                }

                let target_path = target.ensure_object_parent(&asset.content_hash)?;
                match fs::symlink_metadata(&target_path) {
                    Ok(_) => {
                        let (hash, size) = hash_existing_file_cancellable(
                            target,
                            &target_path,
                            Some(cancellation),
                            |_| {},
                        )?;
                        if hash != asset.content_hash || size != asset.byte_size {
                            return Err(StorageError::CorruptExistingObject(target_path));
                        }
                        reused += 1;
                        continue;
                    }
                    Err(error) if error.kind() == io::ErrorKind::NotFound => {}
                    Err(source_error) => {
                        return Err(StorageError::io(
                            "inspect relocation destination object",
                            target_path,
                            source_error,
                        ));
                    }
                }

                let stage = target.relocation_stage_path(relocation_id, asset.id)?;
                match fs::symlink_metadata(&stage) {
                    Ok(_) => {
                        let (hash, size) = hash_existing_file_cancellable(
                            target,
                            &stage,
                            Some(cancellation),
                            |_| {},
                        )?;
                        if hash != asset.content_hash || size != asset.byte_size {
                            return Err(StorageError::CorruptExistingObject(stage));
                        }
                    }
                    Err(error) if error.kind() == io::ErrorKind::NotFound => {
                        copy_verified_object(
                            source,
                            &source_path,
                            target,
                            &stage,
                            &asset,
                            cancellation,
                            |bytes| {
                                progress(ImportProgress {
                                    job_id: relocation_id.to_owned(),
                                    phase: ImportPhase::Relocating,
                                    bytes_processed: bytes,
                                    total_bytes: Some(asset.byte_size),
                                });
                            },
                        )?;
                    }
                    Err(source_error) => {
                        return Err(StorageError::io(
                            "inspect relocation staging file",
                            stage,
                            source_error,
                        ));
                    }
                }

                match fs::hard_link(&stage, &target_path) {
                    Ok(()) => {}
                    Err(source_error) if source_error.kind() == io::ErrorKind::AlreadyExists => {
                        let (hash, size) = hash_existing_file_cancellable(
                            target,
                            &target_path,
                            Some(cancellation),
                            |_| {},
                        )?;
                        if hash != asset.content_hash || size != asset.byte_size {
                            return Err(StorageError::CorruptExistingObject(target_path));
                        }
                        reused += 1;
                    }
                    Err(source_error) => {
                        return Err(StorageError::UnsupportedFilesystem {
                            path: target_path,
                            source: source_error,
                        });
                    }
                }
                let (hash, size) = hash_existing_file_cancellable(
                    target,
                    &target_path,
                    Some(cancellation),
                    |_| {},
                )?;
                if hash != asset.content_hash || size != asset.byte_size {
                    return Err(StorageError::CorruptExistingObject(target_path));
                }
                cleanup_stage(target, &stage)?;
                copied += 1;
            }
        }
        Ok((copied, reused))
    }

    fn verify_relocation_target(
        &self,
        target: &StorageRoot,
        cancellation: &AtomicBool,
    ) -> Result<bool, StorageError> {
        let mut after = None;
        loop {
            let assets = self.database.storage().list_assets_after(after, 200)?;
            if assets.is_empty() {
                break;
            }
            for asset in assets {
                if cancellation.load(Ordering::Acquire) {
                    return Err(StorageError::Cancelled);
                }
                after = Some(asset.id);
                if asset.state != StoredAssetState::Available {
                    continue;
                }
                let path = resolve_relative_object_path(
                    target,
                    &asset.relative_path,
                    &asset.content_hash,
                )?;
                let (hash, size) =
                    hash_existing_file_cancellable(target, &path, Some(cancellation), |_| {})?;
                if hash != asset.content_hash || size != asset.byte_size {
                    return Ok(false);
                }
            }
        }
        Ok(true)
    }

    fn recover_relocation<F>(
        &mut self,
        cancellation: &AtomicBool,
        report: &mut RecoveryReport,
        progress: &mut F,
    ) -> Result<(), StorageError>
    where
        F: FnMut(ImportProgress),
    {
        let Some(journal) = self.database.storage().relocation_journal()? else {
            return Ok(());
        };
        if cancellation.load(Ordering::Acquire) {
            return Err(StorageError::Cancelled);
        }
        let source = PathBuf::from(decode_json_string(&journal.source_json)?);
        let destination = PathBuf::from(decode_json_string(&journal.target_json)?);
        let id = decode_json_string(&journal.id_json)?;

        let source_canonical = fs::canonicalize(&source).unwrap_or(source.clone());
        let target = StorageRoot::create(&destination)?;
        let (copied, reused) = if let Some(active_root) = self.root.as_ref() {
            if active_root.canonical_path() != source_canonical {
                report.pending_recovery.push(format!(
                    "relocation {id}: active root no longer matches journaled source; old data has been preserved"
                ));
                return Ok(());
            }
            match self.copy_assets_for_relocation(active_root, &target, &id, cancellation, progress)
            {
                Ok(value) => value,
                Err(StorageError::Cancelled) => return Err(StorageError::Cancelled),
                Err(error) => {
                    report
                        .pending_recovery
                        .push(format!("relocation {id}: {error}"));
                    return Ok(());
                }
            }
        } else {
            match self.verify_relocation_target(&target, cancellation) {
                Ok(true) => (0, 0),
                Ok(false) => {
                    report.pending_recovery.push(format!(
                        "relocation {id}: configured source is unavailable and destination is not completely verified"
                    ));
                    return Ok(());
                }
                Err(error) => {
                    report
                        .pending_recovery
                        .push(format!("relocation {id}: {error}"));
                    return Ok(());
                }
            }
        };

        let encoded_target =
            encode_json_string(target.canonical_path().to_str().ok_or_else(|| {
                StorageError::UnsupportedPathEncoding(target.canonical_path().to_path_buf())
            })?);
        self.database
            .storage()
            .update_relocation_state(&encode_json_string("verified"))?;
        self.database
            .storage()
            .activate_relocation(&encoded_target)?;
        self.root = Some(target);
        self.unavailable_root = None;
        report.warnings.push(format!(
            "recovered relocation {id}: copied {copied} asset(s), reused {reused}; original root retained"
        ));
        Ok(())
    }

    pub fn trash_asset(
        &mut self,
        asset_id: AssetId,
        cancellation: &AtomicBool,
    ) -> Result<PathBuf, StorageError> {
        let root = self.require_root()?.clone();
        if cancellation.load(Ordering::Acquire) {
            return Err(StorageError::Cancelled);
        }
        let asset = self
            .database
            .storage()
            .get_asset(asset_id)?
            .ok_or(StorageError::AssetNotFound(asset_id))?;
        let references = self.database.storage().asset_reference_count(asset_id)?;
        if references > 0 {
            return Err(StorageError::ReferencedAsset {
                asset_id,
                reference_count: references,
            });
        }

        if asset.state != StoredAssetState::PendingDelete {
            self.database.storage().begin_asset_delete(asset_id)?;
        }
        self.move_pending_delete_to_trash(&root, &asset, Some(cancellation))?;
        let trash = root.trash_path(asset.id, &asset.content_hash);
        Ok(trash)
    }

    fn recover_pending_deletions(
        &self,
        root: &StorageRoot,
        cancellation: &AtomicBool,
        report: &mut RecoveryReport,
    ) -> Result<(), StorageError> {
        let mut after = None;
        loop {
            let assets = self.database.storage().list_assets_after(after, 200)?;
            if assets.is_empty() {
                break;
            }
            for asset in assets {
                if cancellation.load(Ordering::Acquire) {
                    return Err(StorageError::Cancelled);
                }
                after = Some(asset.id);
                if asset.state != StoredAssetState::PendingDelete {
                    continue;
                }
                match self.move_pending_delete_to_trash(root, &asset, Some(cancellation)) {
                    Ok(()) => report.recovered_deletions += 1,
                    Err(StorageError::Cancelled) => return Err(StorageError::Cancelled),
                    Err(error) => report.warnings.push(format!(
                        "pending-delete asset {} remains preserved: {error}",
                        asset.id.get()
                    )),
                }
            }
        }
        Ok(())
    }

    fn move_pending_delete_to_trash(
        &self,
        root: &StorageRoot,
        asset: &StoredAsset,
        cancellation: Option<&AtomicBool>,
    ) -> Result<(), StorageError> {
        if cancellation.is_some_and(|flag| flag.load(Ordering::Acquire)) {
            return Err(StorageError::Cancelled);
        }
        let refs = self.database.storage().asset_reference_count(asset.id)?;
        if refs > 0 {
            return Err(StorageError::ReferencedAsset {
                asset_id: asset.id,
                reference_count: refs,
            });
        }

        let source = resolve_relative_object_path(root, &asset.relative_path, &asset.content_hash)?;
        let trash = root.trash_path(asset.id, &asset.content_hash);
        match fs::symlink_metadata(&trash) {
            Ok(_) => {
                let (hash, size) =
                    hash_existing_file_cancellable(root, &trash, cancellation, |_| {})?;
                if hash != asset.content_hash || size != asset.byte_size {
                    return Err(StorageError::CorruptExistingObject(trash));
                }
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                match fs::symlink_metadata(&source) {
                    Ok(_) => {
                        let (hash, size) =
                            hash_existing_file_cancellable(root, &source, cancellation, |_| {})?;
                        if hash != asset.content_hash || size != asset.byte_size {
                            return Err(StorageError::CorruptExistingObject(source));
                        }
                        match fs::hard_link(&source, &trash) {
                            Ok(()) => {}
                            Err(source_error)
                                if source_error.kind() == io::ErrorKind::AlreadyExists => {}
                            Err(source_error) => {
                                return Err(StorageError::UnsupportedFilesystem {
                                    path: trash,
                                    source: source_error,
                                });
                            }
                        }
                    }
                    Err(source_error) if source_error.kind() == io::ErrorKind::NotFound => {
                        self.database
                            .storage()
                            .set_asset_state(asset.id, StoredAssetState::Missing)?;
                        return Err(StorageError::AssetObjectMissing(source));
                    }
                    Err(source_error) => {
                        return Err(StorageError::io(
                            "inspect object for deletion",
                            source,
                            source_error,
                        ));
                    }
                }
            }
            Err(source_error) => {
                return Err(StorageError::io(
                    "inspect trash object",
                    trash,
                    source_error,
                ));
            }
        }

        // A verified trash hard link now preserves the bytes. Removing only the derived canonical
        // path cannot affect other links; the database row remains pending_delete for auditability.
        if fs::symlink_metadata(&source).is_ok() {
            let (hash, size) = hash_existing_file_cancellable(root, &source, cancellation, |_| {})?;
            if hash != asset.content_hash || size != asset.byte_size {
                return Err(StorageError::CorruptExistingObject(source));
            }
            if cancellation.is_some_and(|flag| flag.load(Ordering::Acquire)) {
                return Err(StorageError::Cancelled);
            }
            fs::remove_file(&source).map_err(|source_error| {
                StorageError::io(
                    "move canonical object into managed trash",
                    source,
                    source_error,
                )
            })?;
        }
        Ok(())
    }

    fn require_root(&self) -> Result<&StorageRoot, StorageError> {
        if let Some(root) = &self.root {
            return Ok(root);
        }
        if let Some(path) = &self.unavailable_root {
            return Err(StorageError::StorageUnavailable(path.clone()));
        }
        Err(StorageError::StorageNotConfigured)
    }
}

fn canonicalize_future_path(path: &Path) -> Result<PathBuf, StorageError> {
    super::paths::validate_user_root_path(path)?;
    if fs::symlink_metadata(path).is_ok() {
        return fs::canonicalize(path).map_err(|source| {
            StorageError::io("canonicalize relocation destination", path, source)
        });
    }

    let mut ancestor = path.to_path_buf();
    let mut suffix = Vec::new();
    loop {
        match fs::symlink_metadata(&ancestor) {
            Ok(metadata) => {
                if metadata.file_type().is_symlink()
                    || is_reparse_point(&metadata)
                    || !metadata.is_dir()
                {
                    return Err(StorageError::UnsafePath(ancestor));
                }
                let mut resolved = fs::canonicalize(&ancestor).map_err(|source| {
                    StorageError::io("canonicalize relocation parent", &ancestor, source)
                })?;
                for component in suffix.iter().rev() {
                    resolved.push(component);
                }
                return Ok(resolved);
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                let name = ancestor.file_name().ok_or_else(|| {
                    StorageError::InvalidPath(
                        "relocation destination has no existing parent".to_owned(),
                    )
                })?;
                suffix.push(name.to_os_string());
                let parent = ancestor.parent().ok_or_else(|| {
                    StorageError::InvalidPath(
                        "relocation destination has no existing parent".to_owned(),
                    )
                })?;
                ancestor = parent.to_path_buf();
            }
            Err(source) => {
                return Err(StorageError::io(
                    "inspect relocation destination parent",
                    &ancestor,
                    source,
                ));
            }
        }
    }
}

fn canonical_source(path: &Path) -> Result<PathBuf, StorageError> {
    let metadata = fs::symlink_metadata(path)
        .map_err(|source| StorageError::io("inspect import source", path, source))?;
    ensure_source_regular(path, &metadata)?;
    let canonical = fs::canonicalize(path)
        .map_err(|source| StorageError::io("resolve import source", path, source))?;
    let canonical_metadata = fs::symlink_metadata(&canonical)
        .map_err(|source| StorageError::io("inspect resolved import source", &canonical, source))?;
    ensure_source_regular(&canonical, &canonical_metadata)?;
    Ok(canonical)
}

fn ensure_source_regular(path: &Path, metadata: &fs::Metadata) -> Result<(), StorageError> {
    if metadata.file_type().is_symlink() || is_reparse_point(metadata) || !metadata.is_file() {
        return Err(StorageError::SourceNotRegular(path.to_path_buf()));
    }
    Ok(())
}

#[cfg(windows)]
fn is_reparse_point(metadata: &fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    metadata.file_attributes() & 0x0400 != 0
}

#[cfg(not(windows))]
fn is_reparse_point(_metadata: &fs::Metadata) -> bool {
    false
}

fn open_source(path: &Path) -> Result<File, StorageError> {
    let mut options = OpenOptions::new();
    options.read(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        // FILE_FLAG_OPEN_REPARSE_POINT: open the path itself rather than following a reparse point.
        options.custom_flags(0x0020_0000);
    }
    let file = options
        .open(path)
        .map_err(|source| StorageError::io("open import source", path, source))?;
    let metadata = file
        .metadata()
        .map_err(|source| StorageError::io("inspect open import source", path, source))?;
    ensure_source_regular(path, &metadata)?;
    Ok(file)
}

fn copy_source_to_stage<F>(
    source: &Path,
    stage: &Path,
    cancellation: &AtomicBool,
    job_id: &str,
    progress: &mut F,
    inject_during_copy: bool,
) -> Result<CopyResult, StorageError>
where
    F: FnMut(ImportProgress),
{
    let mut source_file = open_source(source)?;
    let before = source_file.metadata().map_err(|source_error| {
        StorageError::io("inspect source before copy", source, source_error)
    })?;
    let mut stage_file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(stage)
        .map_err(|source_error| {
            StorageError::io("create import staging file", stage, source_error)
        })?;

    let mut hasher = Hasher::new();
    let mut buffer = vec![0_u8; COPY_BUFFER_BYTES];
    let mut byte_size = 0_u64;
    let mut last_reported = 0_u64;
    loop {
        if cancellation.load(Ordering::Acquire) {
            return Err(StorageError::Cancelled);
        }
        let read = loop {
            match source_file.read(&mut buffer) {
                Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
                value => break value,
            }
        }
        .map_err(|source_error| StorageError::io("read import source", source, source_error))?;

        if read == 0 {
            break;
        }
        stage_file
            .write_all(&buffer[..read])
            .map_err(|source_error| {
                StorageError::io("write import staging file", stage, source_error)
            })?;
        hasher.update(&buffer[..read]);
        byte_size = byte_size
            .checked_add(read as u64)
            .ok_or_else(|| StorageError::InvalidPath("file size overflow".to_owned()))?;

        if byte_size.saturating_sub(last_reported) >= PROGRESS_INTERVAL_BYTES {
            progress(ImportProgress {
                job_id: job_id.to_owned(),
                phase: ImportPhase::Copying,
                bytes_processed: byte_size,
                total_bytes: Some(before.len()),
            });
            last_reported = byte_size;
        }
        if inject_during_copy {
            return Err(StorageError::Interrupted);
        }
    }

    stage_file.sync_all().map_err(|source_error| {
        StorageError::io("flush import staging file", stage, source_error)
    })?;
    drop(stage_file);

    let after = source_file.metadata().map_err(|source_error| {
        StorageError::io("inspect source after copy", source, source_error)
    })?;
    let before_modified = before.modified().ok();
    let after_modified = after.modified().ok();
    if byte_size != before.len()
        || before.len() != after.len()
        || (before_modified.is_some()
            && after_modified.is_some()
            && before_modified != after_modified)
    {
        return Err(StorageError::SourceChanged(source.to_path_buf()));
    }

    progress(ImportProgress {
        job_id: job_id.to_owned(),
        phase: ImportPhase::Copying,
        bytes_processed: byte_size,
        total_bytes: Some(byte_size),
    });
    Ok(CopyResult {
        hash: *hasher.finalize().as_bytes(),
        byte_size,
    })
}

fn copy_verified_object<F>(
    source_root: &StorageRoot,
    source: &Path,
    target_root: &StorageRoot,
    stage: &Path,
    asset: &StoredAsset,
    cancellation: &AtomicBool,
    mut progress: F,
) -> Result<(), StorageError>
where
    F: FnMut(u64),
{
    let mut source_file = open_source(source)?;
    let before = source_file.metadata().map_err(|source_error| {
        StorageError::io("inspect relocation source", source, source_error)
    })?;
    let _ = source_root.verify_regular_file(source)?;
    let mut stage_file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(stage)
        .map_err(|source_error| {
            StorageError::io("create relocation staging file", stage, source_error)
        })?;
    let mut hasher = Hasher::new();
    let mut buffer = vec![0_u8; COPY_BUFFER_BYTES];
    let mut byte_size = 0_u64;

    loop {
        if cancellation.load(Ordering::Acquire) {
            return Err(StorageError::Cancelled);
        }
        let read = loop {
            match source_file.read(&mut buffer) {
                Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
                value => break value,
            }
        }
        .map_err(|source_error| StorageError::io("read relocation source", source, source_error))?;
        if read == 0 {
            break;
        }
        stage_file
            .write_all(&buffer[..read])
            .map_err(|source_error| {
                StorageError::io("write relocation staging file", stage, source_error)
            })?;
        hasher.update(&buffer[..read]);
        byte_size = byte_size
            .checked_add(read as u64)
            .ok_or_else(|| StorageError::InvalidPath("relocation size overflow".to_owned()))?;
        progress(byte_size);
    }
    stage_file.sync_all().map_err(|source_error| {
        StorageError::io("flush relocation staging file", stage, source_error)
    })?;
    drop(stage_file);
    let after = source_file.metadata().map_err(|source_error| {
        StorageError::io("inspect relocation source after copy", source, source_error)
    })?;
    if byte_size != asset.byte_size
        || hasher.finalize().as_bytes() != &asset.content_hash
        || before.len() != after.len()
        || before
            .modified()
            .ok()
            .is_some_and(|value| after.modified().ok() != Some(value))
    {
        return Err(StorageError::SourceChanged(source.to_path_buf()));
    }
    target_root.verify_regular_file(stage)?;
    Ok(())
}

fn hash_existing_file<F>(
    root: &StorageRoot,
    path: &Path,
    progress: F,
) -> Result<([u8; 32], u64), StorageError>
where
    F: FnMut(u64),
{
    hash_existing_file_cancellable(root, path, None, progress)
}

fn hash_existing_file_cancellable<F>(
    root: &StorageRoot,
    path: &Path,
    cancellation: Option<&AtomicBool>,
    mut progress: F,
) -> Result<([u8; 32], u64), StorageError>
where
    F: FnMut(u64),
{
    root.verify_regular_file(path)?;
    let mut file = open_source(path)?;
    let mut buffer = vec![0_u8; COPY_BUFFER_BYTES];
    let mut hasher = Hasher::new();
    let mut size = 0_u64;
    let mut last_reported = 0_u64;

    loop {
        if cancellation.is_some_and(|flag| flag.load(Ordering::Acquire)) {
            return Err(StorageError::Cancelled);
        }
        let read = loop {
            match file.read(&mut buffer) {
                Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
                value => break value,
            }
        }
        .map_err(|source| StorageError::io("read managed object", path, source))?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
        size = size
            .checked_add(read as u64)
            .ok_or_else(|| StorageError::InvalidPath("managed object size overflow".to_owned()))?;
        if size.saturating_sub(last_reported) >= PROGRESS_INTERVAL_BYTES {
            progress(size);
            last_reported = size;
        }
    }

    Ok((*hasher.finalize().as_bytes(), size))
}

fn cleanup_stage(root: &StorageRoot, path: &Path) -> Result<(), StorageError> {
    root.ensure_contained(path)?;
    match fs::symlink_metadata(path) {
        Ok(_) => {
            root.verify_regular_file(path)?;
            fs::remove_file(path).map_err(|source| {
                StorageError::io("remove journal-owned staging file", path, source)
            })
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(source) => Err(StorageError::io(
            "inspect journal-owned staging file",
            path,
            source,
        )),
    }
}

fn validate_original_name(name: &str) -> Result<(), StorageError> {
    if name.trim().is_empty() || name.len() > 512 {
        return Err(StorageError::InvalidPath(
            "original display filename must be non-empty and at most 512 UTF-8 bytes".to_owned(),
        ));
    }
    Ok(())
}

fn next_operation_id() -> String {
    let counter = NEXT_OPERATION_ID.fetch_add(1, Ordering::Relaxed);
    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_nanos());
    format!("{:x}-{:x}-{:x}", std::process::id(), timestamp, counter)
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum ImportFailPoint {
    AfterJobCreated,
    DuringCopy,
    AfterStaged,
    AfterObjectFinalized,
    AfterDatabaseCommit,
}

#[derive(Clone, Copy)]
struct CopyResult {
    hash: [u8; 32],
    byte_size: u64,
}

const PROGRESS_INTERVAL_BYTES: u64 = 4 * 1024 * 1024;

#[cfg(test)]
mod tests {
    use super::*;

    pub(super) fn failpoint_after_stage() -> ImportFailPoint {
        ImportFailPoint::AfterStaged
    }

    pub(super) fn failpoint_after_object() -> ImportFailPoint {
        ImportFailPoint::AfterObjectFinalized
    }
}
