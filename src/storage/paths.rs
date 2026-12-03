use std::{
    fs,
    path::{Component, Path, PathBuf},
};

use crate::database::AssetId;

use super::StorageError;

const CONTROL_DIR: &str = ".shiori";

#[derive(Clone, Debug)]
pub(super) struct StorageRoot {
    canonical: PathBuf,
    objects: PathBuf,
    staging: PathBuf,
    trash: PathBuf,
}

impl StorageRoot {
    pub(super) fn create(path: &Path) -> Result<Self, StorageError> {
        validate_user_root_path(path)?;
        if let Ok(metadata) = fs::symlink_metadata(path) {
            ensure_real_directory(path, &metadata)?;
        } else if !path.exists() {
            fs::create_dir_all(path)
                .map_err(|source| StorageError::io("create selected storage root", path, source))?;
        }

        let metadata = fs::symlink_metadata(path)
            .map_err(|source| StorageError::io("inspect selected storage root", path, source))?;
        ensure_real_directory(path, &metadata)?;
        let canonical = fs::canonicalize(path).map_err(|source| {
            StorageError::io("canonicalize selected storage root", path, source)
        })?;
        Self::ensure_layout(canonical, true)
    }

    pub(super) fn open_existing(path: &Path) -> Result<Self, StorageError> {
        validate_user_root_path(path)?;
        let metadata = fs::symlink_metadata(path)
            .map_err(|_| StorageError::StorageUnavailable(path.to_path_buf()))?;
        ensure_real_directory(path, &metadata)?;
        let canonical = fs::canonicalize(path).map_err(|source| {
            StorageError::io("canonicalize configured storage root", path, source)
        })?;
        Self::ensure_layout(canonical, false)
    }

    fn ensure_layout(canonical: PathBuf, create: bool) -> Result<Self, StorageError> {
        let control = canonical.join(CONTROL_DIR);
        let objects = control.join("objects");
        let blake3 = objects.join("blake3");
        let staging = control.join("staging");
        let trash = control.join("trash");
        let metadata = control.join("metadata");

        for directory in [&control, &objects, &blake3, &staging, &trash, &metadata] {
            if create {
                ensure_directory(directory)?;
            } else {
                let value = fs::symlink_metadata(directory)
                    .map_err(|_| StorageError::StorageUnavailable(directory.to_path_buf()))?;
                ensure_real_directory(directory, &value)?;
            }
        }

        Ok(Self {
            canonical,
            objects,
            staging,
            trash,
        })
    }

    pub(super) fn canonical_path(&self) -> &Path {
        &self.canonical
    }

    pub(super) fn object_path(&self, hash: &[u8; 32]) -> PathBuf {
        let hex = encode_hash(hash);
        self.objects.join("blake3").join(&hex[..2]).join(hex)
    }

    pub(super) fn relative_object_path(hash: &[u8; 32]) -> String {
        let hex = encode_hash(hash);
        format!("{CONTROL_DIR}/objects/blake3/{}/{hex}", &hex[..2])
    }

    pub(super) fn stage_path(&self, job_id: &str) -> Result<PathBuf, StorageError> {
        validate_identifier(job_id)?;
        Ok(self.staging.join(format!("{job_id}.part")))
    }

    pub(super) fn relative_stage_path(job_id: &str) -> Result<String, StorageError> {
        validate_identifier(job_id)?;
        Ok(format!("{CONTROL_DIR}/staging/{job_id}.part"))
    }

    pub(super) fn stage_from_journal(
        &self,
        job_id: &str,
        stored: Option<&str>,
    ) -> Result<PathBuf, StorageError> {
        let expected = Self::relative_stage_path(job_id)?;
        if stored != Some(expected.as_str()) {
            return Err(StorageError::InvalidPath(format!(
                "journal staging path does not match the operation-derived path for job {job_id}"
            )));
        }
        let path = self.stage_path(job_id)?;
        self.ensure_contained(&path)?;
        Ok(path)
    }

