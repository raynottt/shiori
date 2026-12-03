-- Storage-stage extension. Migration 0001 remains immutable.
-- Persist requested mod-association intent so import recovery can complete the same transaction.

ALTER TABLE import_jobs
    ADD COLUMN target_mod_id INTEGER REFERENCES mods(id) ON DELETE SET NULL;

ALTER TABLE import_jobs
    ADD COLUMN asset_role TEXT CHECK (
        asset_role IS NULL OR
        asset_role IN ('archive', 'patch', 'documentation', 'preview', 'other')
    );

ALTER TABLE import_jobs
    ADD COLUMN original_name TEXT CHECK (
        original_name IS NULL OR
        (length(trim(original_name)) > 0 AND length(CAST(original_name AS BLOB)) <= 512)
    );

CREATE INDEX idx_import_jobs_target_mod
    ON import_jobs(target_mod_id);
