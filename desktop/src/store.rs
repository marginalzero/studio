use crate::Profile;
use rusqlite::{Connection, params};
use serde::Serialize;
use std::{
    path::Path,
    sync::{Arc, Mutex},
};
use uuid::Uuid;

pub trait Vault: Send + Sync {
    fn get(&self, id: &str) -> Result<String, String>;
    fn set(&self, id: &str, value: &str) -> Result<(), String>;
    fn remove(&self, id: &str) -> Result<(), String>;
}
pub struct SystemVault;
fn unavailable(_: keyring::Error) -> String {
    "Credential store unavailable. Unlock it or use a session-only credential.".into()
}
fn entry(id: &str) -> Result<keyring::Entry, String> {
    keyring::Entry::new("com.marginalzero.krustdb.studio", id).map_err(unavailable)
}
impl Vault for SystemVault {
    fn get(&self, id: &str) -> Result<String, String> {
        entry(id)?.get_password().map_err(unavailable)
    }
    fn set(&self, id: &str, value: &str) -> Result<(), String> {
        entry(id)?.set_password(value).map_err(unavailable)
    }
    fn remove(&self, id: &str) -> Result<(), String> {
        match entry(id)?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(e) => Err(unavailable(e)),
        }
    }
}
#[derive(Serialize)]
pub struct Saved {
    pub id: String,
    pub profile: Profile,
    pub remember: bool,
}
pub struct Store {
    db: Mutex<Connection>,
    vault: Arc<dyn Vault>,
}
fn local_error(_: rusqlite::Error) -> String {
    "Local settings unavailable. Check storage and permissions.".into()
}
impl Store {
    pub fn open(path: &Path, vault: Arc<dyn Vault>) -> Result<Self, String> {
        let mut db = Connection::open(path).map_err(local_error)?;
        let version: i32 = db
            .query_row("PRAGMA user_version", [], |row| row.get(0))
            .map_err(local_error)?;
        if version > 1 {
            return Err(
                "Settings require a newer Studio. Reopen with that version or restore a backup."
                    .into(),
            );
        }
        if version == 0 {
            let tx = db.transaction().map_err(local_error)?;
            tx.execute_batch(
                "CREATE TABLE IF NOT EXISTS scripts(name TEXT PRIMARY KEY, source TEXT NOT NULL);
        CREATE TABLE IF NOT EXISTS history(source TEXT NOT NULL);
        CREATE TABLE IF NOT EXISTS profiles(id TEXT PRIMARY KEY, profile TEXT NOT NULL, vault TEXT);
        CREATE INDEX IF NOT EXISTS profile_names ON profiles(profile);
        PRAGMA user_version=1;",
            )
            .map_err(local_error)?;
            for sql in [
                "SELECT name,source FROM scripts",
                "SELECT source FROM history",
                "SELECT id,profile,vault FROM profiles",
            ] {
                tx.prepare(sql).map_err(|_|"Cannot upgrade settings. Reopen with the previous version or restore a backup.")?;
            }
            tx.commit().map_err(local_error)?;
        }
        Ok(Self {
            db: Mutex::new(db),
            vault,
        })
    }
    pub fn list(&self) -> Result<Vec<Saved>, String> {
        let db = self.db.lock().unwrap();
        let mut stmt = db
            .prepare("SELECT id,profile,vault IS NOT NULL FROM profiles ORDER BY rowid")
            .map_err(local_error)?;
        let mut rows = stmt.query([]).map_err(local_error)?;
        let mut result = vec![];
        while let Some(row) = rows.next().map_err(local_error)? {
            result.push(Saved {
                id: row.get(0).map_err(local_error)?,
                profile: serde_json::from_str(&row.get::<_, String>(1).map_err(local_error)?)
                    .map_err(|_| "Invalid saved profile")?,
                remember: row.get(2).map_err(local_error)?,
            })
        }
        Ok(result)
    }
    fn profile_row(db: &Connection, id: &str) -> Result<(String, Option<String>), String> {
        db.query_row("SELECT profile,vault FROM profiles WHERE id=?", [id], |r| {
            Ok((r.get(0)?, r.get(1)?))
        })
        .map_err(local_error)
    }
    pub fn credential(&self, id: &str, p: &Profile) -> Result<String, String> {
        let db = self.db.lock().unwrap();
        let (raw, reference) = Self::profile_row(&db, id)?;
        if serde_json::from_str::<Profile>(&raw).map_err(|_| "Invalid profile")? != *p {
            return Err("Profile changed. Enter credentials again.".into());
        }
        self.vault.get(&reference.ok_or("Enter a credential")?)
    }
    pub fn save(
        &self,
        id: Option<&str>,
        profile: Profile,
        secret: Option<&str>,
    ) -> Result<Saved, String> {
        profile.validate()?;
        let raw = serde_json::to_string(&profile).map_err(|_| "Invalid profile")?;
        let mut db = self.db.lock().unwrap();
        let tx = db.transaction().map_err(local_error)?;
        let old = if let Some(key) = id {
            Self::profile_row(&tx, key)?.1
        } else {
            None
        };
        let id = id.map_or_else(|| Uuid::new_v4().to_string(), str::to_owned);
        let reference = secret.map(|_| Uuid::new_v4().to_string());
        tx.execute(
            "INSERT OR REPLACE INTO profiles VALUES(?,?,?)",
            params![id, raw, reference],
        )
        .map_err(local_error)?;
        if let (Some(key), Some(value)) = (&reference, secret) {
            if value.is_empty() {
                return Err("Enter a credential to remember".into());
            }
            self.vault.set(key, value)?;
        }
        if let Err(e) = tx.commit() {
            if let Some(key) = reference {
                self.vault.remove(&key)?
            }
            return Err(local_error(e));
        }
        if let Some(key) = old {
            self.vault.remove(&key)?
        }
        Ok(Saved {
            id,
            profile,
            remember: secret.is_some(),
        })
    }
    pub fn delete(&self, id: &str) -> Result<(), String> {
        let db = self.db.lock().unwrap();
        if let Some(key) = Self::profile_row(&db, id)?.1 {
            self.vault.remove(&key)?
        }
        db.execute("DELETE FROM profiles WHERE id=?", [id])
            .map_err(local_error)?;
        Ok(())
    }
}
impl Store {
    pub fn save_script(&self, name: &str, q: &str) -> Result<(), String> {
        if name.trim().is_empty() || name.len() > 255 || q.len() > krustdb_client::LIMIT {
            return Err("Check script name and size".into());
        }
        self.db
            .lock()
            .unwrap()
            .execute("INSERT OR REPLACE INTO scripts VALUES(?,?)", [name, q])
            .map_err(local_error)?;
        Ok(())
    }
    pub fn scripts(&self) -> Result<Vec<(String, String)>, String> {
        let db = self.db.lock().unwrap();
        let mut stmt = db
            .prepare("SELECT name,source FROM scripts ORDER BY name")
            .map_err(local_error)?;
        stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
            .map_err(local_error)?
            .collect::<Result<_, _>>()
            .map_err(local_error)
    }
    pub fn record(&self, q: &str, enabled: bool) -> Result<(), String> {
        if enabled {
            let mut db = self.db.lock().unwrap();
            let tx = db.transaction().map_err(local_error)?;
            tx.execute("INSERT INTO history VALUES(?)", [q])
                .map_err(local_error)?;
            tx.execute("DELETE FROM history WHERE rowid NOT IN (SELECT rowid FROM history ORDER BY rowid DESC LIMIT 100)",[]).map_err(local_error)?;
            tx.commit().map_err(local_error)?;
        }
        Ok(())
    }
    pub fn history(&self) -> Result<Vec<String>, String> {
        let db = self.db.lock().unwrap();
        let mut stmt = db
            .prepare("SELECT source FROM history ORDER BY rowid DESC")
            .map_err(local_error)?;
        stmt.query_map([], |r| r.get(0))
            .map_err(local_error)?
            .collect::<Result<_, _>>()
            .map_err(local_error)
    }
    pub fn clear_history(&self) -> Result<(), String> {
        self.db
            .lock()
            .unwrap()
            .execute("DELETE FROM history", [])
            .map_err(local_error)?;
        Ok(())
    }
}
