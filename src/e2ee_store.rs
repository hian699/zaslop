//! Per-account SQLite storage for Zalo Signal v3 E2EE identity, prekeys, sessions, and peers.

use std::path::{Path, PathBuf};

use anyhow::{anyhow, Result};
use rusqlite::{params, Connection, OptionalExtension};

use crate::e2ee::{OneTimePreKey, SessionRecord, SignalKeyPair, SignedPreKey};

/// Stored identity record for one account & device ID.
#[derive(Clone)]
pub struct StoredIdentity {
    pub uin: String,
    pub device_id: u8,
    pub registration_id: u32,
    pub key_pair: SignalKeyPair,
    pub current_op_id: u32,
    pub last_init_ts: i64,
}

/// Stored E2EE peer state.
#[derive(Debug, Clone)]
pub struct StoredPeer {
    pub uid: String,
    pub enabled: bool,
    pub devices: Vec<u8>,
    pub stale: bool,
    pub updated_ts: i64,
}

/// Resolve the isolated Signal E2EE SQLite path for `uin`.
pub fn e2ee_db_path_for_account(uin: &str) -> PathBuf {
    let msg_db = crate::store::db_path_for_account(uin);
    Path::new(&msg_db)
        .parent()
        .map(|p| p.join("e2ee_signal.db"))
        .unwrap_or_else(|| PathBuf::from(format!("e2ee_signal_{uin}.db")))
}

/// Account-isolated SQLite store for E2EE Signal state.
pub struct E2eeStore {
    conn: Connection,
}

