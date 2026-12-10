use crate::model::{EngineError, Media};
use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};
use std::path::Path;

pub struct Store {
    connection: Connection,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Preferences {
    pub safe_only: bool,
    pub private_browsing: bool,
    pub performance_mode: bool,
    pub reduced_motion: bool,
    pub accent: String,
    pub columns: u8,
    pub hidden_providers: Vec<String>,
    pub pinned_providers: Vec<String>,
    pub blocked_tags: Vec<String>,
}
impl Default for Preferences {
    fn default() -> Self {
        Self {
            safe_only: true,
            private_browsing: false,
            performance_mode: false,
            reduced_motion: false,
            accent: "#8B5CF6".into(),
            columns: 4,
            hidden_providers: vec![],
            pinned_providers: vec![],
            blocked_tags: vec![],
        }
    }
}
impl Store {
    pub fn open(path: impl AsRef<Path>) -> Result<Self, EngineError> {
        let connection = Connection::open(path)?;
        connection.busy_timeout(std::time::Duration::from_secs(3))?;
        Self::initialize(connection)
    }
    pub fn memory() -> Result<Self, EngineError> {
        Self::initialize(Connection::open_in_memory()?)
    }
    fn initialize(mut connection: Connection) -> Result<Self, EngineError> {
        connection.pragma_update(None, "foreign_keys", true)?;
        let version: u32 = connection.pragma_query_value(None, "user_version", |r| r.get(0))?;
        if version > 1 {
            return Err(EngineError::Invalid(
                "database is newer than this engine".into(),
            ));
        }
        let tx = connection.transaction()?;
        tx.execute_batch("CREATE TABLE IF NOT EXISTS favorites(provider TEXT NOT NULL, media_id TEXT NOT NULL, metadata TEXT NOT NULL, PRIMARY KEY(provider,media_id));
          CREATE TABLE IF NOT EXISTS collections(id INTEGER PRIMARY KEY,name TEXT NOT NULL UNIQUE);
          CREATE TABLE IF NOT EXISTS collection_items(collection_id INTEGER REFERENCES collections(id) ON DELETE CASCADE,provider TEXT NOT NULL,media_id TEXT NOT NULL,PRIMARY KEY(collection_id,provider,media_id),FOREIGN KEY(provider,media_id) REFERENCES favorites(provider,media_id) ON DELETE CASCADE);
          CREATE TABLE IF NOT EXISTS preferences(id INTEGER PRIMARY KEY CHECK(id=1),json TEXT NOT NULL);
          CREATE TABLE IF NOT EXISTS history(id INTEGER PRIMARY KEY,query TEXT NOT NULL,created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP);
          PRAGMA user_version=1;")?;
        tx.commit()?;
        Ok(Self { connection })
    }
    pub fn favorite(&self, m: &Media) -> Result<(), EngineError> {
        if !crate::providers::registry()
            .iter()
            .any(|p| p.id == m.provider && p.policy.store_public_metadata)
        {
            return Err(EngineError::Invalid(
                "provider does not permit public metadata persistence".into(),
            ));
        }
        self.connection.execute("INSERT INTO favorites(provider,media_id,metadata) VALUES (?1,?2,?3) ON CONFLICT(provider,media_id) DO UPDATE SET metadata=excluded.metadata",params![m.provider,m.id,serde_json::to_string(m)?])?;
        Ok(())
    }
    pub fn remove_favorite(&self, provider: &str, id: &str) -> Result<(), EngineError> {
        self.connection.execute(
            "DELETE FROM favorites WHERE provider=?1 AND media_id=?2",
            params![provider, id],
        )?;
        Ok(())
    }
    pub fn favorites(&self) -> Result<Vec<Media>, EngineError> {
        let mut stmt = self
            .connection
            .prepare("SELECT metadata FROM favorites ORDER BY rowid DESC")?;
        let values = stmt.query_map([], |r| r.get::<_, String>(0))?;
        values.map(|v| Ok(serde_json::from_str(&v?)?)).collect()
    }
    pub fn create_collection(&self, name: &str) -> Result<i64, EngineError> {
        if name.trim().is_empty() || name.len() > 120 {
            return Err(EngineError::Invalid(
                "collection name must contain 1–120 bytes".into(),
            ));
        }
        self.connection
            .execute("INSERT INTO collections(name) VALUES (?1)", [name.trim()])?;
        Ok(self.connection.last_insert_rowid())
    }
    pub fn rename_collection(&self, id: i64, name: &str) -> Result<(), EngineError> {
        if name.trim().is_empty() || name.len() > 120 {
            return Err(EngineError::Invalid("invalid collection name".into()));
        }
        self.connection.execute(
            "UPDATE collections SET name=?1 WHERE id=?2",
            params![name.trim(), id],
        )?;
        Ok(())
    }
    pub fn add_to_collection(&self, id: i64, m: &Media) -> Result<(), EngineError> {
        let tx = self.connection.unchecked_transaction()?;
        self.favorite(m)?;
        tx.execute(
            "INSERT OR IGNORE INTO collection_items VALUES (?1,?2,?3)",
            params![id, m.provider, m.id],
        )?;
        tx.commit()?;
        Ok(())
    }
    pub fn collections(&self) -> Result<Vec<(i64, String)>, EngineError> {
        let mut stmt = self
            .connection
            .prepare("SELECT id,name FROM collections ORDER BY name")?;
        Ok(stmt
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<Result<_, _>>()?)
    }
    pub fn collection_items(&self, id: i64) -> Result<Vec<Media>, EngineError> {
        let mut stmt=self.connection.prepare("SELECT f.metadata FROM favorites f JOIN collection_items c ON f.provider=c.provider AND f.media_id=c.media_id WHERE c.collection_id=?1")?;
        stmt.query_map([id], |r| r.get::<_, String>(0))?
            .map(|v| Ok(serde_json::from_str(&v?)?))
            .collect()
    }
    pub fn save_preferences(&self, p: &Preferences) -> Result<(), EngineError> {
        if !(1..=12).contains(&p.columns)
            || p.accent.len() != 7
            || !p.accent.starts_with('#')
            || !p.accent[1..].chars().all(|c| c.is_ascii_hexdigit())
        {
            return Err(EngineError::Invalid(
                "invalid appearance preferences".into(),
            ));
        }
        self.connection.execute("INSERT INTO preferences VALUES (1,?1) ON CONFLICT(id) DO UPDATE SET json=excluded.json",[serde_json::to_string(p)?])?;
        Ok(())
    }
    pub fn preferences(&self) -> Result<Preferences, EngineError> {
        use rusqlite::OptionalExtension;
        let json: Option<String> = self
            .connection
            .query_row("SELECT json FROM preferences WHERE id=1", [], |r| r.get(0))
            .optional()?;
        Ok(match json {
            Some(s) => serde_json::from_str(&s)?,
            None => Preferences::default(),
        })
    }
    pub fn record_search(&self, query: &str) -> Result<(), EngineError> {
        if !self.preferences()?.private_browsing {
            if query.len() > 512 {
                return Err(EngineError::Invalid("query too long".into()));
            }
            self.connection
                .execute("INSERT INTO history(query) VALUES (?1)", [query])?;
            self.connection.execute("DELETE FROM history WHERE id NOT IN (SELECT id FROM history ORDER BY id DESC LIMIT 1000)",[])?;
        }
        Ok(())
    }
    pub fn history(&self, query: &str) -> Result<Vec<String>, EngineError> {
        let mut stmt=self.connection.prepare("SELECT DISTINCT query FROM history WHERE instr(lower(query),lower(?1))>0 ORDER BY id DESC LIMIT 100")?;
        Ok(stmt
            .query_map([query], |r| r.get(0))?
            .collect::<Result<_, _>>()?)
    }
    pub fn clear_history(&self) -> Result<(), EngineError> {
        self.connection.execute("DELETE FROM history", [])?;
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn private_and_restricted_media_never_enter_public_favorites() {
        let store = Store::memory().unwrap();
        for provider in ["pinterest", "giphy", "klipy", "unknown"] {
            let media = Media::empty(
                provider,
                "private".into(),
                "Private account item".into(),
                "https://example.org/private".into(),
            );
            assert!(store.favorite(&media).is_err());
        }
        assert!(store.favorites().unwrap().is_empty());
    }
    #[test]
    fn migrates_and_preserves() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("data.db");
        {
            let s = Store::open(&path).unwrap();
            s.create_collection("Space").unwrap();
        }
        assert_eq!(
            Store::open(&path).unwrap().collections().unwrap()[0].1,
            "Space"
        );
    }
    #[test]
    fn damaged_or_newer_databases_are_rejected_without_replacement() {
        let dir = tempfile::tempdir().unwrap();
        let damaged = dir.path().join("damaged.db");
        let bytes = b"damaged user data that must not be silently replaced";
        std::fs::write(&damaged, bytes).unwrap();
        assert!(Store::open(&damaged).is_err());
        assert_eq!(std::fs::read(&damaged).unwrap(), bytes);

        let newer = dir.path().join("newer.db");
        {
            let connection = Connection::open(&newer).unwrap();
            connection.pragma_update(None, "user_version", 2).unwrap();
            connection
                .execute_batch("CREATE TABLE future_data(value TEXT); INSERT INTO future_data VALUES ('preserve me');")
                .unwrap();
        }
        let before = std::fs::read(&newer).unwrap();
        assert!(matches!(Store::open(&newer), Err(EngineError::Invalid(_))));
        assert_eq!(std::fs::read(&newer).unwrap(), before);
    }
    #[test]
    fn malformed_privacy_preferences_fail_without_recording_history() {
        let store = Store::memory().unwrap();
        store
            .connection
            .execute(
                "INSERT INTO preferences VALUES (1,?1)",
                [r#"{"private_browsing":"invalid"}"#],
            )
            .unwrap();
        assert!(store.preferences().is_err());
        assert!(store.record_search("must not persist").is_err());
        assert!(store.history("").unwrap().is_empty());
    }
    #[test]
    fn private_history_and_preferences() {
        let s = Store::memory().unwrap();
        let p = Preferences {
            private_browsing: true,
            ..Default::default()
        };
        s.save_preferences(&p).unwrap();
        s.record_search("private").unwrap();
        assert!(s.history("").unwrap().is_empty());
        assert_eq!(s.preferences().unwrap(), p);
        assert!(!serde_json::to_string(&p).unwrap().contains("token"));
    }
    #[test]
    fn failed_collection_add_preserves_existing_favorites_and_leaves_no_new_rows() {
        let store = Store::memory().unwrap();
        let original = Media::empty(
            "artic",
            "existing".into(),
            "Original metadata".into(),
            "https://www.artic.edu/artworks/1".into(),
        );
        store.favorite(&original).unwrap();
        let mut replacement = original.clone();
        replacement.title = "Updated metadata".into();
        assert!(store.add_to_collection(999, &replacement).is_err());
        assert_eq!(store.favorites().unwrap()[0].title, original.title);
        replacement.id = "new".into();
        assert!(store.add_to_collection(999, &replacement).is_err());
        assert_eq!(store.favorites().unwrap().len(), 1);
        let collection = store.create_collection("Art").unwrap();
        store.add_to_collection(collection, &replacement).unwrap();
        assert_eq!(store.favorites().unwrap().len(), 2);
        assert_eq!(
            store.collection_items(collection).unwrap()[0].title,
            replacement.title
        );
    }
    #[test]
    fn favorite_deduplicates_and_collection_integrity() {
        let s = Store::memory().unwrap();
        let m = Media::empty(
            "artic",
            "1".into(),
            "Art".into(),
            "https://www.artic.edu/artworks/1".into(),
        );
        s.favorite(&m).unwrap();
        s.favorite(&m).unwrap();
        assert_eq!(s.favorites().unwrap().len(), 1);
        let id = s.create_collection("Art").unwrap();
        s.add_to_collection(id, &m).unwrap();
        assert_eq!(s.collection_items(id).unwrap().len(), 1);
        s.remove_favorite("artic", "1").unwrap();
        assert!(s.collection_items(id).unwrap().is_empty());
    }
}