    pub(super) fn relocation_stage_path(
        &self,
        relocation_id: &str,
        asset_id: AssetId,
    ) -> Result<PathBuf, StorageError> {
        validate_identifier(relocation_id)?;
        Ok(self
            .staging
            .join(format!("relocate-{relocation_id}-{}.part", asset_id.get())))
    }

    pub(super) fn trash_path(&self, asset_id: AssetId, hash: &[u8; 32]) -> PathBuf {
        self.trash
            .join(format!("{}-{}.trash", asset_id.get(), encode_hash(hash)))
    }

    pub(super) fn ensure_object_parent(&self, hash: &[u8; 32]) -> Result<PathBuf, StorageError> {
        let path = self.object_path(hash);
        let parent = path
            .parent()
            .ok_or_else(|| StorageError::InvalidPath("object path has no parent".to_owned()))?;
        ensure_directory(parent)?;
        self.ensure_contained(&path)?;
        Ok(path)
    }

    pub(super) fn ensure_contained(&self, path: &Path) -> Result<(), StorageError> {
        let root_metadata = fs::symlink_metadata(&self.canonical).map_err(|source| {
            StorageError::io("reinspect canonical storage root", &self.canonical, source)
        })?;
        ensure_real_directory(&self.canonical, &root_metadata)?;
        let canonical_again = fs::canonicalize(&self.canonical).map_err(|source| {
            StorageError::io("recanonicalize storage root", &self.canonical, source)
        })?;
        if canonical_again != self.canonical {
            return Err(StorageError::UnsafePath(self.canonical.clone()));
        }
        let relative = path
            .strip_prefix(&self.canonical)
            .map_err(|_| StorageError::UnsafePath(path.to_path_buf()))?;
        if relative.components().any(|component| {
            matches!(
                component,
                Component::ParentDir | Component::RootDir | Component::Prefix(_)
            )
        }) {
            return Err(StorageError::UnsafePath(path.to_path_buf()));
        }
        let mut current = self.canonical.clone();
        for component in relative.components() {
            let Component::Normal(name) = component else {
                return Err(StorageError::UnsafePath(path.to_path_buf()));
            };
            current.push(name);
            match fs::symlink_metadata(&current) {
                Ok(value) => ensure_not_link_or_reparse(&current, &value)?,
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => break,
                Err(source) => {
                    return Err(StorageError::io("inspect managed path", &current, source));
                }
            }
        }
        Ok(())
    }

    pub(super) fn verify_directory(&self, path: &Path) -> Result<(), StorageError> {
        self.ensure_contained(path)?;
        let metadata = fs::symlink_metadata(path)
            .map_err(|source| StorageError::io("inspect managed directory", path, source))?;
        ensure_real_directory(path, &metadata)
    }

    pub(super) fn verify_regular_file(&self, path: &Path) -> Result<fs::Metadata, StorageError> {
        self.ensure_contained(path)?;
        let metadata = fs::symlink_metadata(path)
            .map_err(|source| StorageError::io("inspect managed file", path, source))?;
        ensure_not_link_or_reparse(path, &metadata)?;
        if !metadata.is_file() {
            return Err(StorageError::UnsafePath(path.to_path_buf()));
        }
        Ok(metadata)
    }
}

pub(super) fn validate_user_root_path(path: &Path) -> Result<(), StorageError> {
    if !path.is_absolute() {
        return Err(StorageError::InvalidPath(
            "storage root must be an absolute path".to_owned(),
        ));
    }
    if path
        .components()
        .any(|component| matches!(component, Component::ParentDir))
    {
        return Err(StorageError::InvalidPath(
            "storage root must not contain parent traversal".to_owned(),
        ));
    }

    #[cfg(windows)]
    {
        use std::path::Prefix;
        if let Some(Component::Prefix(prefix)) = path.components().next() {
            match prefix.kind() {
                Prefix::UNC(..) | Prefix::VerbatimUNC(..) | Prefix::DeviceNS(..) => {
                    return Err(StorageError::InvalidPath(
                        "network and device namespace paths are not supported as storage roots"
                            .to_owned(),
                    ));
                }
                _ => {}
            }
        }
    }
    Ok(())
}

