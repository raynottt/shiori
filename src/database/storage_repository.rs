use rusqlite::{
    Connection, OptionalExtension, Row, Transaction, TransactionBehavior,
    types::{Type, ValueRef},
};

use super::{
    error::{DatabaseError, EntityKind},
    ids::{AssetId, ModId, UtcTimestamp},
};

const SETTING_ROOT: &str = "storage.root.v1";
const SETTING_RELOCATION_ID: &str = "storage.relocation.id";
const SETTING_RELOCATION_SOURCE: &str = "storage.relocation.source";
const SETTING_RELOCATION_TARGET: &str = "storage.relocation.target";
const SETTING_RELOCATION_STATE: &str = "storage.relocation.state";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum StoredAssetState {
    Staging,
    Available,
    Missing,
    Quarantined,
    PendingDelete,
}

impl StoredAssetState {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Staging => "staging",
            Self::Available => "available",
            Self::Missing => "missing",
            Self::Quarantined => "quarantined",
            Self::PendingDelete => "pending_delete",
        }
    }

    fn parse(value: &str) -> Option<Self> {
        match value {
            "staging" => Some(Self::Staging),
            "available" => Some(Self::Available),
            "missing" => Some(Self::Missing),
            "quarantined" => Some(Self::Quarantined),
            "pending_delete" => Some(Self::PendingDelete),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ImportJobState {
    Queued,
    Copying,
    Hashed,
    Staged,
    Finalizing,
    Committed,
    Cancelled,
    Failed,
    NeedsRecovery,
}

impl ImportJobState {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Queued => "queued",
            Self::Copying => "copying",
            Self::Hashed => "hashed",
            Self::Staged => "staged",
            Self::Finalizing => "finalizing",
            Self::Committed => "committed",
            Self::Cancelled => "cancelled",
            Self::Failed => "failed",
            Self::NeedsRecovery => "needs_recovery",
        }
    }

    pub const fn is_terminal(self) -> bool {
        matches!(self, Self::Committed | Self::Cancelled | Self::Failed)
    }

    fn parse(value: &str) -> Option<Self> {
        match value {
            "queued" => Some(Self::Queued),
            "copying" => Some(Self::Copying),
            "hashed" => Some(Self::Hashed),
            "staged" => Some(Self::Staged),
            "finalizing" => Some(Self::Finalizing),
            "committed" => Some(Self::Committed),
            "cancelled" => Some(Self::Cancelled),
            "failed" => Some(Self::Failed),
            "needs_recovery" => Some(Self::NeedsRecovery),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AssetRole {
    Archive,
    Patch,
    Documentation,
    Preview,
    Other,
}

impl AssetRole {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Archive => "archive",
            Self::Patch => "patch",
            Self::Documentation => "documentation",
            Self::Preview => "preview",
            Self::Other => "other",
        }
    }

    fn parse(value: &str) -> Option<Self> {
        match value {
            "archive" => Some(Self::Archive),
            "patch" => Some(Self::Patch),
            "documentation" => Some(Self::Documentation),
            "preview" => Some(Self::Preview),
            "other" => Some(Self::Other),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StoredAsset {
    pub id: AssetId,
    pub content_hash: [u8; 32],
    pub byte_size: u64,
    pub relative_path: String,
    pub state: StoredAssetState,
    pub created_at: UtcTimestamp,
    pub verified_at: Option<UtcTimestamp>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ImportJob {
    pub id: String,
    pub state: ImportJobState,
    pub source_path: String,
    pub staging_path: Option<String>,
    pub expected_hash: Option<[u8; 32]>,
    pub byte_size: Option<u64>,
    pub resulting_asset_id: Option<AssetId>,
    pub target_mod_id: Option<ModId>,
    pub asset_role: Option<AssetRole>,
    pub original_name: Option<String>,
    pub error_code: Option<String>,
    pub error_detail: Option<String>,
    pub created_at: UtcTimestamp,
    pub updated_at: UtcTimestamp,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NewImportJob {
    pub id: String,
    pub source_path: String,
    pub staging_path: String,
    pub target_mod_id: Option<ModId>,
    pub asset_role: Option<AssetRole>,
    pub original_name: Option<String>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RelocationJournal {
    pub id_json: String,
    pub source_json: String,
    pub target_json: String,
    pub state_json: String,
}

pub struct StorageRepository<'connection> {
    connection: &'connection Connection,
}

impl<'connection> StorageRepository<'connection> {
    pub(crate) fn new(connection: &'connection Connection) -> Self {
        Self { connection }
    }

    pub fn create_import_job(&self, new_job: &NewImportJob) -> Result<ImportJob, DatabaseError> {
        validate_text("import job ID", &new_job.id, 128)?;
        validate_text("import source path", &new_job.source_path, 32_768)?;
        validate_text("import staging path", &new_job.staging_path, 512)?;
        validate_optional_role(
            new_job.target_mod_id,
            new_job.asset_role,
            new_job.original_name.as_deref(),
        )?;
        if let Some(name) = new_job.original_name.as_deref() {
            validate_text("original filename", name, 512)?;
        }
        let now =
            UtcTimestamp::now().map_err(|error| DatabaseError::InvalidInput(error.to_string()))?;
        self.connection.execute(
            "INSERT INTO import_jobs
                (id, state, source_path, staging_path, target_mod_id, asset_role, original_name,
                 created_at, updated_at)
             VALUES (?1, 'queued', ?2, ?3, ?4, ?5, ?6, ?7, ?7)",
            (
                &new_job.id,
                &new_job.source_path,
                &new_job.staging_path,
                new_job.target_mod_id,
                new_job.asset_role.map(AssetRole::as_str),
                &new_job.original_name,
                now,
            ),
        )?;
        self.get_import_job(&new_job.id)?.ok_or_else(|| {
            DatabaseError::InvalidInput("created import job could not be read".to_owned())
        })
    }

    pub fn get_import_job(&self, id: &str) -> Result<Option<ImportJob>, DatabaseError> {
        self.connection
            .query_row(
                "SELECT id, state, source_path, staging_path, expected_hash, byte_size,
                        resulting_asset_id, target_mod_id, asset_role, original_name,
                        error_code, error_detail, created_at, updated_at
                 FROM import_jobs WHERE id = ?1",
                [id],
                map_import_job,
            )
            .optional()
            .map_err(DatabaseError::from_sqlite)
    }

    pub fn list_incomplete_import_jobs(
        &self,
        limit: usize,
    ) -> Result<Vec<ImportJob>, DatabaseError> {
        let limit = checked_limit(limit)?;
        let mut statement = self.connection.prepare(
            "SELECT id, state, source_path, staging_path, expected_hash, byte_size,
                    resulting_asset_id, target_mod_id, asset_role, original_name,
                    error_code, error_detail, created_at, updated_at
             FROM import_jobs
             WHERE state NOT IN ('committed', 'cancelled', 'failed')
             ORDER BY updated_at ASC, id ASC LIMIT ?1",
        )?;
        let rows = statement.query_map([limit], map_import_job)?;
        rows.collect::<rusqlite::Result<Vec<_>>>()
            .map_err(DatabaseError::from_sqlite)
    }

    pub fn list_terminal_import_jobs_with_staging(
        &self,
        limit: usize,
    ) -> Result<Vec<ImportJob>, DatabaseError> {
        let limit = checked_limit(limit)?;
        let mut statement = self.connection.prepare(
            "SELECT id, state, source_path, staging_path, expected_hash, byte_size,
                    resulting_asset_id, target_mod_id, asset_role, original_name,
                    error_code, error_detail, created_at, updated_at
             FROM import_jobs
             WHERE state IN ('committed', 'cancelled', 'failed') AND staging_path IS NOT NULL
             ORDER BY updated_at ASC, id ASC LIMIT ?1",
        )?;
        let rows = statement.query_map([limit], map_import_job)?;
        rows.collect::<rusqlite::Result<Vec<_>>>()
            .map_err(DatabaseError::from_sqlite)
    }

    /// Clears a staging reference only after the exact journal-owned file was removed.
    pub fn clear_import_staging_path(&self, id: &str) -> Result<(), DatabaseError> {
        let changed = self.connection.execute(
            "UPDATE import_jobs SET staging_path = NULL, updated_at = ?1
             WHERE id = ?2 AND state IN ('committed', 'cancelled', 'failed')",
            (
                UtcTimestamp::now()
                    .map_err(|error| DatabaseError::InvalidInput(error.to_string()))?,
                id,
            ),
        )?;
        if changed == 0 {
            return Err(DatabaseError::InvalidInput(format!(
                "import job {id} is not terminal or does not exist"
            )));
        }
        Ok(())
    }

    pub fn list_import_jobs_for_asset(
        &self,
        asset_id: AssetId,
        limit: usize,
    ) -> Result<Vec<ImportJob>, DatabaseError> {
        let limit = checked_limit(limit)?;
        let mut statement = self.connection.prepare(
            "SELECT id, state, source_path, staging_path, expected_hash, byte_size,
                    resulting_asset_id, target_mod_id, asset_role, original_name,
                    error_code, error_detail, created_at, updated_at
             FROM import_jobs WHERE resulting_asset_id = ?1
             ORDER BY updated_at DESC, id ASC LIMIT ?2",
        )?;
        let rows = statement.query_map((asset_id, limit), map_import_job)?;
        rows.collect::<rusqlite::Result<Vec<_>>>()
            .map_err(DatabaseError::from_sqlite)
    }

    pub fn mark_import_copying(&self, id: &str, staging_path: &str) -> Result<(), DatabaseError> {
        validate_text("staging path", staging_path, 512)?;
        self.update_job_state(id, "copying", Some(staging_path), None, None, None, None)
    }

    pub fn mark_import_staged(
        &self,
        id: &str,
        staging_path: &str,
        hash: &[u8; 32],
        byte_size: u64,
    ) -> Result<(), DatabaseError> {
        validate_text("staging path", staging_path, 512)?;
        let byte_size = i64::try_from(byte_size).map_err(|_| {
            DatabaseError::InvalidInput("asset exceeds SQLite signed byte-size range".to_owned())
        })?;
        self.update_job_state(
            id,
            "staged",
            Some(staging_path),
            Some(hash),
            Some(byte_size),
            None,
            None,
        )
    }

    pub fn mark_import_needs_recovery(
        &self,
        id: &str,
        code: &str,
        detail: &str,
    ) -> Result<(), DatabaseError> {
        self.update_job_state(
            id,
            "needs_recovery",
            None,
            None,
            None,
            Some(code),
            Some(detail),
        )
    }

    pub fn mark_import_failed(
        &self,
        id: &str,
        code: &str,
        detail: &str,
    ) -> Result<(), DatabaseError> {
        self.update_job_state(id, "failed", None, None, None, Some(code), Some(detail))
    }

    pub fn mark_import_cancelled(&self, id: &str) -> Result<(), DatabaseError> {
        self.update_job_state(
            id,
            "cancelled",
            None,
            None,
            None,
            Some("cancelled"),
            Some("cancelled by caller"),
        )
    }

    fn update_job_state(
        &self,
        id: &str,
        state: &str,
        staging_path: Option<&str>,
        hash: Option<&[u8; 32]>,
        byte_size: Option<i64>,
        error_code: Option<&str>,
        error_detail: Option<&str>,
    ) -> Result<(), DatabaseError> {
        validate_text("import job ID", id, 128)?;
        if let Some(value) = error_code {
            validate_text("import error code", value, 128)?;
        }
        if let Some(value) = error_detail {
            validate_text("import error detail", value, 16_384)?;
        }
        let now =
            UtcTimestamp::now().map_err(|error| DatabaseError::InvalidInput(error.to_string()))?;
        let changed = self.connection.execute(
            "UPDATE import_jobs
             SET state = ?1,
                 staging_path = COALESCE(?2, staging_path),
                 expected_hash = COALESCE(?3, expected_hash),
                 byte_size = COALESCE(?4, byte_size),
                 error_code = ?5,
                 error_detail = ?6,
                 updated_at = ?7
             WHERE id = ?8",
            (
                state,
                staging_path,
                hash.map(|value| value.as_slice()),
                byte_size,
                error_code,
                error_detail,
                now,
                id,
            ),
        )?;
        if changed == 0 {
            return Err(DatabaseError::InvalidInput(format!(
                "import job {id} does not exist"
            )));
        }
        Ok(())
    }

    /// Inserts a staging asset row if the content identity is new, then durably associates it
    /// with the journal before a filesystem object is exposed at its canonical path.
    pub fn prepare_finalization(
        &self,
        job_id: &str,
        hash: &[u8; 32],
        byte_size: u64,
        relative_path: &str,
    ) -> Result<StoredAsset, DatabaseError> {
        validate_text("import job ID", job_id, 128)?;
        validate_text("asset relative path", relative_path, 512)?;
        let byte_size = i64::try_from(byte_size).map_err(|_| {
            DatabaseError::InvalidInput("asset exceeds SQLite signed byte-size range".to_owned())
        })?;
        let now =
            UtcTimestamp::now().map_err(|error| DatabaseError::InvalidInput(error.to_string()))?;
        let tx = self
            .connection
            .unchecked_transaction_with_behavior(TransactionBehavior::Immediate)?;
        let job_state: Option<String> = tx
            .query_row(
                "SELECT state FROM import_jobs WHERE id = ?1",
                [job_id],
                |row| row.get(0),
            )
            .optional()?;
        let Some(job_state) = job_state else {
            return Err(DatabaseError::InvalidInput(format!(
                "import job {job_id} does not exist"
            )));
        };
        if !matches!(
            job_state.as_str(),
            "staged" | "finalizing" | "needs_recovery"
        ) {
            return Err(DatabaseError::InvalidInput(format!(
                "import job {job_id} cannot finalize from state {job_state}"
            )));
        }
        tx.execute(
            "INSERT INTO stored_assets
                (hash_algorithm, content_hash, byte_size, relative_path, state, created_at, verified_at)
             VALUES ('blake3', ?1, ?2, ?3, 'staging', ?4, NULL)
             ON CONFLICT(hash_algorithm, content_hash) DO NOTHING",
            (hash.as_slice(), byte_size, relative_path, now),
        )?;
        let asset = tx.query_row(
            "SELECT id, content_hash, byte_size, relative_path, state, created_at, verified_at
             FROM stored_assets WHERE hash_algorithm = 'blake3' AND content_hash = ?1",
            [hash.as_slice()],
            map_stored_asset,
        )?;
        if asset.relative_path != relative_path {
            return Err(DatabaseError::InvalidInput(format!(
                "asset identity {} already has an unexpected managed relative path",
                asset.id.get()
            )));
        }
        match asset.state {
            StoredAssetState::PendingDelete => {
                return Err(DatabaseError::InvalidInput(format!(
                    "asset {} is pending deletion and cannot be reused",
                    asset.id.get()
                )));
            }
            StoredAssetState::Quarantined => {
                return Err(DatabaseError::InvalidInput(format!(
                    "asset {} is quarantined and requires explicit verification/review before reuse",
                    asset.id.get()
                )));
            }
            StoredAssetState::Staging | StoredAssetState::Available | StoredAssetState::Missing => {
            }
        }
        tx.execute(
            "UPDATE import_jobs
             SET state = 'finalizing', expected_hash = ?1, byte_size = ?2,
                 resulting_asset_id = ?3, staging_path = COALESCE(staging_path, ?4),
                 error_code = NULL, error_detail = NULL, updated_at = ?5
             WHERE id = ?6",
            (
                hash.as_slice(),
                byte_size,
                asset.id,
                relative_staging_from_job(&tx, job_id)?,
                now,
                job_id,
            ),
        )?;
        tx.commit()?;
        Ok(asset)
    }

    /// Marks the asset available, inserts the requested mod association, and commits the journal
    /// in one SQLite transaction. Repeating this after a crash is safe.
    pub fn complete_import(&self, job_id: &str) -> Result<StoredAsset, DatabaseError> {
        validate_text("import job ID", job_id, 128)?;
        let tx = self
            .connection
            .unchecked_transaction_with_behavior(TransactionBehavior::Immediate)?;
        let job = tx
            .query_row(
                "SELECT id, state, source_path, staging_path, expected_hash, byte_size,
                    resulting_asset_id, target_mod_id, asset_role, original_name,
                    error_code, error_detail, created_at, updated_at
             FROM import_jobs WHERE id = ?1",
                [job_id],
                map_import_job,
            )
            .optional()?
            .ok_or_else(|| {
                DatabaseError::InvalidInput(format!("import job {job_id} does not exist"))
            })?;

        let asset_id = job.resulting_asset_id.ok_or_else(|| {
            DatabaseError::InvalidInput(format!("import job {job_id} has no resulting asset"))
        })?;
        let asset = tx.query_row(
            "SELECT id, content_hash, byte_size, relative_path, state, created_at, verified_at
             FROM stored_assets WHERE id = ?1",
            [asset_id],
            map_stored_asset,
        )?;
        if let Some(hash) = job.expected_hash {
            if hash != asset.content_hash {
                return Err(DatabaseError::InvalidInput(
                    "journal hash does not match stored asset identity".to_owned(),
                ));
            }
        }
        if let Some(size) = job.byte_size {
            if size != asset.byte_size {
                return Err(DatabaseError::InvalidInput(
                    "journal size does not match stored asset metadata".to_owned(),
                ));
            }
        }
        match asset.state {
            StoredAssetState::PendingDelete => {
                return Err(DatabaseError::InvalidInput(
                    "cannot finalize an asset pending deletion".to_owned(),
                ));
            }
            StoredAssetState::Quarantined => {
                return Err(DatabaseError::InvalidInput(
                    "cannot finalize an asset while it is quarantined".to_owned(),
                ));
            }
            StoredAssetState::Staging | StoredAssetState::Available | StoredAssetState::Missing => {
            }
        }

        if let (Some(mod_id), Some(role), Some(original_name)) = (
            job.target_mod_id,
            job.asset_role,
            job.original_name.as_deref(),
        ) {
            validate_text("original filename", original_name, 512)?;
            tx.execute(
                "INSERT INTO mod_assets (mod_id, asset_id, role, original_name, added_at)
                 VALUES (?1, ?2, ?3, ?4, ?5)
                 ON CONFLICT(mod_id, asset_id, role) DO NOTHING",
                (
                    mod_id,
                    asset_id,
                    role.as_str(),
                    original_name,
                    UtcTimestamp::now()
                        .map_err(|error| DatabaseError::InvalidInput(error.to_string()))?,
                ),
            )?;
        }

        let verified_at =
            UtcTimestamp::now().map_err(|error| DatabaseError::InvalidInput(error.to_string()))?;
        tx.execute(
            "UPDATE stored_assets SET state = 'available', verified_at = ?1 WHERE id = ?2",
            (verified_at, asset_id),
        )?;
        tx.execute(
            "UPDATE import_jobs SET state = 'committed', error_code = NULL,
                 error_detail = NULL, updated_at = ?1 WHERE id = ?2",
            (verified_at, job_id),
        )?;
        let completed = tx.query_row(
            "SELECT id, content_hash, byte_size, relative_path, state, created_at, verified_at
             FROM stored_assets WHERE id = ?1",
            [asset_id],
            map_stored_asset,
        )?;
        tx.commit()?;
        Ok(completed)
    }

    pub fn get_asset(&self, id: AssetId) -> Result<Option<StoredAsset>, DatabaseError> {
        self.connection
            .query_row(
                "SELECT id, content_hash, byte_size, relative_path, state, created_at, verified_at
                 FROM stored_assets WHERE id = ?1",
                [id],
                map_stored_asset,
            )
            .optional()
            .map_err(DatabaseError::from_sqlite)
    }

    pub fn find_asset_by_hash(
        &self,
        hash: &[u8; 32],
    ) -> Result<Option<StoredAsset>, DatabaseError> {
        self.connection
            .query_row(
                "SELECT id, content_hash, byte_size, relative_path, state, created_at, verified_at
                 FROM stored_assets WHERE hash_algorithm = 'blake3' AND content_hash = ?1",
                [hash.as_slice()],
                map_stored_asset,
            )
            .optional()
            .map_err(DatabaseError::from_sqlite)
    }

    pub fn list_assets_after(
        &self,
        after_id: Option<AssetId>,
        limit: usize,
    ) -> Result<Vec<StoredAsset>, DatabaseError> {
        let limit = checked_limit(limit)?;
        let mut statement = self.connection.prepare(
            "SELECT id, content_hash, byte_size, relative_path, state, created_at, verified_at
             FROM stored_assets WHERE (?1 IS NULL OR id > ?1)
             ORDER BY id ASC LIMIT ?2",
        )?;
        let rows = statement.query_map((after_id, limit), map_stored_asset)?;
        rows.collect::<rusqlite::Result<Vec<_>>>()
            .map_err(DatabaseError::from_sqlite)
    }

    pub fn list_unreferenced_assets(
        &self,
        limit: usize,
    ) -> Result<Vec<StoredAsset>, DatabaseError> {
        let limit = checked_limit(limit)?;
        let mut statement = self.connection.prepare(
            "SELECT a.id, a.content_hash, a.byte_size, a.relative_path, a.state, a.created_at, a.verified_at
             FROM stored_assets a
             WHERE a.state = 'available'
               AND NOT EXISTS (SELECT 1 FROM mod_assets ma WHERE ma.asset_id = a.id)
               AND NOT EXISTS (
                    SELECT 1 FROM import_jobs ij
                    WHERE ij.resulting_asset_id = a.id
                      AND ij.state NOT IN ('committed', 'cancelled', 'failed')
               )
             ORDER BY a.id ASC LIMIT ?1",
        )?;
        let rows = statement.query_map([limit], map_stored_asset)?;
        rows.collect::<rusqlite::Result<Vec<_>>>()
            .map_err(DatabaseError::from_sqlite)
    }

    pub fn asset_reference_count(&self, asset_id: AssetId) -> Result<u64, DatabaseError> {
        let count: i64 = self.connection.query_row(
            "SELECT count(*) FROM mod_assets WHERE asset_id = ?1",
            [asset_id],
            |row| row.get(0),
        )?;
        u64::try_from(count)
            .map_err(|_| DatabaseError::InvalidInput("negative asset reference count".to_owned()))
    }

    /// Changes state to pending_delete only after checking all authoritative references and active jobs.
    pub fn begin_asset_delete(&self, asset_id: AssetId) -> Result<(), DatabaseError> {
        let tx = self
            .connection
            .unchecked_transaction_with_behavior(TransactionBehavior::Immediate)?;
        let refs: i64 = tx.query_row(
            "SELECT count(*) FROM mod_assets WHERE asset_id = ?1",
            [asset_id],
            |row| row.get(0),
        )?;
        if refs != 0 {
            return Err(DatabaseError::InvalidInput(format!(
                "asset {} still has {refs} mod references",
                asset_id.get()
            )));
        }
        let active_jobs: i64 = tx.query_row(
            "SELECT count(*) FROM import_jobs
             WHERE resulting_asset_id = ?1
               AND state NOT IN ('committed', 'cancelled', 'failed')",
            [asset_id],
            |row| row.get(0),
        )?;
        if active_jobs != 0 {
            return Err(DatabaseError::InvalidInput(format!(
                "asset {} is used by an active import",
                asset_id.get()
            )));
        }
        let changed = tx.execute(
            "UPDATE stored_assets SET state = 'pending_delete' WHERE id = ?1 AND state = 'available'",
            [asset_id],
        )?;
        if changed == 0 {
            let exists: bool = tx.query_row(
                "SELECT EXISTS(SELECT 1 FROM stored_assets WHERE id = ?1)",
                [asset_id],
                |row| row.get(0),
            )?;
            if !exists {
                return Err(DatabaseError::not_found(EntityKind::Asset, asset_id.get()));
            }
            return Err(DatabaseError::InvalidInput(format!(
                "asset {} is not available for deletion",
                asset_id.get()
            )));
        }
        tx.commit()?;
        Ok(())
    }

    pub fn set_asset_state(
        &self,
        asset_id: AssetId,
        state: StoredAssetState,
    ) -> Result<(), DatabaseError> {
        let changed = self.connection.execute(
            "UPDATE stored_assets SET state = ?1 WHERE id = ?2",
            (state.as_str(), asset_id),
        )?;
        if changed == 0 {
            return Err(DatabaseError::not_found(EntityKind::Asset, asset_id.get()));
        }
        Ok(())
    }

    pub fn mark_asset_verified(
        &self,
        asset_id: AssetId,
        verified_at: UtcTimestamp,
    ) -> Result<(), DatabaseError> {
        let changed = self.connection.execute(
            "UPDATE stored_assets SET state = 'available', verified_at = ?1 WHERE id = ?2",
            (verified_at, asset_id),
        )?;
        if changed == 0 {
            return Err(DatabaseError::not_found(EntityKind::Asset, asset_id.get()));
        }
        Ok(())
    }

    pub fn active_storage_root_json(&self) -> Result<Option<String>, DatabaseError> {
        self.setting_value(SETTING_ROOT)
    }

    pub fn set_initial_storage_root_json(&self, root_json: &str) -> Result<bool, DatabaseError> {
        let tx = self
            .connection
            .unchecked_transaction_with_behavior(TransactionBehavior::Immediate)?;
        let already_set: bool = tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM settings WHERE setting_key = ?1)",
            [SETTING_ROOT],
            |row| row.get(0),
        )?;
        if already_set {
            return Ok(false);
        }
        upsert_setting(&tx, SETTING_ROOT, root_json)?;
        tx.commit()?;
        Ok(true)
    }

    /// Rebinds an unavailable configured root only if the persisted value has not changed.
    /// The caller must validate the target filesystem before invoking this method.
    pub fn restore_storage_root_json(
        &self,
        expected_root_json: &str,
        replacement_root_json: &str,
    ) -> Result<bool, DatabaseError> {
        let tx = self
            .connection
            .unchecked_transaction_with_behavior(TransactionBehavior::Immediate)?;
        let current: Option<String> = tx
            .query_row(
                "SELECT value_json FROM settings WHERE setting_key = ?1",
                [SETTING_ROOT],
                |row| row.get(0),
            )
            .optional()?;
        if current.as_deref() != Some(expected_root_json) {
            return Ok(false);
        }
        upsert_setting(&tx, SETTING_ROOT, replacement_root_json)?;
        tx.commit()?;
        Ok(true)
    }

    pub fn relocation_journal(&self) -> Result<Option<RelocationJournal>, DatabaseError> {
        let id = self.setting_value(SETTING_RELOCATION_ID)?;
        let source = self.setting_value(SETTING_RELOCATION_SOURCE)?;
        let target = self.setting_value(SETTING_RELOCATION_TARGET)?;
        let state = self.setting_value(SETTING_RELOCATION_STATE)?;
        match (id, source, target, state) {
            (None, None, None, None) => Ok(None),
            (Some(id_json), Some(source_json), Some(target_json), Some(state_json)) => {
                Ok(Some(RelocationJournal { id_json, source_json, target_json, state_json }))
            }
            _ => Err(DatabaseError::InvalidInput("storage relocation settings are incomplete; preserve the configured root and inspect settings".to_owned())),
        }
    }

    pub fn begin_relocation(
        &self,
        id_json: &str,
        source_json: &str,
        target_json: &str,
        state_json: &str,
    ) -> Result<(), DatabaseError> {
        let tx = self
            .connection
            .unchecked_transaction_with_behavior(TransactionBehavior::Immediate)?;
        let existing: bool = tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM settings WHERE setting_key = ?1)",
            [SETTING_RELOCATION_ID],
            |row| row.get(0),
        )?;
        if existing {
            return Err(DatabaseError::InvalidInput(
                "a storage relocation is already journaled".to_owned(),
            ));
        }
        upsert_setting(&tx, SETTING_RELOCATION_ID, id_json)?;
        upsert_setting(&tx, SETTING_RELOCATION_SOURCE, source_json)?;
        upsert_setting(&tx, SETTING_RELOCATION_TARGET, target_json)?;
        upsert_setting(&tx, SETTING_RELOCATION_STATE, state_json)?;
        tx.commit()?;
        Ok(())
    }

    pub fn update_relocation_state(&self, state_json: &str) -> Result<(), DatabaseError> {
        let tx = self
            .connection
            .unchecked_transaction_with_behavior(TransactionBehavior::Immediate)?;
        let exists: bool = tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM settings WHERE setting_key = ?1)",
            [SETTING_RELOCATION_ID],
            |row| row.get(0),
        )?;
        if !exists {
            return Err(DatabaseError::InvalidInput(
                "no storage relocation is journaled".to_owned(),
            ));
        }
        upsert_setting(&tx, SETTING_RELOCATION_STATE, state_json)?;
        tx.commit()?;
        Ok(())
    }

    pub fn activate_relocation(&self, root_json: &str) -> Result<(), DatabaseError> {
        let tx = self
            .connection
            .unchecked_transaction_with_behavior(TransactionBehavior::Immediate)?;
        upsert_setting(&tx, SETTING_ROOT, root_json)?;
        tx.execute(
            "DELETE FROM settings WHERE setting_key IN (?1, ?2, ?3, ?4)",
            (
                SETTING_RELOCATION_ID,
                SETTING_RELOCATION_SOURCE,
                SETTING_RELOCATION_TARGET,
                SETTING_RELOCATION_STATE,
            ),
        )?;
        tx.commit()?;
        Ok(())
    }

    fn setting_value(&self, key: &str) -> Result<Option<String>, DatabaseError> {
        self.connection
            .query_row(
                "SELECT value_json FROM settings WHERE setting_key = ?1",
                [key],
                |row| row.get(0),
            )
            .optional()
            .map_err(DatabaseError::from_sqlite)
    }
}

