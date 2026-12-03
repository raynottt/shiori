-- SHIORI initial catalogue schema. Released migrations are immutable.
-- All application timestamps are UTC Unix milliseconds (INTEGER).

CREATE TABLE games (
    id INTEGER PRIMARY KEY,
    name TEXT NOT NULL CHECK (length(trim(name)) > 0),
    slug TEXT NOT NULL UNIQUE CHECK (length(trim(slug)) > 0),
    description TEXT,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
) STRICT;

CREATE TABLE collections (
    id INTEGER PRIMARY KEY,
    game_id INTEGER NOT NULL REFERENCES games(id) ON DELETE RESTRICT,
    name TEXT NOT NULL CHECK (length(trim(name)) > 0),
    description TEXT,
    sort_order INTEGER NOT NULL DEFAULT 0,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,
    UNIQUE (game_id, id),
    UNIQUE (game_id, name)
) STRICT;

CREATE INDEX idx_collections_game_sort
    ON collections(game_id, sort_order, id);

CREATE TABLE mods (
    id INTEGER PRIMARY KEY,
    game_id INTEGER NOT NULL REFERENCES games(id) ON DELETE RESTRICT,
    name TEXT NOT NULL CHECK (length(trim(name)) > 0),
    description TEXT,
    source_url TEXT,
    source_name TEXT,
    version TEXT,
    author TEXT,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,
    UNIQUE (game_id, id)
) STRICT;

CREATE INDEX idx_mods_game_name
    ON mods(game_id, name COLLATE NOCASE, id);

CREATE TABLE collection_mods (
    game_id INTEGER NOT NULL,
    collection_id INTEGER NOT NULL,
    mod_id INTEGER NOT NULL,
    sort_order INTEGER NOT NULL DEFAULT 0,
    added_at INTEGER NOT NULL,
    PRIMARY KEY (collection_id, mod_id),
    FOREIGN KEY (game_id, collection_id)
        REFERENCES collections(game_id, id) ON DELETE CASCADE,
    FOREIGN KEY (game_id, mod_id)
        REFERENCES mods(game_id, id) ON DELETE CASCADE
) STRICT;

CREATE INDEX idx_collection_mods_mod
    ON collection_mods(mod_id, collection_id);
CREATE INDEX idx_collection_mods_game_collection
    ON collection_mods(game_id, collection_id);
CREATE INDEX idx_collection_mods_game_mod
    ON collection_mods(game_id, mod_id);
CREATE INDEX idx_collection_mods_collection_sort
    ON collection_mods(collection_id, sort_order, mod_id);

CREATE TABLE stored_assets (
    id INTEGER PRIMARY KEY,
    hash_algorithm TEXT NOT NULL CHECK (hash_algorithm = 'blake3'),
    content_hash BLOB NOT NULL CHECK (length(content_hash) = 32),
    byte_size INTEGER NOT NULL CHECK (byte_size >= 0),
    relative_path TEXT NOT NULL UNIQUE CHECK (length(trim(relative_path)) > 0),
    state TEXT NOT NULL CHECK (
        state IN ('staging', 'available', 'missing', 'quarantined', 'pending_delete')
    ),
    created_at INTEGER NOT NULL,
    verified_at INTEGER,
    UNIQUE (hash_algorithm, content_hash)
) STRICT;

CREATE TABLE mod_assets (
    mod_id INTEGER NOT NULL REFERENCES mods(id) ON DELETE CASCADE,
    asset_id INTEGER NOT NULL REFERENCES stored_assets(id) ON DELETE RESTRICT,
    role TEXT NOT NULL CHECK (
        role IN ('archive', 'patch', 'documentation', 'preview', 'other')
    ),
    original_name TEXT NOT NULL CHECK (length(trim(original_name)) > 0),
    added_at INTEGER NOT NULL,
    PRIMARY KEY (mod_id, asset_id, role)
) STRICT;

CREATE INDEX idx_mod_assets_asset
    ON mod_assets(asset_id, mod_id);

CREATE TABLE tags (
    id INTEGER PRIMARY KEY,
    name TEXT NOT NULL CHECK (length(trim(name)) > 0),
    normalized TEXT NOT NULL UNIQUE CHECK (length(normalized) > 0),
    created_at INTEGER NOT NULL
) STRICT;

CREATE TABLE mod_tags (
    mod_id INTEGER NOT NULL REFERENCES mods(id) ON DELETE CASCADE,
    tag_id INTEGER NOT NULL REFERENCES tags(id) ON DELETE CASCADE,
    PRIMARY KEY (mod_id, tag_id)
) STRICT;

CREATE INDEX idx_mod_tags_tag
    ON mod_tags(tag_id, mod_id);

CREATE TABLE metadata_records (
    id INTEGER PRIMARY KEY,
    mod_id INTEGER NOT NULL REFERENCES mods(id) ON DELETE CASCADE,
    provider TEXT NOT NULL CHECK (length(trim(provider)) > 0),
    external_id TEXT CHECK (external_id IS NULL OR length(trim(external_id)) > 0),
    retrieved_at INTEGER NOT NULL,
    payload_json TEXT,
    CHECK (payload_json IS NULL OR length(CAST(payload_json AS BLOB)) <= 1048576)
) STRICT;

-- SQLite UNIQUE permits multiple NULL values; IFNULL makes the logical identity
-- unique both when external_id is present and when it is absent.
CREATE UNIQUE INDEX idx_metadata_records_identity
    ON metadata_records(mod_id, provider, ifnull(external_id, ''));

CREATE TABLE settings (
    setting_key TEXT PRIMARY KEY CHECK (length(trim(setting_key)) > 0),
    value_json TEXT NOT NULL CHECK (length(CAST(value_json AS BLOB)) <= 65536),
    updated_at INTEGER NOT NULL
) STRICT;

CREATE TABLE import_jobs (
    id TEXT PRIMARY KEY CHECK (length(trim(id)) > 0),
    state TEXT NOT NULL CHECK (
        state IN ('queued', 'copying', 'hashed', 'staged', 'finalizing',
                  'committed', 'cancelled', 'failed', 'needs_recovery')
    ),
    source_path TEXT NOT NULL CHECK (length(trim(source_path)) > 0),
    staging_path TEXT,
    expected_hash BLOB CHECK (expected_hash IS NULL OR length(expected_hash) = 32),
    byte_size INTEGER CHECK (byte_size IS NULL OR byte_size >= 0),
    resulting_asset_id INTEGER REFERENCES stored_assets(id) ON DELETE RESTRICT,
    error_code TEXT,
    error_detail TEXT CHECK (error_detail IS NULL OR length(CAST(error_detail AS BLOB)) <= 16384),
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
) STRICT;

CREATE INDEX idx_import_jobs_state_updated
    ON import_jobs(state, updated_at, id);
CREATE INDEX idx_import_jobs_result_asset
    ON import_jobs(resulting_asset_id);
