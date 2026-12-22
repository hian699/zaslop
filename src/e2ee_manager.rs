//! Account-scoped E2EE Signal v3 session manager driving WS key registration,
//! session handshake, message decryption, and offline queue buffering.

use std::collections::HashSet;
use std::sync::Mutex;

use anyhow::{anyhow, Result};
use base64::{engine::general_purpose::STANDARD as B64, Engine as _};
use serde_json::{json, Value};

use crate::e2ee::{
    self, decrypt_e2ee_wire_message, encrypt_message, generate_identity_key_pair,
    generate_prekeys, generate_registration_id, generate_signed_prekey, init_session_alice,
    is_e2ee_wire_message, is_own_device_echo, mark_undecryptable_wire_message,
    split_type_and_msg, PreKeyBundle, DEFAULT_PREKEY_BATCH,
    DEVICE_ID_PC, SIGNAL_TYPE_PREKEY, ZASLOP_E2EE_DEVICE_ID,
};
use crate::e2ee_store::{e2ee_db_path_for_account, E2eeStore, StoredIdentity};
use crate::socket::{
    self, CMD_E2EE_ACK_INIT_SESSION, CMD_E2EE_DELETE_KEY, CMD_E2EE_DELETE_QUEUE_ACK_1_1,
    CMD_E2EE_DELETE_QUEUE_ACK_GROUP, CMD_E2EE_DISABLE, CMD_E2EE_DONE_PROCESS_SESSION,
    CMD_E2EE_ENABLE, CMD_E2EE_GET_BUNDLE, CMD_E2EE_GET_KEY_ID, CMD_E2EE_GET_LIST_USER,
    CMD_E2EE_INIT_SESSION, CMD_E2EE_NOTIFY_DELETE_KEY, CMD_E2EE_OFFLINE_ACK_1_1,
    CMD_E2EE_OFFLINE_ACK_GROUP, CMD_E2EE_REQUEST_PREKEYS, CMD_E2EE_SUBMIT_BUNDLE,
    CMD_E2EE_SUBMIT_PREKEYS, WS_E2EE_RPC_TIMEOUT_MS,
};

const MAX_PENDING_EVENTS: usize = 256;
const ACK_DELETE_CHUNK_SIZE: usize = 50;

/// Inner mutable state protected by a short non-awaited mutex.
#[derive(Default)]
struct E2eeInner {
    active_uin: String,
    store: Option<E2eeStore>,
    ready: bool,
    init_in_flight: bool,
    my_subdevices: Vec<u8>,
    pending_sessions: Vec<(u16, Value)>,
    pending_messages: Vec<(u16, Value)>,
}

/// Decide whether this WEB device needs to register a new Signal prekey bundle.
///
/// Missing local identity, missing server bundle (`Ok(None)`), or mismatched
/// registration IDs trigger registration; transient RPC errors (`Err(())`) keep local keys.
pub fn decide_need_register(
    local_reg_id: Option<u32>,
    server_key_res: std::result::Result<Option<u32>, ()>,
) -> bool {
    match (local_reg_id, server_key_res) {
        (None, _) => true,
        (Some(_), Ok(None)) => true,
        (Some(local), Ok(Some(srv))) => local != srv,
        (Some(_), Err(())) => false,
    }
}

/// Outbound encrypted 1:1 text payload targeting one recipient device.
#[derive(Debug, Clone)]
pub struct OutboundE2eeTextEntry {
    pub to_uid: String,
    pub device_id: u8,
    pub message_cipher: String,
    pub text_props_cipher: Option<String>,
    pub sender_iid: u32,
    pub remote_iid: u32,
}

/// Outbound encrypted 1:1 sticker payload targeting one recipient device.
#[derive(Debug, Clone)]
pub struct OutboundE2eeStickerEntry {
    pub to_uid: String,
    pub device_id: u8,
    pub sticker_id_cipher: String,
    pub cate_id_cipher: String,
    pub type_cipher: String,
    pub sender_iid: u32,
    pub remote_iid: u32,
}

/// Global process manager for the active account's Signal v3 E2EE state.
pub struct E2eeManager {
    inner: Mutex<E2eeInner>,
}