fn upsert_setting(tx: &Transaction<'_>, key: &str, value_json: &str) -> Result<(), DatabaseError> {
    if value_json.len() > super::MAX_SETTING_BYTES {
        return Err(DatabaseError::InvalidInput(format!(
            "storage setting {key} exceeds {} bytes",
            super::MAX_SETTING_BYTES
        )));
    }
    let now =
        UtcTimestamp::now().map_err(|error| DatabaseError::InvalidInput(error.to_string()))?;
    tx.execute(
        "INSERT INTO settings (setting_key, value_json, updated_at) VALUES (?1, ?2, ?3)
         ON CONFLICT(setting_key) DO UPDATE SET value_json = excluded.value_json, updated_at = excluded.updated_at",
        (key, value_json, now),
    )?;
    Ok(())
}

fn validate_optional_role(
    target_mod_id: Option<ModId>,
    role: Option<AssetRole>,
    original_name: Option<&str>,
) -> Result<(), DatabaseError> {
    match (target_mod_id, role, original_name) {
        (None, None, None) | (Some(_), Some(_), Some(_)) => Ok(()),
        _ => Err(DatabaseError::InvalidInput(
            "mod association requires a mod ID, asset role and original filename together"
                .to_owned(),
        )),
    }
}

fn validate_text(field: &str, value: &str, max_bytes: usize) -> Result<(), DatabaseError> {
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

fn checked_limit(limit: usize) -> Result<i64, DatabaseError> {
    if !(1..=200).contains(&limit) {
        return Err(DatabaseError::InvalidInput(
            "storage query limit must be between 1 and 200".to_owned(),
        ));
    }
    i64::try_from(limit)
        .map_err(|_| DatabaseError::InvalidInput("storage query limit is out of range".to_owned()))
}

fn relative_staging_from_job(tx: &Transaction<'_>, job_id: &str) -> Result<String, DatabaseError> {
    tx.query_row(
        "SELECT staging_path FROM import_jobs WHERE id = ?1",
        [job_id],
        |row| row.get(0),
    )
    .map_err(DatabaseError::from_sqlite)
}

fn invalid_column(index: usize, ty: Type, message: &str) -> rusqlite::Error {
    rusqlite::Error::FromSqlConversionFailure(
        index,
        ty,
        Box::new(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            message.to_owned(),
        )),
    )
}

