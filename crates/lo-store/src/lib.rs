//! Persistence: one `SaveStore` for the profiles, so the rest of the code never knows whether a save is OpenOrbit's
//! `profile.json` or a later SQLite database.
//!
//! Phase 1: [`JsonFileStore`] reads and writes `save/slots/<slot>/profile.json` exactly like OpenOrbit (the same
//! bytes). The official/modified marker and the audit journal live next to the save (`audit.jsonl`), never inside
//! `profile.json`, so the file keeps its byte-for-byte parity.

use async_trait::async_trait;
use lo_core::SaveId;
use lo_save::Profile;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// What a save-store operation can fail with.
#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    #[error("save {0} not found")]
    NotFound(String),
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
    #[error("save: {0}")]
    Save(#[from] lo_save::SaveError),
}

/// An out-of-game change, kept in the audit journal (phase 2: the player reads it, never writes it).
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct AuditEntry {
    /// Seconds since the Unix epoch.
    pub at: f64,
    /// Who made the change (`panel`, a user name…).
    pub by: String,
    pub kind: AuditKind,
    /// What changed (a JSON diff or the new value).
    pub diff: serde_json::Value,
}

/// The kind of an out-of-game change.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum AuditKind {
    /// The save editor changed something.
    Edit,
    /// Something was given to the player.
    Gift,
}

/// Where profiles are read and written.
#[async_trait]
pub trait SaveStore {
    async fn load(&self, id: &SaveId) -> Result<Profile, StoreError>;
    async fn save(&self, id: &SaveId, profile: &Profile) -> Result<(), StoreError>;
    async fn append_log(&self, id: &SaveId, entry: &AuditEntry) -> Result<(), StoreError>;
    async fn log(&self, id: &SaveId) -> Result<Vec<AuditEntry>, StoreError>;
}

/// OpenOrbit's save layout: `save/slots/<slot>/profile.json` (the old `save/profile.json` is the `main` slot).
#[derive(Clone, Debug)]
pub struct JsonFileStore {
    root: PathBuf,
}

impl JsonFileStore {
    /// `root` is the save folder (`Layout::save`, OpenOrbit's `save/`).
    pub fn new(root: impl Into<PathBuf>) -> JsonFileStore {
        JsonFileStore { root: root.into() }
    }

    /// The folder of a slot.
    pub fn slot_dir(&self, id: &SaveId) -> PathBuf {
        self.root.join("slots").join(&id.0)
    }

    /// The slot's profile file.
    pub fn profile_path(&self, id: &SaveId) -> PathBuf {
        self.slot_dir(id).join("profile.json")
    }

    /// The slot's audit journal.
    pub fn audit_path(&self, id: &SaveId) -> PathBuf {
        self.slot_dir(id).join("audit.jsonl")
    }

    /// Synchronous save for callers outside async code (the game session's save timer).
    pub fn save_now(&self, id: &SaveId, profile: &Profile) -> Result<(), StoreError> {
        Self::write_atomic(&self.profile_path(id), &profile.text())?;
        Ok(())
    }

    fn write_atomic(path: &Path, text: &str) -> std::io::Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, text)?;
        std::fs::rename(&tmp, path)
    }
}

#[async_trait]
impl SaveStore for JsonFileStore {
    async fn load(&self, id: &SaveId) -> Result<Profile, StoreError> {
        let path = self.profile_path(id);
        if !path.exists() {
            return Err(StoreError::NotFound(id.to_string()));
        }
        Ok(Profile::open(path, None)?)
    }

    async fn save(&self, id: &SaveId, profile: &Profile) -> Result<(), StoreError> {
        Self::write_atomic(&self.profile_path(id), &profile.text())?;
        Ok(())
    }

    async fn append_log(&self, id: &SaveId, entry: &AuditEntry) -> Result<(), StoreError> {
        use std::io::Write;
        let path = self.audit_path(id);
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let mut file = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(path)?;
        writeln!(
            file,
            "{}",
            serde_json::to_string(entry).map_err(|e| {
                StoreError::Io(std::io::Error::new(std::io::ErrorKind::InvalidData, e))
            })?
        )?;
        Ok(())
    }

    async fn log(&self, id: &SaveId) -> Result<Vec<AuditEntry>, StoreError> {
        let path = self.audit_path(id);
        if !path.exists() {
            return Ok(Vec::new());
        }
        let text = std::fs::read_to_string(path)?;
        let mut out = Vec::new();
        for line in text.lines().filter(|l| !l.trim().is_empty()) {
            let entry = serde_json::from_str(line).map_err(|e| {
                StoreError::Io(std::io::Error::new(std::io::ErrorKind::InvalidData, e))
            })?;
            out.push(entry);
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lo_save::Integrity;
    use serde_json::json;

    fn temp_root() -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "lo-store-test-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    #[tokio::test]
    async fn saves_and_loads_the_same_bytes() {
        let store = JsonFileStore::new(temp_root());
        let id = SaveId::main();
        let profile = Profile::from_value(
            store.profile_path(&id),
            json!({"pilot": {"userName": "Tester"}, "ship": {}, "position": {}}),
        );
        assert_eq!(profile.integrity, Integrity::Official);
        store.save(&id, &profile).await.unwrap();
        let back = store.load(&id).await.unwrap();
        assert_eq!(back.text(), profile.text());
        // The marker never leaks into OpenOrbit's JSON.
        assert!(!back.text().contains("integrity"));
        assert!(!back.text().contains("server_id"));
    }

    #[tokio::test]
    async fn missing_save_is_reported() {
        let store = JsonFileStore::new(temp_root());
        match store.load(&SaveId::from("nope")).await {
            Err(StoreError::NotFound(id)) => assert_eq!(id, "nope"),
            other => panic!("expected NotFound, got {other:?}"),
        }
    }

    #[tokio::test]
    async fn audit_log_round_trips() {
        let store = JsonFileStore::new(temp_root());
        let id = SaveId::from("main");
        assert!(store.log(&id).await.unwrap().is_empty());
        let entry = AuditEntry {
            at: 1_700_000_000.0,
            by: "panel".to_string(),
            kind: AuditKind::Gift,
            diff: json!({"credits": 1000}),
        };
        store.append_log(&id, &entry).await.unwrap();
        store.append_log(&id, &entry).await.unwrap();
        assert_eq!(store.log(&id).await.unwrap(), vec![entry.clone(), entry]);
    }
}