impl E2eeManager {
    /// Return the global singleton manager.
    pub fn global() -> &'static Self {
        static INSTANCE: std::sync::OnceLock<E2eeManager> = std::sync::OnceLock::new();
        INSTANCE.get_or_init(|| Self {
            inner: Mutex::new(E2eeInner::default()),
        })
    }

    /// Construct an isolated manager backed by an in-memory store for offline tests.
    pub fn new_for_test(uin: &str, store: E2eeStore) -> Self {
        Self {
            inner: Mutex::new(E2eeInner {
                active_uin: uin.to_string(),
                store: Some(store),
                ready: true,
                init_in_flight: false,
                my_subdevices: Vec::new(),
                pending_sessions: Vec::new(),
                pending_messages: Vec::new(),
            }),
        }
    }

    /// Build a Signal address string `<uid>.<device_id>`.
    pub fn address(uid: &str, device_id: u8) -> String {
        format!("{uid}.{device_id}")
    }

    /// Reset all in-memory state (called on account switch or sign-out).
    pub fn reset(&self) {
        if let Ok(mut g) = self.inner.lock() {
            *g = E2eeInner::default();
        }
    }

    /// Ensure the store is open for `uin` without running network registration.
    pub fn open_for_account(&self, uin: &str) -> Result<()> {
        if uin.is_empty() || !crate::account_manager::is_safe_uin(uin) {
            return Err(anyhow!("invalid account UIN for E2EE store"));
        }
        let mut g = self.inner.lock().map_err(|_| anyhow!("E2EE lock poisoned"))?;
        if g.active_uin == uin && g.store.is_some() {
            return Ok(());
        }
        let path = e2ee_db_path_for_account(uin);
        let store = E2eeStore::open(&path)?;
        g.active_uin = uin.to_string();
        g.store = Some(store);
        g.ready = false;
        g.init_in_flight = false;
        g.my_subdevices.clear();
        g.pending_sessions.clear();
        g.pending_messages.clear();
        Ok(())
    }

    /// Buffer an E2EE session event if initialization is not yet ready.
    /// Returns `true` if the event was buffered, `false` if caller should process immediately.
    pub fn buffer_session_if_unready(&self, cmd: u16, payload: &Value) -> bool {
        let Ok(mut g) = self.inner.lock() else {
            return false;
        };
        if g.ready {
            return false;
        }
        if g.pending_sessions.len() < MAX_PENDING_EVENTS {
            g.pending_sessions.push((cmd, payload.clone()));
        }
        true
    }

    /// Buffer an E2EE message event if initialization is not yet ready.
    /// Returns `true` if the event was buffered, `false` if caller should decrypt immediately.
    pub fn buffer_message_if_unready(&self, cmd: u16, payload: &Value) -> bool {
        let Ok(mut g) = self.inner.lock() else {
            return false;
        };
        if g.ready {
            return false;
        }
        if g.pending_messages.len() < MAX_PENDING_EVENTS {
            g.pending_messages.push((cmd, payload.clone()));
        }
        true
    }

    /// Initialize E2EE identity & bundles upon WebSocket `CMD_AUTHEN`.
    ///
    /// Returns buffered `(cmd, payload)` message frames drained once ready.
    pub async fn initialize_on_ws_auth(&self, uin: &str) -> Vec<(u16, Value)> {
        if let Err(e) = self.open_for_account(uin) {
            crate::logger::log_sync(&format!("E2EE open store failed: {e}"));
            return Vec::new();
        }
        let should_run = {
            let Ok(mut g) = self.inner.lock() else {
                return Vec::new();
            };
            if g.init_in_flight {
                return Vec::new();
            }
            g.init_in_flight = true;
            true
        };
        if !should_run {
            return Vec::new();
        }

        let local_id = self.load_identity_snapshot(uin);
        let server_key_res = fetch_server_key_id().await.map_err(|e| {
            crate::logger::log_sync(&format!("E2EE get keyId transient error: {e}"));
        });
        let need_register =
            decide_need_register(local_id.as_ref().map(|i| i.registration_id), server_key_res);

        let mut just_registered = false;
        if need_register {
            if let Err(e) = self.register_new_bundle(uin).await {
                crate::logger::log_sync(&format!("E2EE bundle register failed: {e}"));
            } else {
                just_registered = true;
                crate::logger::log_sync("E2EE bundle registered for WEB device");
                let _ = self.init_own_subdevices(uin).await;
            }
        }
        if let Err(e) = self.sync_e2ee_peer_list(uin, just_registered).await {
            crate::logger::log_sync(&format!("E2EE peer list sync skipped: {e}"));
        }

        let (sessions_to_process, messages_to_drain) = {
            let Ok(mut g) = self.inner.lock() else {
                return Vec::new();
            };
            g.init_in_flight = false;
            g.ready = true;
            let s = std::mem::take(&mut g.pending_sessions);
            let m = std::mem::take(&mut g.pending_messages);
            (s, m)
        };

        for (cmd, payload) in sessions_to_process {
            self.handle_session_event(uin, cmd, &payload).await;
        }
        messages_to_drain
    }

    fn load_identity_snapshot(&self, uin: &str) -> Option<StoredIdentity> {
        let g = self.inner.lock().ok()?;
        if g.active_uin != uin {
            return None;
        }
        g.store.as_ref()?.load_identity().ok().flatten()
    }

    /// Generate and submit a new identity key + signed prekey + 20 one-time prekeys.
    async fn register_new_bundle(&self, uin: &str) -> Result<()> {
        let now_ts = crate::login::unix_now();
        let ik = generate_identity_key_pair(uin, ZASLOP_E2EE_DEVICE_ID);
        let reg_id = generate_registration_id()?;
        let spk = generate_signed_prekey(&ik, reg_id + 1)?;
        let opks = generate_prekeys(reg_id + 3, DEFAULT_PREKEY_BATCH)?;
        let op_id = DEFAULT_PREKEY_BATCH;

        let identity = StoredIdentity {
            uin: uin.to_string(),
            device_id: ZASLOP_E2EE_DEVICE_ID,
            registration_id: reg_id,
            key_pair: ik.clone(),
            current_op_id: op_id,
            last_init_ts: now_ts,
        };

        {
            let g = self.inner.lock().map_err(|_| anyhow!("E2EE lock poisoned"))?;
            let store = g.store.as_ref().ok_or_else(|| anyhow!("E2EE store not open"))?;
            store.clear_prekeys()?;
            store.save_identity(&identity)?;
            store.save_signed_prekey(&spk, now_ts)?;
            store.save_prekeys(&opks, now_ts)?;
        }

        let op_json: Vec<Value> = opks
            .iter()
            .map(|k| {
                json!({
                    "id": k.key_id,
                    "key": B64.encode(k.key_pair.public_key),
                })
            })
            .collect();
        let data = json!({
            "delSS": 1,
            "key": {
                "deviceId": ZASLOP_E2EE_DEVICE_ID,
                "preKey": {
                    "iKey": {
                        "id": reg_id,
                        "key": B64.encode(ik.public_key),
                    },
                    "signature": B64.encode(spk.signature),
                    "spKey": {
                        "id": spk.key_id,
                        "key": B64.encode(spk.key_pair.public_key),
                    }
                },
                "opKeys": op_json,
            }
        });
        let _ = socket::send_e2ee_request_and_wait(
            CMD_E2EE_SUBMIT_BUNDLE,
            0,
            data,
            WS_E2EE_RPC_TIMEOUT_MS,
        )
        .await
        .map_err(|e| anyhow!("{e}"))?;
        Ok(())
    }

    /// Fetch own subdevices (MOBILE = 0, PC = 2) and send `INIT_SESSION` (`543`).
    async fn init_own_subdevices(&self, uin: &str) -> Result<()> {
        let bundles = fetch_prekey_bundles(uin, -1, false).await?;
        let sub_devices: Vec<u8> = bundles
            .iter()
            .filter(|b| b.device_id != ZASLOP_E2EE_DEVICE_ID)
            .map(|b| b.device_id)
            .collect();
        let mut init_entries = Vec::new();
        let now_ts = crate::login::unix_now();

        for bundle in &bundles {
            if bundle.device_id == ZASLOP_E2EE_DEVICE_ID {
                continue;
            }
            if let Ok(cipher) = self.build_and_encrypt_init(uin, bundle, &sub_devices, now_ts) {
                init_entries.push(json!({
                    "deviceId": bundle.device_id,
                    "data": cipher,
                }));
            }
        }
        if let Ok(mut g) = self.inner.lock() {
            g.my_subdevices = sub_devices;
        }
        if !init_entries.is_empty() {
            let body = json!({
                "type": 1,
                "uidTo": uin,
                "data": init_entries,
            });
            let _ = socket::send_e2ee_request(CMD_E2EE_INIT_SESSION, 0, body);
        }
        Ok(())
    }

    fn build_and_encrypt_init(
        &self,
        peer_uid: &str,
        bundle: &PreKeyBundle,
        my_subdevices: &[u8],
        now_ts: i64,
    ) -> Result<String> {
        let g = self.inner.lock().map_err(|_| anyhow!("E2EE lock poisoned"))?;
        let store = g.store.as_ref().ok_or_else(|| anyhow!("E2EE store not open"))?;
        let identity = store
            .load_identity()?
            .ok_or_else(|| anyhow!("E2EE identity missing"))?;
        let addr = Self::address(peer_uid, bundle.device_id);
        let mut record = store.load_session(&addr)?.unwrap_or_default();
        init_session_alice(&mut record, &identity.key_pair, identity.registration_id, bundle, now_ts)?;
        let payload = json!({ "subDevice": my_subdevices }).to_string();
        let enc = encrypt_message(&mut record, &identity.key_pair, payload.as_bytes())?;
        store.save_session(&addr, &record, now_ts)?;
        Ok(enc.to_wire_base64())
    }

    /// Fetch paginated E2EE peer list via WS `563` (`GET_LIST_USER_E2EE`).
    async fn sync_e2ee_peer_list(&self, uin: &str, just_registered: bool) -> Result<()> {
        let mut last_id: Option<Value> = None;
        let mut first = true;
        let mut uids = HashSet::new();
        let mut wait_uids = Vec::new();
        let mut pending_uids = Vec::new();
        let now_ts = crate::login::unix_now();

        for _ in 0..10 {
            let req = if first {
                json!({ "reqIid": 1, "first": true })
            } else {
                json!({ "reqIid": 1, "first": false, "lastId": last_id })
            };
            let resp = socket::send_e2ee_request_and_wait(
                CMD_E2EE_GET_LIST_USER,
                0,
                req,
                WS_E2EE_RPC_TIMEOUT_MS,
            )
            .await
            .map_err(|e| anyhow!("{e}"))?;
            let node = resp.get("data").unwrap_or(&resp);
            if let Some(arr) = node.get("uids").and_then(Value::as_array) {
                for v in arr {
                    if let Some(s) = value_to_id_str(v) {
                        uids.insert(s);
                    }
                }
            }
            if let Some(arr) = node.get("threads").and_then(Value::as_array) {
                for item in arr {
                    if let Some(s) = item.get("uid").and_then(value_to_id_str) {
                        uids.insert(s);
                    }
                }
            }
            if let Some(arr) = node.get("waitUids").and_then(Value::as_array) {
                for v in arr {
                    if let Some(s) = value_to_id_str(v) {
                        wait_uids.push(s);
                    }
                }
            }
            if let Some(arr) = node.get("pendingUids").and_then(Value::as_array) {
                for item in arr {
                    if let (Some(uid), Some(dev)) = (
                        item.get("uid").and_then(value_to_id_str),
                        item.get("deviceId").and_then(Value::as_u64),
                    ) {
                        let ts = item.get("ts").and_then(Value::as_i64).unwrap_or(now_ts);
                        pending_uids.push((uid, dev as u8, ts));
                    }
                }
            }
            let has_more = node
                .get("hasMore")
                .is_some_and(|v| v.as_bool() == Some(true) || v.as_i64() == Some(1));
            if !has_more {
                break;
            }
            last_id = node.get("lastId").cloned();
            first = false;
        }

        if let Ok(g) = self.inner.lock() {
            if let Some(store) = g.store.as_ref() {
                for uid in &uids {
                    let existing = store
                        .load_peer(uid)
                        .ok()
                        .flatten()
                        .map(|p| p.devices)
                        .unwrap_or_default();
                    let _ = store.upsert_peer(uid, true, &existing, just_registered, now_ts);
                }
            }
        }

        let reg_id = self
            .load_identity_snapshot(uin)
            .map(|id| id.registration_id)
            .unwrap_or(0);
        for (uid, dev, ts) in pending_uids {
            let body = json!({
                "type": 2,
                "uidTo": uid,
                "data": [{ "deviceId": dev, "ts": ts, "iid": reg_id }],
            });
            let _ = socket::send_e2ee_request(CMD_E2EE_ACK_INIT_SESSION, 0, body);
        }

        if just_registered {
            let delete_targets: Vec<String> = uids
                .iter()
                .filter(|u| u.as_str() != uin)
                .cloned()
                .collect();
            for chunk in delete_targets.chunks(40) {
                let _ = socket::send_e2ee_request(
                    CMD_E2EE_DELETE_KEY,
                    0,
                    json!({ "keyId": reg_id, "uids": chunk, "ts": now_ts }),
                );
            }
        }

        let mut seen_wait = HashSet::new();
        for wait_uid in wait_uids {
            if wait_uid == uin || !seen_wait.insert(wait_uid.clone()) {
                continue;
            }
            let _ = self.ensure_peer_sessions(uin, &wait_uid).await;
        }
        Ok(())
    }

    /// Check if `peer_uid` is marked as E2EE-enabled in this account's store.
    pub fn is_peer_e2ee_enabled(&self, peer_uid: &str) -> bool {
        let Ok(g) = self.inner.lock() else {
            return false;
        };
        g.store
            .as_ref()
            .is_some_and(|s| s.is_peer_enabled(peer_uid))
    }

    /// Process an inbound E2EE session/ACK WebSocket event (`516`/`517`/`518`/`519`/`543`..`581`).
    pub async fn handle_session_event(&self, self_uin: &str, cmd: u16, payload: &Value) {
        let data_node = payload.get("data").unwrap_or(payload);
        if matches!(cmd, CMD_E2EE_OFFLINE_ACK_1_1 | CMD_E2EE_OFFLINE_ACK_GROUP) {
            if let Some(delivereds) = data_node.get("delivereds").and_then(Value::as_array) {
                let delete_cmd = if cmd == CMD_E2EE_OFFLINE_ACK_GROUP {
                    CMD_E2EE_DELETE_QUEUE_ACK_GROUP
                } else {
                    CMD_E2EE_DELETE_QUEUE_ACK_1_1
                };
                for chunk in delivereds.chunks(ACK_DELETE_CHUNK_SIZE) {
                    let _ = socket::send_e2ee_request(
                        delete_cmd,
                        0,
                        json!({ "delivereds": chunk }),
                    );
                }
            }
            return;
        }

        let Some(entries) = data_node.get("eesession").and_then(Value::as_array) else {
            return;
        };
        let mut acks = Vec::new();
        let now_ts = crate::login::unix_now();

        for entry in entries {
            let entry_cmd = entry
                .get("cmd")
                .and_then(Value::as_u64)
                .map(|c| c as u16)
                .unwrap_or(cmd);
            let msg_id = entry
                .get("msgId")
                .and_then(value_to_id_str)
                .unwrap_or_default();
            let Some(sd) = entry.get("sessionData") else {
                continue;
            };
            let uid_from = sd
                .get("uidFrom")
                .and_then(value_to_id_str)
                .unwrap_or_default();
            let device_id = sd
                .get("deviceId")
                .and_then(Value::as_u64)
                .unwrap_or(u64::from(DEVICE_ID_PC)) as u8;
            let ts = sd
                .get("ts")
                .or_else(|| sd.get("reqServerTs"))
                .and_then(Value::as_i64)
                .unwrap_or(now_ts);

            match entry_cmd {
                CMD_E2EE_INIT_SESSION | CMD_E2EE_DONE_PROCESS_SESSION => {
                    if let Some(cipher) = sd.get("data").and_then(Value::as_str) {
                        let peer_uid = if uid_from == "0" || uid_from.is_empty() {
                            self_uin
                        } else {
                            uid_from.as_str()
                        };
                        match self.decrypt_cipher_for_peer(peer_uid, device_id, cipher, now_ts) {
                            Ok(_) => {
                                let ack_cipher = self.encrypt_subdevices_ack(peer_uid, device_id, now_ts);
                                if let Ok(c) = ack_cipher {
                                    let _ = socket::send_e2ee_request(
                                        CMD_E2EE_ACK_INIT_SESSION,
                                        0,
                                        json!({
                                            "type": 1,
                                            "uidTo": peer_uid,
                                            "data": [{ "deviceId": device_id, "ts": ts, "data": c }],
                                        }),
                                    );
                                }
                            }
                            Err(_) => {
                                let reg_id = self
                                    .load_identity_snapshot(self_uin)
                                    .map(|id| id.registration_id)
                                    .unwrap_or(0);
                                let _ = socket::send_e2ee_request(
                                    CMD_E2EE_ACK_INIT_SESSION,
                                    0,
                                    json!({
                                        "type": 2,
                                        "uidTo": peer_uid,
                                        "data": [{ "deviceId": device_id, "ts": ts, "iid": reg_id }],
                                    }),
                                );
                            }
                        }
                    }
                }
                CMD_E2EE_ACK_INIT_SESSION => {
                    if sd.get("type").and_then(Value::as_i64) == Some(1) {
                        if let Some(cipher) = sd.get("data").and_then(Value::as_str) {
                            let peer_uid = if uid_from == "0" || uid_from.is_empty() {
                                self_uin
                            } else {
                                uid_from.as_str()
                            };
                            let _ = self.decrypt_cipher_for_peer(peer_uid, device_id, cipher, now_ts);
                            if let Ok(g) = self.inner.lock() {
                                if let Some(store) = g.store.as_ref() {
                                    let _ = store.upsert_peer(peer_uid, true, &[device_id], false, now_ts);
                                }
                            }
                        }
                    }
                }
                CMD_E2EE_REQUEST_PREKEYS => {
                    if let Err(e) = self.replenish_one_time_prekeys(self_uin).await {
                        crate::logger::log_sync(&format!("E2EE replenish prekeys failed: {e}"));
                    }
                }
                CMD_E2EE_NOTIFY_DELETE_KEY => {
                    if !uid_from.is_empty() {
                        if let Ok(g) = self.inner.lock() {
                            if let Some(store) = g.store.as_ref() {
                                let _ = store.mark_peer_stale(&uid_from, now_ts);
                            }
                        }
                    }
                }
                CMD_E2EE_DISABLE => {
                    let target = sd
                        .get("threadId")
                        .and_then(value_to_id_str)
                        .unwrap_or_else(|| uid_from.clone());
                    if !target.is_empty() {
                        if let Ok(g) = self.inner.lock() {
                            if let Some(store) = g.store.as_ref() {
                                let _ = store.upsert_peer(&target, false, &[], false, now_ts);
                            }
                        }
                    }
                }
                CMD_E2EE_ENABLE => {
                    let target = sd
                        .get("data")
                        .and_then(value_to_id_str)
                        .unwrap_or_else(|| uid_from.clone());
                    if !target.is_empty() {
                        if let Ok(g) = self.inner.lock() {
                            if let Some(store) = g.store.as_ref() {
                                let _ = store.upsert_peer(&target, true, &[], false, now_ts);
                            }
                        }
                    }
                }
                _ => {}
            }

            if !msg_id.is_empty() {
                acks.push(json!({
                    "gid": msg_id,
                    "cmd": entry_cmd,
                    "subCmd": 0,
                    "sid": uid_from,
                    "deviceId": device_id,
                }));
            }
        }

        if !acks.is_empty() {
            let _ = socket::send_e2ee_request(
                CMD_E2EE_DONE_PROCESS_SESSION,
                0,
                json!({ "queueName": "", "info": acks }),
            );
        }
    }

    async fn replenish_one_time_prekeys(&self, uin: &str) -> Result<()> {
        let now_ts = crate::login::unix_now();
        let (reg_id, opks) = {
            let g = self.inner.lock().map_err(|_| anyhow!("E2EE lock poisoned"))?;
            let store = g.store.as_ref().ok_or_else(|| anyhow!("E2EE store not open"))?;
            let id = store
                .load_identity()?
                .ok_or_else(|| anyhow!("E2EE identity missing"))?;
            let start = id.registration_id.wrapping_add(2).wrapping_add(id.current_op_id).wrapping_add(1);
            let opks = generate_prekeys(start, DEFAULT_PREKEY_BATCH)?;
            store.save_prekeys(&opks, now_ts)?;
            store.set_current_op_id(id.current_op_id.wrapping_add(DEFAULT_PREKEY_BATCH))?;
            (id.registration_id, opks)
        };
        let op_json: Vec<Value> = opks
            .iter()
            .map(|k| json!({ "id": k.key_id, "key": B64.encode(k.key_pair.public_key) }))
            .collect();
        let _ = socket::send_e2ee_request(
            CMD_E2EE_SUBMIT_PREKEYS,
            0,
            json!({
                "deviceId": ZASLOP_E2EE_DEVICE_ID,
                "id": reg_id,
                "opKeys": op_json,
            }),
        );
        let _ = uin;
        Ok(())
    }

    fn encrypt_subdevices_ack(&self, peer_uid: &str, device_id: u8, now_ts: i64) -> Result<String> {
        let g = self.inner.lock().map_err(|_| anyhow!("E2EE lock poisoned"))?;
        let store = g.store.as_ref().ok_or_else(|| anyhow!("E2EE store not open"))?;
        let identity = store
            .load_identity()?
            .ok_or_else(|| anyhow!("E2EE identity missing"))?;
        let addr = Self::address(peer_uid, device_id);
        let mut record = store
            .load_session(&addr)?
            .ok_or_else(|| anyhow!("no session for ACK"))?;
        let payload = json!({ "subDevice": g.my_subdevices }).to_string();
        let enc = encrypt_message(&mut record, &identity.key_pair, payload.as_bytes())?;
        store.save_session(&addr, &record, now_ts)?;
        Ok(enc.to_wire_base64())
    }

    /// Decrypt one base64 Signal ciphertext from `(peer_uid, device_id)`.
    pub fn decrypt_cipher_for_peer(
        &self,
        peer_uid: &str,
        device_id: u8,
        cipher_b64: &str,
        now_ts: i64,
    ) -> Result<Vec<u8>> {
        let (msg_type, body) = split_type_and_msg(cipher_b64)?;
        let g = self.inner.lock().map_err(|_| anyhow!("E2EE lock poisoned"))?;
        let store = g.store.as_ref().ok_or_else(|| anyhow!("E2EE store not open"))?;
        let identity = store
            .load_identity()?
            .ok_or_else(|| anyhow!("E2EE identity missing"))?;
        let addr = Self::address(peer_uid, device_id);
        let mut record = store.load_session(&addr)?.unwrap_or_default();

        let (plaintext, consumed_opk) = if msg_type == SIGNAL_TYPE_PREKEY {
            e2ee::decrypt_prekey_whisper_message(
                &mut record,
                &identity.key_pair,
                identity.registration_id,
                &body,
                |id| store.load_signed_prekey(id).ok().flatten().map(|s| s.key_pair),
                |id| store.load_prekey(id).ok().flatten().map(|p| p.key_pair),
                now_ts,
            )?
        } else {
            let pt = e2ee::decrypt_whisper_message(&mut record, &identity.key_pair, &body, now_ts)?;
            (pt, None)
        };
        store.save_session(&addr, &record, now_ts)?;
        if let Some(opk_id) = consumed_opk {
            let _ = store.remove_prekey(opk_id);
        }
        Ok(plaintext)
    }

    /// Decrypt all E2EE `msgs[]` entries inside an inbound WebSocket message payload.
    pub fn decrypt_ws_payload(&self, self_uin: &str, _cmd: u16, payload: &Value) -> Value {
        let mut out = payload.clone();
        let now_ts = crate::login::unix_now();
        let decrypt_array = |arr: &mut Vec<Value>| {
            let mut next = Vec::with_capacity(arr.len());
            for item in arr.drain(..) {
                if !is_e2ee_wire_message(&item) {
                    next.push(item);
                    continue;
                }
                if is_own_device_echo(&item) {
                    continue;
                }
                let uid_from = item.get("uidFrom").and_then(Value::as_str).unwrap_or("");
                let peer_uid = if uid_from == "0" || uid_from.is_empty() {
                    self_uin
                } else {
                    uid_from
                };
                let device_id = item
                    .pointer("/paramsExt/platformType")
                    .and_then(Value::as_u64)
                    .unwrap_or(0) as u8;
                match decrypt_e2ee_wire_message(&item, |c| {
                    self.decrypt_cipher_for_peer(peer_uid, device_id, c, now_ts)
                }) {
                    Ok(dec) => next.push(dec),
                    Err(e) => {
                        crate::logger::log_sync(&format!(
                            "E2EE decrypt failed for dev={device_id}: {e}"
                        ));
                        next.push(mark_undecryptable_wire_message(&item));
                    }
                }
            }
            *arr = next;
        };

        if let Some(msgs) = out
            .pointer_mut("/data/msgs")
            .and_then(Value::as_array_mut)
        {
            decrypt_array(msgs);
        } else if let Some(msgs) = out.get_mut("msgs").and_then(Value::as_array_mut) {
            decrypt_array(msgs);
        }

        let sanitize_group_array = |arr: &mut Vec<Value>| {
            for item in arr.iter_mut() {
                if is_e2ee_wire_message(item) {
                    *item = mark_undecryptable_wire_message(item);
                }
            }
        };
        if let Some(gmsgs) = out
            .pointer_mut("/data/groupMsgs")
            .and_then(Value::as_array_mut)
        {
            sanitize_group_array(gmsgs);
        } else if let Some(gmsgs) = out.get_mut("groupMsgs").and_then(Value::as_array_mut) {
            sanitize_group_array(gmsgs);
        }
        out
    }

    /// Ensure at least one non-stale Signal session exists for `peer_uid`.
    /// Fetches prekey bundles via WS `541` and sends `INIT_SESSION` (`543`) when needed.
    pub async fn ensure_peer_sessions(&self, self_uin: &str, peer_uid: &str) -> Result<()> {
        if peer_uid.is_empty() || peer_uid == self_uin {
            return Ok(());
        }
        let (has_fresh_session, my_subdevices) = {
            let g = self.inner.lock().map_err(|_| anyhow!("E2EE lock poisoned"))?;
            let store = g.store.as_ref().ok_or_else(|| anyhow!("E2EE store not open"))?;
            let peer = store.load_peer(peer_uid)?;
            let is_stale = peer.as_ref().is_some_and(|p| p.stale);
            let devs = peer
                .map(|p| p.devices)
                .filter(|d| !d.is_empty())
                .unwrap_or_else(|| vec![0, DEVICE_ID_PC]);
            let has_session = !is_stale
                && devs.iter().any(|dev| {
                    store
                        .load_session(&Self::address(peer_uid, *dev))
                        .ok()
                        .flatten()
                        .is_some()
                });
            (has_session, g.my_subdevices.clone())
        };
        if has_fresh_session {
            return Ok(());
        }

        let bundles = fetch_prekey_bundles(peer_uid, -1, false).await?;
        let now_ts = crate::login::unix_now();
        let mut init_entries = Vec::new();
        let mut peer_devices = Vec::new();
        for bundle in &bundles {
            peer_devices.push(bundle.device_id);
            if let Ok(cipher) = self.build_and_encrypt_init(peer_uid, bundle, &my_subdevices, now_ts)
            {
                init_entries.push(json!({
                    "deviceId": bundle.device_id,
                    "data": cipher,
                }));
            }
        }
        if !peer_devices.is_empty() {
            if let Ok(g) = self.inner.lock() {
                if let Some(store) = g.store.as_ref() {
                    let _ = store.upsert_peer(peer_uid, true, &peer_devices, false, now_ts);
                }
            }
        }
        if !init_entries.is_empty() {
            let body = json!({
                "type": 1,
                "uidTo": peer_uid,
                "data": init_entries,
            });
            let _ = socket::send_e2ee_request(CMD_E2EE_INIT_SESSION, 0, body);
        }
        Ok(())
    }

    /// Encrypt a 1:1 text message (plus optional `textProperties`) for peer devices and own subdevices.
    pub fn encrypt_1_1_text_entries(
        &self,
        self_uin: &str,
        peer_uid: &str,
        text: &str,
        text_props: Option<&str>,
        now_ts: i64,
    ) -> Result<Vec<OutboundE2eeTextEntry>> {
        let g = self.inner.lock().map_err(|_| anyhow!("E2EE lock poisoned"))?;
        let store = g.store.as_ref().ok_or_else(|| anyhow!("E2EE store not open"))?;
        let identity = store
            .load_identity()?
            .ok_or_else(|| anyhow!("E2EE identity missing"))?;
        let devices = store
            .load_peer(peer_uid)?
            .map(|p| p.devices)
            .filter(|d| !d.is_empty())
            .unwrap_or_else(|| vec![0, DEVICE_ID_PC]);
        let mut results = Vec::new();
        for dev in devices {
            let addr = Self::address(peer_uid, dev);
            if let Some(mut record) = store.load_session(&addr)? {
                let enc_msg = encrypt_message(&mut record, &identity.key_pair, text.as_bytes())?;
                let enc_props = match text_props.filter(|s| !s.is_empty()) {
                    Some(tp) => Some(
                        encrypt_message(&mut record, &identity.key_pair, tp.as_bytes())?
                            .to_wire_base64(),
                    ),
                    None => None,
                };
                store.save_session(&addr, &record, now_ts)?;
                results.push(OutboundE2eeTextEntry {
                    to_uid: peer_uid.to_string(),
                    device_id: dev,
                    message_cipher: enc_msg.to_wire_base64(),
                    text_props_cipher: enc_props,
                    sender_iid: identity.registration_id,
                    remote_iid: enc_msg.registration_id,
                });
            }
        }
        if results.is_empty() {
            return Err(anyhow!("no E2EE sessions available for peer"));
        }
        if !self_uin.is_empty() && self_uin != peer_uid {
            for dev in &g.my_subdevices {
                if *dev == ZASLOP_E2EE_DEVICE_ID {
                    continue;
                }
                let addr = Self::address(self_uin, *dev);
                if let Some(mut record) = store.load_session(&addr)? {
                    let enc_msg =
                        encrypt_message(&mut record, &identity.key_pair, text.as_bytes())?;
                    let enc_props = match text_props.filter(|s| !s.is_empty()) {
                        Some(tp) => Some(
                            encrypt_message(&mut record, &identity.key_pair, tp.as_bytes())?
                                .to_wire_base64(),
                        ),
                        None => None,
                    };
                    store.save_session(&addr, &record, now_ts)?;
                    results.push(OutboundE2eeTextEntry {
                        to_uid: self_uin.to_string(),
                        device_id: *dev,
                        message_cipher: enc_msg.to_wire_base64(),
                        text_props_cipher: enc_props,
                        sender_iid: identity.registration_id,
                        remote_iid: enc_msg.registration_id,
                    });
                }
            }
        }
        Ok(results)
    }

    /// Encrypt a 1:1 sticker message (`id`, `catId`, `type` as 4-byte LE) for peer devices and own subdevices.
    pub fn encrypt_1_1_sticker_entries(
        &self,
        self_uin: &str,
        peer_uid: &str,
        sticker_id: u32,
        cate_id: u32,
        sticker_type: u32,
        now_ts: i64,
    ) -> Result<Vec<OutboundE2eeStickerEntry>> {
        let g = self.inner.lock().map_err(|_| anyhow!("E2EE lock poisoned"))?;
        let store = g.store.as_ref().ok_or_else(|| anyhow!("E2EE store not open"))?;
        let identity = store
            .load_identity()?
            .ok_or_else(|| anyhow!("E2EE identity missing"))?;
        let devices = store
            .load_peer(peer_uid)?
            .map(|p| p.devices)
            .filter(|d| !d.is_empty())
            .unwrap_or_else(|| vec![0, DEVICE_ID_PC]);
        let mut results = Vec::new();
        for dev in devices {
            let addr = Self::address(peer_uid, dev);
            if let Some(mut record) = store.load_session(&addr)? {
                let id_c = encrypt_message(
                    &mut record,
                    &identity.key_pair,
                    &e2ee::encode_le_u32(sticker_id),
                )?;
                let cat_c = encrypt_message(
                    &mut record,
                    &identity.key_pair,
                    &e2ee::encode_le_u32(cate_id),
                )?;
                let type_c = encrypt_message(
                    &mut record,
                    &identity.key_pair,
                    &e2ee::encode_le_u32(sticker_type),
                )?;
                store.save_session(&addr, &record, now_ts)?;
                results.push(OutboundE2eeStickerEntry {
                    to_uid: peer_uid.to_string(),
                    device_id: dev,
                    sticker_id_cipher: id_c.to_wire_base64(),
                    cate_id_cipher: cat_c.to_wire_base64(),
                    type_cipher: type_c.to_wire_base64(),
                    sender_iid: identity.registration_id,
                    remote_iid: id_c.registration_id,
                });
            }
        }
        if results.is_empty() {
            return Err(anyhow!("no E2EE sessions available for peer"));
        }
        if !self_uin.is_empty() && self_uin != peer_uid {
            for dev in &g.my_subdevices {
                if *dev == ZASLOP_E2EE_DEVICE_ID {
                    continue;
                }
                let addr = Self::address(self_uin, *dev);
                if let Some(mut record) = store.load_session(&addr)? {
                    let id_c = encrypt_message(
                        &mut record,
                        &identity.key_pair,
                        &e2ee::encode_le_u32(sticker_id),
                    )?;
                    let cat_c = encrypt_message(
                        &mut record,
                        &identity.key_pair,
                        &e2ee::encode_le_u32(cate_id),
                    )?;
                    let type_c = encrypt_message(
                        &mut record,
                        &identity.key_pair,
                        &e2ee::encode_le_u32(sticker_type),
                    )?;
                    store.save_session(&addr, &record, now_ts)?;
                    results.push(OutboundE2eeStickerEntry {
                        to_uid: self_uin.to_string(),
                        device_id: *dev,
                        sticker_id_cipher: id_c.to_wire_base64(),
                        cate_id_cipher: cat_c.to_wire_base64(),
                        type_cipher: type_c.to_wire_base64(),
                        sender_iid: identity.registration_id,
                        remote_iid: id_c.registration_id,
                    });
                }
            }
        }
        Ok(results)
    }

    /// Expose direct identity + store injection for offline tests.
    pub fn set_in_memory_store_for_test(&self, uin: &str, store: E2eeStore) {
        if let Ok(mut g) = self.inner.lock() {
            g.active_uin = uin.to_string();
            g.store = Some(store);
            g.ready = true;
            g.init_in_flight = false;
        }
    }
}