fn parse_asset_state(value: &str) -> rusqlite::Result<StoredAssetState> {
    StoredAssetState::parse(value)
        .ok_or_else(|| invalid_column(4, Type::Text, "unknown stored asset state"))
}

fn parse_job_state(value: &str) -> rusqlite::Result<ImportJobState> {
    ImportJobState::parse(value)
        .ok_or_else(|| invalid_column(1, Type::Text, "unknown import job state"))
}

fn parse_asset_role(value: &str) -> rusqlite::Result<AssetRole> {
    AssetRole::parse(value).ok_or_else(|| invalid_column(8, Type::Text, "unknown asset role"))
}

fn decode_hash(value: ValueRef<'_>, index: usize) -> rusqlite::Result<[u8; 32]> {
    let bytes = value.as_blob()?;
    bytes
        .try_into()
        .map_err(|_| invalid_column(index, Type::Blob, "stored BLAKE3 digest is not 32 bytes"))
}

fn map_stored_asset(row: &Row<'_>) -> rusqlite::Result<StoredAsset> {
    let hash = decode_hash(row.get_ref(1)?, 1)?;
    let size: i64 = row.get(2)?;
    let byte_size = u64::try_from(size)
        .map_err(|_| invalid_column(2, Type::Integer, "negative stored asset size"))?;
    let state_value: String = row.get(4)?;
    Ok(StoredAsset {
        id: row.get(0)?,
        content_hash: hash,
        byte_size,
        relative_path: row.get(3)?,
        state: parse_asset_state(&state_value)?,
        created_at: row.get(5)?,
        verified_at: row.get(6)?,
    })
}

fn map_import_job(row: &Row<'_>) -> rusqlite::Result<ImportJob> {
    let state_value: String = row.get(1)?;
    let hash = match row.get_ref(4)? {
        ValueRef::Null => None,
        value => Some(decode_hash(value, 4)?),
    };
    let size: Option<i64> = row.get(5)?;
    let byte_size = size
        .map(|value| {
            u64::try_from(value)
                .map_err(|_| invalid_column(5, Type::Integer, "negative import byte size"))
        })
        .transpose()?;
    let role_value: Option<String> = row.get(8)?;
    let asset_role = role_value.as_deref().map(parse_asset_role).transpose()?;
    Ok(ImportJob {
        id: row.get(0)?,
        state: parse_job_state(&state_value)?,
        source_path: row.get(2)?,
        staging_path: row.get(3)?,
        expected_hash: hash,
        byte_size,
        resulting_asset_id: row.get(6)?,
        target_mod_id: row.get(7)?,
        asset_role,
        original_name: row.get(9)?,
        error_code: row.get(10)?,
        error_detail: row.get(11)?,
        created_at: row.get(12)?,
        updated_at: row.get(13)?,
    })
}