impl E2eeStore {
    /// Open or create an E2EE Signal store at `path`.
    pub fn open(path: &Path) -> Result<Self> {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                let _ = std::fs::create_dir_all(parent);
            }
        }
        let conn = Connection::open(path)?;
        let _ = conn.pragma_update(None, "journal_mode", "WAL");
        let store = Self { conn };
        store.init_schema()?;
        Ok(store)
    }

    /// Open an isolated in-memory store for offline regression tests.
    pub fn open_in_memory() -> Result<Self> {
        let conn = Connection::open_in_memory()?;
        let store = Self { conn };
        store.init_schema()?;
        Ok(store)
    }

    fn init_schema(&self) -> Result<()> {
        self.conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS e2ee_identity (
                id INTEGER PRIMARY KEY CHECK (id = 1),
                uin TEXT NOT NULL,
                device_id INTEGER NOT NULL,
                registration_id INTEGER NOT NULL,
                pub_key BLOB NOT NULL,
                priv_key BLOB NOT NULL,
                current_op_id INTEGER NOT NULL DEFAULT 0,
                last_init_ts INTEGER NOT NULL DEFAULT 0
            );
            CREATE TABLE IF NOT EXISTS e2ee_signed_prekeys (
                key_id INTEGER PRIMARY KEY,
                pub_key BLOB NOT NULL,
                priv_key BLOB NOT NULL,
                signature BLOB NOT NULL,
                ts INTEGER NOT NULL
            );
            CREATE TABLE IF NOT EXISTS e2ee_prekeys (
                key_id INTEGER PRIMARY KEY,
                pub_key BLOB NOT NULL,
                priv_key BLOB NOT NULL,
                ts INTEGER NOT NULL
            );
            CREATE TABLE IF NOT EXISTS e2ee_sessions (
                address TEXT PRIMARY KEY,
                record_json TEXT NOT NULL,
                updated_ts INTEGER NOT NULL
            );
            CREATE TABLE IF NOT EXISTS e2ee_peers (
                uid TEXT PRIMARY KEY,
                enabled INTEGER NOT NULL DEFAULT 0,
                devices_json TEXT NOT NULL DEFAULT '[]',
                stale INTEGER NOT NULL DEFAULT 0,
                updated_ts INTEGER NOT NULL
            );",
        )?;
        Ok(())
    }

    /// Load the local E2EE identity if initialized.
    pub fn load_identity(&self) -> Result<Option<StoredIdentity>> {
        let row = self
            .conn
            .query_row(
                "SELECT uin, device_id, registration_id, pub_key, priv_key, current_op_id, last_init_ts
                 FROM e2ee_identity WHERE id = 1",
                [],
                |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, u32>(1)?,
                        r.get::<_, u32>(2)?,
                        r.get::<_, Vec<u8>>(3)?,
                        r.get::<_, Vec<u8>>(4)?,
                        r.get::<_, u32>(5)?,
                        r.get::<_, i64>(6)?,
                    ))
                },
            )
            .optional()?;
        let Some((uin, device_id, registration_id, pub_key, priv_key, current_op_id, last_init_ts)) =
            row
        else {
            return Ok(None);
        };
        let key_pair = SignalKeyPair::from_slices(&pub_key, &priv_key)?;
        Ok(Some(StoredIdentity {
            uin,
            device_id: device_id as u8,
            registration_id,
            key_pair,
            current_op_id,
            last_init_ts,
        }))
    }

    /// Persist the local E2EE identity.
    pub fn save_identity(&self, id: &StoredIdentity) -> Result<()> {
        self.conn.execute(
            "INSERT INTO e2ee_identity (id, uin, device_id, registration_id, pub_key, priv_key, current_op_id, last_init_ts)
             VALUES (1, ?1, ?2, ?3, ?4, ?5, ?6, ?7)
             ON CONFLICT(id) DO UPDATE SET
               uin = excluded.uin,
               device_id = excluded.device_id,
               registration_id = excluded.registration_id,
               pub_key = excluded.pub_key,
               priv_key = excluded.priv_key,
               current_op_id = excluded.current_op_id,
               last_init_ts = excluded.last_init_ts",
            params![
                id.uin,
                u32::from(id.device_id),
                id.registration_id,
                id.key_pair.public_key.as_slice(),
                id.key_pair.private_key.as_slice(),
                id.current_op_id,
                id.last_init_ts,
            ],
        )?;
        Ok(())
    }

    /// Update only `current_op_id` on the stored identity.
    pub fn set_current_op_id(&self, op_id: u32) -> Result<()> {
        self.conn.execute(
            "UPDATE e2ee_identity SET current_op_id = ?1 WHERE id = 1",
            params![op_id],
        )?;
        Ok(())
    }

    /// Save a signed prekey.
    pub fn save_signed_prekey(&self, spk: &SignedPreKey, ts: i64) -> Result<()> {
        self.conn.execute(
            "INSERT INTO e2ee_signed_prekeys (key_id, pub_key, priv_key, signature, ts)
             VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT(key_id) DO UPDATE SET
               pub_key = excluded.pub_key,
               priv_key = excluded.priv_key,
               signature = excluded.signature,
               ts = excluded.ts",
            params![
                spk.key_id,
                spk.key_pair.public_key.as_slice(),
                spk.key_pair.private_key.as_slice(),
                spk.signature.as_slice(),
                ts,
            ],
        )?;
        Ok(())
    }

    /// Load a signed prekey by `key_id`.
    pub fn load_signed_prekey(&self, key_id: u32) -> Result<Option<SignedPreKey>> {
        let row = self
            .conn
            .query_row(
                "SELECT pub_key, priv_key, signature FROM e2ee_signed_prekeys WHERE key_id = ?1",
                params![key_id],
                |r| {
                    Ok((
                        r.get::<_, Vec<u8>>(0)?,
                        r.get::<_, Vec<u8>>(1)?,
                        r.get::<_, Vec<u8>>(2)?,
                    ))
                },
            )
            .optional()?;
        let Some((pub_key, priv_key, sig_vec)) = row else {
            return Ok(None);
        };
        let key_pair = SignalKeyPair::from_slices(&pub_key, &priv_key)?;
        let signature: [u8; 64] = sig_vec
            .try_into()
            .map_err(|_| anyhow!("invalid signed prekey signature length"))?;
        Ok(Some(SignedPreKey {
            key_id,
            key_pair,
            signature,
        }))
    }

    /// Persist a batch of one-time prekeys.
    pub fn save_prekeys(&self, keys: &[OneTimePreKey], ts: i64) -> Result<()> {
        let tx = self.conn.unchecked_transaction()?;
        for k in keys {
            tx.execute(
                "INSERT INTO e2ee_prekeys (key_id, pub_key, priv_key, ts)
                 VALUES (?1, ?2, ?3, ?4)
                 ON CONFLICT(key_id) DO UPDATE SET
                   pub_key = excluded.pub_key,
                   priv_key = excluded.priv_key,
                   ts = excluded.ts",
                params![
                    k.key_id,
                    k.key_pair.public_key.as_slice(),
                    k.key_pair.private_key.as_slice(),
                    ts,
                ],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    /// Load a one-time prekey by `key_id`.
    pub fn load_prekey(&self, key_id: u32) -> Result<Option<OneTimePreKey>> {
        let row = self
            .conn
            .query_row(
                "SELECT pub_key, priv_key FROM e2ee_prekeys WHERE key_id = ?1",
                params![key_id],
                |r| Ok((r.get::<_, Vec<u8>>(0)?, r.get::<_, Vec<u8>>(1)?)),
            )
            .optional()?;
        let Some((pub_key, priv_key)) = row else {
            return Ok(None);
        };
        let key_pair = SignalKeyPair::from_slices(&pub_key, &priv_key)?;
        Ok(Some(OneTimePreKey { key_id, key_pair }))
    }

    /// Remove a consumed one-time prekey.
    pub fn remove_prekey(&self, key_id: u32) -> Result<()> {
        self.conn
            .execute("DELETE FROM e2ee_prekeys WHERE key_id = ?1", params![key_id])?;
        Ok(())
    }

    /// Clear all one-time prekeys (e.g. after identity rotation).
    pub fn clear_prekeys(&self) -> Result<()> {
        self.conn.execute("DELETE FROM e2ee_prekeys", [])?;
        Ok(())
    }

    /// Load a Signal session record for `address` (formatted as `<uid>.<device_id>`).
    pub fn load_session(&self, address: &str) -> Result<Option<SessionRecord>> {
        let json: Option<String> = self
            .conn
            .query_row(
                "SELECT record_json FROM e2ee_sessions WHERE address = ?1",
                params![address],
                |r| r.get(0),
            )
            .optional()?;
        match json {
            Some(s) => Ok(Some(SessionRecord::from_json(&s)?)),
            None => Ok(None),
        }
    }

    /// Save a Signal session record for `address` (formatted as `<uid>.<device_id>`).
    pub fn save_session(&self, address: &str, record: &SessionRecord, ts: i64) -> Result<()> {
        let json = record.to_json()?;
        self.conn.execute(
            "INSERT INTO e2ee_sessions (address, record_json, updated_ts)
             VALUES (?1, ?2, ?3)
             ON CONFLICT(address) DO UPDATE SET
               record_json = excluded.record_json,
               updated_ts = excluded.updated_ts",
            params![address, json, ts],
        )?;
        Ok(())
    }

    /// Delete a stored Signal session for `address`.
    pub fn remove_session(&self, address: &str) -> Result<()> {
        self.conn
            .execute("DELETE FROM e2ee_sessions WHERE address = ?1", params![address])?;
        Ok(())
    }

    /// Mark all sessions for `uid` as stale or delete them on key rotation.
    pub fn mark_peer_stale(&self, uid: &str, ts: i64) -> Result<()> {
        self.conn.execute(
            "INSERT INTO e2ee_peers (uid, enabled, devices_json, stale, updated_ts)
             VALUES (?1, 1, '[]', 1, ?2)
             ON CONFLICT(uid) DO UPDATE SET stale = 1, updated_ts = excluded.updated_ts",
            params![uid, ts],
        )?;
        Ok(())
    }

    /// Upsert E2EE peer status and device list.
    pub fn upsert_peer(
        &self,
        uid: &str,
        enabled: bool,
        devices: &[u8],
        stale: bool,
        ts: i64,
    ) -> Result<()> {
        let devices_json = serde_json::to_string(devices)?;
        self.conn.execute(
            "INSERT INTO e2ee_peers (uid, enabled, devices_json, stale, updated_ts)
             VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT(uid) DO UPDATE SET
               enabled = excluded.enabled,
               devices_json = excluded.devices_json,
               stale = excluded.stale,
               updated_ts = excluded.updated_ts",
            params![uid, i32::from(enabled), devices_json, i32::from(stale), ts],
        )?;
        Ok(())
    }

    /// Load E2EE peer status if recorded.
    pub fn load_peer(&self, uid: &str) -> Result<Option<StoredPeer>> {
        let row = self
            .conn
            .query_row(
                "SELECT enabled, devices_json, stale, updated_ts FROM e2ee_peers WHERE uid = ?1",
                params![uid],
                |r| {
                    Ok((
                        r.get::<_, i32>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, i32>(2)?,
                        r.get::<_, i64>(3)?,
                    ))
                },
            )
            .optional()?;
        let Some((enabled, devices_json, stale, updated_ts)) = row else {
            return Ok(None);
        };
        let devices: Vec<u8> = serde_json::from_str(&devices_json).unwrap_or_default();
        Ok(Some(StoredPeer {
            uid: uid.to_string(),
            enabled: enabled != 0,
            devices,
            stale: stale != 0,
            updated_ts,
        }))
    }

    /// Return whether `uid` is recorded as E2EE-enabled.
    pub fn is_peer_enabled(&self, uid: &str) -> bool {
        self.load_peer(uid).ok().flatten().is_some_and(|p| p.enabled)
    }

    /// Clear all stored E2EE state in this account database.
    pub fn clear_all(&self) -> Result<()> {
        self.conn.execute_batch(
            "DELETE FROM e2ee_identity;
             DELETE FROM e2ee_signed_prekeys;
             DELETE FROM e2ee_prekeys;
             DELETE FROM e2ee_sessions;
             DELETE FROM e2ee_peers;",
        )?;
        Ok(())
    }
}