fn value_to_id_str(v: &Value) -> Option<String> {
    match v {
        Value::String(s) if !s.trim().is_empty() => Some(s.trim().to_string()),
        Value::Number(n) => Some(n.to_string()),
        _ => None,
    }
}

async fn fetch_server_key_id() -> Result<Option<u32>> {
    let resp = match socket::send_e2ee_request_and_wait(
        CMD_E2EE_GET_KEY_ID,
        0,
        json!({ "platformType": ZASLOP_E2EE_DEVICE_ID }),
        WS_E2EE_RPC_TIMEOUT_MS,
    )
    .await
    {
        Ok(r) => r,
        Err(socket::WsSyncAckError::ServerError { error_code: -1, .. }) => return Ok(None),
        Err(e) => return Err(anyhow!("{e}")),
    };
    let node = resp.get("data").unwrap_or(&resp);
    if node.get("err").and_then(Value::as_i64) == Some(-1) {
        return Ok(None);
    }
    Ok(node.get("keyId").and_then(Value::as_u64).map(|v| v as u32))
}

async fn fetch_prekey_bundles(
    uid: &str,
    device_id: i64,
    is_reinit: bool,
) -> Result<Vec<PreKeyBundle>> {
    let resp = socket::send_e2ee_request_and_wait(
        CMD_E2EE_GET_BUNDLE,
        0,
        json!({
            "uids": [{ "uid": uid, "deviceId": device_id }],
            "isReInit": i32::from(is_reinit),
            "msgInfoNoti": 0,
            "isAutoUpgrade": 0,
        }),
        WS_E2EE_RPC_TIMEOUT_MS,
    )
    .await
    .map_err(|e| anyhow!("{e}"))?;
    let node = resp.get("data").unwrap_or(&resp);
    let Some(keys_arr) = node.get("keys").and_then(Value::as_array) else {
        return Ok(Vec::new());
    };
    let mut out = Vec::new();
    for user_entry in keys_arr {
        if user_entry.get("uid").and_then(value_to_id_str).as_deref() != Some(uid) {
            continue;
        }
        let Some(dev_keys) = user_entry.get("keys").and_then(Value::as_array) else {
            continue;
        };
        for dk in dev_keys {
            let Some(dev_id) = dk.get("deviceId").and_then(Value::as_u64) else {
                continue;
            };
            let Some(ik_obj) = dk.pointer("/preKey/iKey") else {
                continue;
            };
            let Some(spk_obj) = dk.pointer("/preKey/spKey") else {
                continue;
            };
            let Some(ik_b64) = ik_obj.get("key").and_then(Value::as_str) else {
                continue;
            };
            let Some(spk_b64) = spk_obj.get("key").and_then(Value::as_str) else {
                continue;
            };
            let Some(sig_b64) = dk.pointer("/preKey/signature").and_then(Value::as_str) else {
                continue;
            };
            let (Ok(identity_key), Ok(signed_pre_key_public), Ok(signed_pre_key_signature)) = (
                B64.decode(ik_b64),
                B64.decode(spk_b64),
                B64.decode(sig_b64),
            ) else {
                continue;
            };
            let reg_id = ik_obj.get("id").and_then(Value::as_u64).unwrap_or(0) as u32;
            let spk_id = spk_obj.get("id").and_then(Value::as_u64).unwrap_or(0) as u32;
            let (pre_key_id, pre_key_public) = dk
                .get("opKeys")
                .and_then(Value::as_array)
                .and_then(|arr| arr.first())
                .and_then(|op| {
                    let id = op.get("id").and_then(Value::as_u64)? as u32;
                    let pk = B64.decode(op.get("key").and_then(Value::as_str)?).ok()?;
                    Some((Some(id), Some(pk)))
                })
                .unwrap_or((None, None));
            out.push(PreKeyBundle {
                registration_id: reg_id,
                device_id: dev_id as u8,
                pre_key_id,
                pre_key_public,
                signed_pre_key_id: spk_id,
                signed_pre_key_public,
                signed_pre_key_signature,
                identity_key,
            });
        }
    }
    Ok(out)
}