pub(super) fn validate_identifier(value: &str) -> Result<(), StorageError> {
    if value.is_empty()
        || value.len() > 96
        || !value
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
    {
        return Err(StorageError::InvalidPath(
            "operation ID contains unsafe path characters".to_owned(),
        ));
    }
    Ok(())
}

pub(super) fn encode_hash(hash: &[u8; 32]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut output = String::with_capacity(64);
    for byte in hash {
        output.push(HEX[(byte >> 4) as usize] as char);
        output.push(HEX[(byte & 0x0f) as usize] as char);
    }
    output
}

fn ensure_directory(path: &Path) -> Result<(), StorageError> {
    match fs::symlink_metadata(path) {
        Ok(metadata) => ensure_real_directory(path, &metadata),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            fs::create_dir(path)
                .map_err(|source| StorageError::io("create managed directory", path, source))?;
            let metadata = fs::symlink_metadata(path)
                .map_err(|source| StorageError::io("reinspect managed directory", path, source))?;
            ensure_real_directory(path, &metadata)
        }
        Err(source) => Err(StorageError::io("inspect managed directory", path, source)),
    }
}

fn ensure_real_directory(path: &Path, metadata: &fs::Metadata) -> Result<(), StorageError> {
    ensure_not_link_or_reparse(path, metadata)?;
    if !metadata.is_dir() {
        return Err(StorageError::UnsafePath(path.to_path_buf()));
    }
    Ok(())
}

fn ensure_not_link_or_reparse(path: &Path, metadata: &fs::Metadata) -> Result<(), StorageError> {
    if metadata.file_type().is_symlink() || is_reparse_point(metadata) {
        return Err(StorageError::UnsafePath(path.to_path_buf()));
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

pub(super) fn encode_json_string(value: &str) -> String {
    let mut result = String::with_capacity(value.len() + 2);
    result.push('"');
    for character in value.chars() {
        match character {
            '"' => result.push_str("\\\""),
            '\\' => result.push_str("\\\\"),
            '\u{08}' => result.push_str("\\b"),
            '\u{0c}' => result.push_str("\\f"),
            '\n' => result.push_str("\\n"),
            '\r' => result.push_str("\\r"),
            '\t' => result.push_str("\\t"),
            value if value <= '\u{1f}' => {
                result.push_str(&format!("\\u{:04x}", value as u32));
            }
            value => result.push(value),
        }
    }
    result.push('"');
    result
}

pub(super) fn decode_json_string(value: &str) -> Result<String, StorageError> {
    let bytes = value.as_bytes();
    if bytes.len() < 2 || bytes[0] != b'"' || bytes[bytes.len() - 1] != b'"' {
        return Err(StorageError::InvalidStorageSetting(
            "expected a JSON string".to_owned(),
        ));
    }

    let mut index = 1;
    let end = bytes.len() - 1;
    let mut output = String::new();
    while index < end {
        let byte = bytes[index];
        if byte == b'"' {
            return Err(StorageError::InvalidStorageSetting(
                "unexpected quote in JSON string".to_owned(),
            ));
        }
        if byte != b'\\' {
            let tail = std::str::from_utf8(&bytes[index..end]).map_err(|_| {
                StorageError::InvalidStorageSetting("storage path is not valid UTF-8".to_owned())
            })?;
            let character = tail.chars().next().ok_or_else(|| {
                StorageError::InvalidStorageSetting("truncated UTF-8 sequence".to_owned())
            })?;
            output.push(character);
            index += character.len_utf8();
            continue;
        }

        index += 1;
        if index >= end {
            return Err(StorageError::InvalidStorageSetting(
                "truncated JSON escape".to_owned(),
            ));
        }
        match bytes[index] {
            b'"' => output.push('"'),
            b'\\' => output.push('\\'),
            b'/' => output.push('/'),
            b'b' => output.push('\u{08}'),
            b'f' => output.push('\u{0c}'),
            b'n' => output.push('\n'),
            b'r' => output.push('\r'),
            b't' => output.push('\t'),
            b'u' => {
                let first = parse_json_hex4(bytes, index + 1, end)?;
                index += 4;
                let scalar = if (0xd800..=0xdbff).contains(&first) {
                    if index + 6 >= end || bytes[index + 1] != b'\\' || bytes[index + 2] != b'u' {
                        return Err(StorageError::InvalidStorageSetting(
                            "unpaired high surrogate in storage path".to_owned(),
                        ));
                    }
                    let second = parse_json_hex4(bytes, index + 3, end)?;
                    if !(0xdc00..=0xdfff).contains(&second) {
                        return Err(StorageError::InvalidStorageSetting(
                            "invalid low surrogate in storage path".to_owned(),
                        ));
                    }
                    index += 6;
                    0x10000 + (((first - 0xd800) as u32) << 10) + (second - 0xdc00) as u32
                } else if (0xdc00..=0xdfff).contains(&first) {
                    return Err(StorageError::InvalidStorageSetting(
                        "unpaired low surrogate in storage path".to_owned(),
                    ));
                } else {
                    first as u32
                };
                output.push(char::from_u32(scalar).ok_or_else(|| {
                    StorageError::InvalidStorageSetting(
                        "invalid unicode escape in storage path".to_owned(),
                    )
                })?);
            }
            _ => {
                return Err(StorageError::InvalidStorageSetting(
                    "unknown JSON escape in storage path".to_owned(),
                ));
            }
        }
        index += 1;
    }
    Ok(output)
}

fn parse_json_hex4(bytes: &[u8], start: usize, end: usize) -> Result<u16, StorageError> {
    if start + 4 > end {
        return Err(StorageError::InvalidStorageSetting(
            "truncated unicode escape in storage path".to_owned(),
        ));
    }
    let mut value = 0_u16;
    for byte in &bytes[start..start + 4] {
        value = value.checked_mul(16).ok_or_else(|| {
            StorageError::InvalidStorageSetting("unicode escape overflow".to_owned())
        })?;
        value += match byte {
            b'0'..=b'9' => u16::from(*byte - b'0'),
            b'a'..=b'f' => u16::from(*byte - b'a' + 10),
            b'A'..=b'F' => u16::from(*byte - b'A' + 10),
            _ => {
                return Err(StorageError::InvalidStorageSetting(
                    "invalid unicode escape in storage path".to_owned(),
                ));
            }
        };
    }
    Ok(value)
}

pub(super) fn resolve_relative_object_path(
    root: &StorageRoot,
    relative: &str,
    expected_hash: &[u8; 32],
) -> Result<PathBuf, StorageError> {
    let expected = StorageRoot::relative_object_path(expected_hash);
    if relative != expected {
        return Err(StorageError::InvalidPath(
            "stored asset path does not match its content hash".to_owned(),
        ));
    }
    let path = root.object_path(expected_hash);
    root.ensure_contained(&path)?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hash_path_is_deterministic_and_lowercase() {
        let hash = [0xab_u8; 32];
        assert_eq!(
            StorageRoot::relative_object_path(&hash),
            ".shiori/objects/blake3/ab/abababababababababababababababababababababababababababababababab"
        );
    }

    #[test]
    fn json_storage_paths_round_trip_quotes_unicode_and_windows_separators() {
        let path = r#"D:\Games & Mods\SHIORI "Archive" 日本語"#;
        let encoded = encode_json_string(path);
        assert_eq!(
            decode_json_string(&encoded).expect("decode JSON path"),
            path
        );
    }

    #[test]
    fn identifiers_reject_path_components() {
        assert!(validate_identifier("0123abcd-99ff").is_ok());
        assert!(validate_identifier("../escape").is_err());
        assert!(validate_identifier("AABBCC").is_err());
    }

    #[test]
    fn root_rejects_relative_and_parent_traversal_paths() {
        assert!(validate_user_root_path(Path::new("relative/path")).is_err());
        assert!(validate_user_root_path(Path::new("/tmp/../outside")).is_err());
    }
}
