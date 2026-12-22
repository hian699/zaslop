//! Offline regression tests for Zalo Signal v3 E2EE crypto, wire decryption,
//! media decryption, SQLite persistence, and WebSocket routing/ordering.

use aes::cipher::{BlockEncrypt, KeyInit};
use aes::Aes256;
use aes_gcm::aead::AeadInPlace;
use aes_gcm::{Aes256Gcm, Nonce};
use base64::{engine::general_purpose::STANDARD as B64, Engine as _};
use serde_json::{json, Value};
use zalo_rust::chat::parse_chat_message;
use zalo_rust::e2ee::{
    curve25519_sign, decode_le_u32, decrypt_e2ee_media_bytes, decrypt_e2ee_wire_message,
    decrypt_prekey_whisper_message, decrypt_whisper_message, encode_le_u32, encrypt_message,
    generate_identity_key_pair, generate_prekeys, generate_signed_prekey, init_session_alice,
    is_e2ee_wire_message, is_own_device_echo, looks_like_signal_ciphertext,
    mark_undecryptable_wire_message, parse_e2ee_media_url, signal_hkdf, split_type_and_msg,
    strip_e2ee_media_url, update_e2esession_key, PreKeyBundle, SessionRecord, SignalKeyPair,
    DEVICE_ID_MOBILE, DEVICE_ID_PC, DEVICE_ID_WEB, E2EE_UNDECRYPTABLE_STICKER,
    E2EE_UNDECRYPTABLE_TEXT, MEDIA_CTR_BLOCK_SIZE, SIGNAL_TYPE_PREKEY, SIGNAL_TYPE_WHISPER,
};
use zalo_rust::e2ee_manager::{decide_need_register, E2eeManager};
use zalo_rust::e2ee_store::{E2eeStore, StoredIdentity};
use zalo_rust::socket::{
    payload_has_more, queues_from_auth_for_test, WsEvent, CMD_CTRL_PULL_CTRL,
    CMD_E2EE_ACK_INIT_SESSION, CMD_E2EE_DISABLE, CMD_E2EE_ENABLE, CMD_E2EE_INIT_SESSION,
    CMD_E2EE_NOTIFY_DELETE_KEY, CMD_E2EE_OFFLINE_ACK_1_1, CMD_E2EE_OFFLINE_ACK_GROUP,
    CMD_E2EE_PUSH_MISS, CMD_E2EE_RECEIVE_GROUP, CMD_E2EE_RECEIVE_ONEONE, CMD_E2EE_REQUEST_PREKEYS,
    CMD_E2EE_SESSION_OFFLINE_PC, CMD_E2EE_SESSION_OFFLINE_WEB, CMD_PULL_MSG_1_1, CMD_PULL_MSG_513,
    CMD_PULL_MSG_514, CMD_PULL_MSG_515, CMD_PULL_MSG_713, CMD_PULL_MSG_715, CMD_PUSH_MSG_1_1,
};
use zalo_rust::sync_v2_crypto::curve25519_verify;

#[test]
fn xeddsa_sign_verify_round_trip_and_tamper_rejection() {
    let det_ik = generate_identity_key_pair("123456789", DEVICE_ID_WEB);
    let msg = b"zalo-signed-prekey-payload";
    let sig = curve25519_sign(&det_ik.private_key, msg).expect("sign deterministic ik");
    curve25519_verify(&det_ik.public_key, msg, &sig).expect("verify deterministic ik");

    let mut bad_msg = msg.to_vec();
    bad_msg[0] ^= 0x01;
    assert!(curve25519_verify(&det_ik.public_key, &bad_msg, &sig).is_err());

    let mut bad_sig = sig;
    bad_sig[10] ^= 0x80;
    assert!(curve25519_verify(&det_ik.public_key, msg, &bad_sig).is_err());

    for idx in 0..50u8 {
        let kp = SignalKeyPair::generate().expect("generate random kp");
        let payload = [idx; 33];
        let s = curve25519_sign(&kp.private_key, &payload).expect("sign");
        curve25519_verify(&kp.public_key, &payload, &s).expect("verify random kp");
    }
}

#[test]
fn signal_v3_x3dh_and_double_ratchet_round_trip_with_zalo_hkdf() {
    let alice_ik = SignalKeyPair::generate().expect("alice ik");
    let bob_ik = SignalKeyPair::generate().expect("bob ik");
    let bob_spk = generate_signed_prekey(&bob_ik, 2001).expect("bob spk");
    let bob_opks = generate_prekeys(2003, 2).expect("bob opks");

    let bundle_with_opk = PreKeyBundle {
        registration_id: 2000,
        device_id: DEVICE_ID_WEB,
        pre_key_id: Some(bob_opks[0].key_id),
        pre_key_public: Some(bob_opks[0].key_pair.public_key.to_vec()),
        signed_pre_key_id: bob_spk.key_id,
        signed_pre_key_public: bob_spk.key_pair.public_key.to_vec(),
        signed_pre_key_signature: bob_spk.signature.to_vec(),
        identity_key: bob_ik.public_key.to_vec(),
    };

    let mut alice_rec = SessionRecord::default();
    let mut bob_rec = SessionRecord::default();
    init_session_alice(&mut alice_rec, &alice_ik, 1000, &bundle_with_opk, 100)
        .expect("alice init");

    let m1 = encrypt_message(&mut alice_rec, &alice_ik, b"Xin chao Bob").expect("enc m1");
    assert_eq!(m1.msg_type, SIGNAL_TYPE_PREKEY);
    let m1_wire = m1.to_wire_base64();
    assert!(looks_like_signal_ciphertext(&m1_wire));

    let m2 = encrypt_message(&mut alice_rec, &alice_ik, b"Tin thu hai").expect("enc m2");
    let m3 = encrypt_message(&mut alice_rec, &alice_ik, b"Tin thu ba").expect("enc m3");

    // Decrypt m3 out-of-order first, consuming the one-time prekey.
    let (m3_type, m3_body) = split_type_and_msg(&m3.to_wire_base64()).expect("split m3");
    assert_eq!(m3_type, SIGNAL_TYPE_PREKEY);
    let (pt3, consumed) = decrypt_prekey_whisper_message(
        &mut bob_rec,
        &bob_ik,
        2000,
        &m3_body,
        |id| (id == bob_spk.key_id).then(|| bob_spk.key_pair.clone()),
        |id| {
            bob_opks
                .iter()
                .find(|k| k.key_id == id)
                .map(|k| k.key_pair.clone())
        },
        101,
    )
    .expect("bob decrypt m3");
    assert_eq!(pt3, b"Tin thu ba");
    assert_eq!(consumed, Some(bob_opks[0].key_id));

    // Decrypt earlier m1 (skipped key) and ensure duplicate prekey is not re-consumed.
    let (_, m1_body) = split_type_and_msg(&m1_wire).expect("split m1");
    let (pt1, consumed1) = decrypt_prekey_whisper_message(
        &mut bob_rec,
        &bob_ik,
        2000,
        &m1_body,
        |id| (id == bob_spk.key_id).then(|| bob_spk.key_pair.clone()),
        |_| None,
        102,
    )
    .expect("bob decrypt m1");
    assert_eq!(pt1, b"Xin chao Bob");
    assert_eq!(consumed1, None);

    // Duplicate m1 must be rejected (message key already consumed).
    assert!(decrypt_prekey_whisper_message(
        &mut bob_rec,
        &bob_ik,
        2000,
        &m1_body,
        |id| (id == bob_spk.key_id).then(|| bob_spk.key_pair.clone()),
        |_| None,
        103,
    )
    .is_err());

    // Tampered MAC on m2 must fail.
    let (_, mut m2_body) = split_type_and_msg(&m2.to_wire_base64()).expect("split m2");
    if let Some(last) = m2_body.last_mut() {
        *last ^= 0xff;
    }
    assert!(decrypt_prekey_whisper_message(
        &mut bob_rec,
        &bob_ik,
        2000,
        &m2_body,
        |id| (id == bob_spk.key_id).then(|| bob_spk.key_pair.clone()),
        |_| None,
        104,
    )
    .is_err());

    // Bob replies -> triggers DH ratchet step on Alice.
    let r1 = encrypt_message(&mut bob_rec, &bob_ik, b"Chao Alice!").expect("bob reply");
    assert_eq!(r1.msg_type, SIGNAL_TYPE_WHISPER);
    let (_, r1_body) = split_type_and_msg(&r1.to_wire_base64()).expect("split r1");
    let alice_got =
        decrypt_whisper_message(&mut alice_rec, &alice_ik, &r1_body, 105).expect("alice dec r1");
    assert_eq!(alice_got, b"Chao Alice!");

    // Alice sends follow-up as WhisperMessage (pending_pre_key cleared).
    let m4 = encrypt_message(&mut alice_rec, &alice_ik, b"Ok nhe").expect("enc m4");
    assert_eq!(m4.msg_type, SIGNAL_TYPE_WHISPER);
    let (_, m4_body) = split_type_and_msg(&m4.to_wire_base64()).expect("split m4");
    let bob_got =
        decrypt_whisper_message(&mut bob_rec, &bob_ik, &m4_body, 106).expect("bob dec m4");
    assert_eq!(bob_got, b"Ok nhe");

    // Verify without one-time prekey as well.
    let bundle_no_opk = PreKeyBundle {
        pre_key_id: None,
        pre_key_public: None,
        ..bundle_with_opk
    };
    let mut a2 = SessionRecord::default();
    let mut b2 = SessionRecord::default();
    init_session_alice(&mut a2, &alice_ik, 1000, &bundle_no_opk, 200).expect("alice no opk");
    let msg = encrypt_message(&mut a2, &alice_ik, b"No OPK test").expect("enc no opk");
    let (_, body) = split_type_and_msg(&msg.to_wire_base64()).expect("split");
    let (pt, c) = decrypt_prekey_whisper_message(
        &mut b2,
        &bob_ik,
        2000,
        &body,
        |id| (id == bob_spk.key_id).then(|| bob_spk.key_pair.clone()),
        |_| None,
        201,
    )
    .expect("dec no opk");
    assert_eq!(pt, b"No OPK test");
    assert_eq!(c, None);

    // Ensure Zalo info strings differ from upstream Signal info strings.
    let ikm = [0x11_u8; 32];
    let salt = [0_u8; 32];
    let zalo = signal_hkdf(&ikm, &salt, b"ZaloText").expect("zalo hkdf");
    let upstream = signal_hkdf(&ikm, &salt, b"WhisperText").expect("upstream hkdf");
    assert_ne!(&*zalo.0, &*upstream.0);
}

#[test]
fn decrypt_wire_messages_text_sticker_media_and_self_echo() {
    let alice_ik = SignalKeyPair::generate().expect("alice ik");
    let bob_ik = SignalKeyPair::generate().expect("bob ik");
    let bob_spk = generate_signed_prekey(&bob_ik, 3001).expect("bob spk");
    let bundle = PreKeyBundle {
        registration_id: 3000,
        device_id: DEVICE_ID_WEB,
        pre_key_id: None,
        pre_key_public: None,
        signed_pre_key_id: bob_spk.key_id,
        signed_pre_key_public: bob_spk.key_pair.public_key.to_vec(),
        signed_pre_key_signature: bob_spk.signature.to_vec(),
        identity_key: bob_ik.public_key.to_vec(),
    };

    let mut alice_rec = SessionRecord::default();
    let mut bob_rec = SessionRecord::default();
    init_session_alice(&mut alice_rec, &alice_ik, 1111, &bundle, 100).expect("init alice");

    let enc = |rec: &mut SessionRecord, bytes: &[u8]| {
        encrypt_message(rec, &alice_ik, bytes)
            .expect("enc")
            .to_wire_base64()
    };
    let dec = |rec: &mut SessionRecord, b64: &str| {
        let (mt, body) = split_type_and_msg(b64).expect("split");
        if mt == SIGNAL_TYPE_PREKEY {
            decrypt_prekey_whisper_message(
                rec,
                &bob_ik,
                3000,
                &body,
                |id| (id == bob_spk.key_id).then(|| bob_spk.key_pair.clone()),
                |_| None,
                101,
            )
            .map(|(pt, _)| pt)
        } else {
            decrypt_whisper_message(rec, &bob_ik, &body, 101)
        }
    };

    // 1. Text message + quote
    let text_msg = json!({
        "msgId": "10001",
        "uidFrom": "999",
        "idTo": "888",
        "msgType": "webchat",
        "content": enc(&mut alice_rec, b"Happy Birthday to you"),
        "quote": {
            "msg": enc(&mut alice_rec, b"Quoted text"),
            "fromD": enc(&mut alice_rec, b"Alice"),
        },
        "paramsExt": { "platformType": DEVICE_ID_MOBILE }
    });
    assert!(is_e2ee_wire_message(&text_msg));
    let dec_text =
        decrypt_e2ee_wire_message(&text_msg, |c| dec(&mut bob_rec, c)).expect("dec text");
    assert_eq!(dec_text["content"], "Happy Birthday to you");
    assert_eq!(dec_text["quote"]["msg"], "Quoted text");
    assert_eq!(dec_text["quote"]["fromD"], "Alice");

    // 2. Sticker message (4-byte LE uint32 fields)
    let sticker_msg = json!({
        "msgId": "10002",
        "uidFrom": "999",
        "idTo": "888",
        "msgType": "chat.sticker",
        "content": {
            "id": enc(&mut alice_rec, &encode_le_u32(43210)),
            "catId": enc(&mut alice_rec, &encode_le_u32(12345)),
            "type": enc(&mut alice_rec, &encode_le_u32(7)),
        },
        "paramsExt": { "platformType": DEVICE_ID_MOBILE }
    });
    assert!(is_e2ee_wire_message(&sticker_msg));
    let dec_sticker =
        decrypt_e2ee_wire_message(&sticker_msg, |c| dec(&mut bob_rec, c)).expect("dec sticker");
    assert_eq!(dec_sticker["content"]["id"], 43210);
    assert_eq!(dec_sticker["content"]["catId"], 12345);
    assert_eq!(dec_sticker["content"]["type"], 7);
    let parsed_sticker = parse_chat_message(&dec_sticker).expect("parse sticker");
    assert_eq!(parsed_sticker.sticker_id, Some(43210));
    assert_eq!(parsed_sticker.sticker_cate_id, Some(12345));

    // 3. Photo message with `?e2esession=` key replacement
    let plain_media_key = B64.encode([0xab_u8; 60]);
    let enc_key_href = enc(&mut alice_rec, plain_media_key.as_bytes());
    let enc_key_thumb = enc(&mut alice_rec, plain_media_key.as_bytes());
    let photo_msg = json!({
        "msgId": "10003",
        "uidFrom": "999",
        "idTo": "888",
        "msgType": "chat.photo",
        "content": {
            "href": format!("https://photo-stal.zdn.vn/a.jpg?e2esession={enc_key_href}"),
            "params": enc(&mut alice_rec, b"{\"width\":800,\"height\":600}"),
            "thumb": format!("https://photo-stal.zdn.vn/a_thumb.jpg?e2esession={enc_key_thumb}"),
            "title": enc(&mut alice_rec, b"photo.jpg"),
            "description": enc(&mut alice_rec, b"Sinh nhat"),
        },
        "paramsExt": { "platformType": DEVICE_ID_MOBILE }
    });
    assert!(is_e2ee_wire_message(&photo_msg));
    let dec_photo =
        decrypt_e2ee_wire_message(&photo_msg, |c| dec(&mut bob_rec, c)).expect("dec photo");
    assert_eq!(
        dec_photo["content"]["href"],
        format!("https://photo-stal.zdn.vn/a.jpg?e2esession={plain_media_key}")
    );
    assert_eq!(dec_photo["content"]["description"], "Sinh nhat");

    // 4. Undecryptable historical ciphertext must sanitize cleanly and never leak sticker_id=0
    let fake_cipher = enc(&mut alice_rec, b"secret");
    let raw_text_msg = json!({
        "msgId": "10004",
        "uidFrom": "999",
        "idTo": "888",
        "msgType": "webchat",
        "content": fake_cipher,
    });
    let parsed_raw = parse_chat_message(&raw_text_msg).expect("parse raw");
    assert_eq!(parsed_raw.text, E2EE_UNDECRYPTABLE_TEXT);

    let bad_sticker_msg = json!({
        "msgId": "10005",
        "uidFrom": "999",
        "idTo": "888",
        "msgType": "chat.sticker",
        "content": { "id": fake_cipher, "catId": fake_cipher, "type": fake_cipher },
    });
    let sanitized_stk = mark_undecryptable_wire_message(&bad_sticker_msg);
    assert_eq!(sanitized_stk["content"], E2EE_UNDECRYPTABLE_STICKER);
    let parsed_bad_stk = parse_chat_message(&bad_sticker_msg).expect("parse bad sticker");
    assert_eq!(parsed_bad_stk.sticker_id, None);

    // 5. Self-echo filtering
    let echo_web = json!({
        "uidFrom": "0",
        "msgType": "webchat",
        "paramsExt": { "platformType": DEVICE_ID_WEB }
    });
    let echo_mobile = json!({
        "uidFrom": "0",
        "msgType": "webchat",
        "paramsExt": { "platformType": DEVICE_ID_MOBILE }
    });
    assert!(is_own_device_echo(&echo_web));
    assert!(!is_own_device_echo(&echo_mobile));
}

#[test]
fn e2ee_media_aes_gcm_and_block_ctr_decrypt() {
    // 1. LINEAR AES-256-GCM
    let key = [0x42_u8; 32];
    let iv = [0x24_u8; 12];
    let plaintext = b"hello decrypted photo bytes!";
    let mut ct = plaintext.to_vec();
    let cipher = Aes256Gcm::new_from_slice(&key).expect("gcm init");
    let tag = cipher
        .encrypt_in_place_detached(Nonce::from_slice(&iv), b"", &mut ct)
        .expect("gcm enc");

    let mut blob = Vec::with_capacity(60);
    blob.extend_from_slice(&key);
    blob.extend_from_slice(&iv);
    blob.extend_from_slice(&tag);
    let key_b64 = B64.encode(&blob);
    let url = format!("https://photo-stal.zdn.vn/pic.jpg?foo=1&e2esession={key_b64}");
    assert_eq!(
        strip_e2ee_media_url(&url),
        "https://photo-stal.zdn.vn/pic.jpg?foo=1"
    );
    assert!(parse_e2ee_media_url(&url).is_some());
    assert_eq!(
        update_e2esession_key(&url, "NEWKEY"),
        "https://photo-stal.zdn.vn/pic.jpg?foo=1&e2esession=NEWKEY"
    );

    let dec = decrypt_e2ee_media_bytes(&url, &ct).expect("gcm dec");
    assert_eq!(dec, plaintext);

    let mut bad_ct = ct.clone();
    bad_ct[0] ^= 0xff;
    assert!(decrypt_e2ee_media_bytes(&url, &bad_ct).is_err());

    // 2. BLOCK_BY_BLOCK AES-256-CTR (version=2): 2 full 4096B blocks + 137 trailing bytes
    let ctr_key = [0x55_u8; 32];
    let ctr_iv = [0x12_u8; 16];
    let total_len = 2 * MEDIA_CTR_BLOCK_SIZE + 137;
    let plain_video: Vec<u8> = (0..total_len).map(|i| (i % 251) as u8).collect();
    let mut enc_video = plain_video.clone();
    let aes = Aes256::new_from_slice(&ctr_key).expect("aes init");
    for blk in 0..2 {
        let start = blk * MEDIA_CTR_BLOCK_SIZE;
        let chunk = &mut enc_video[start..start + MEDIA_CTR_BLOCK_SIZE];
        let mut ctr = u128::from_be_bytes(ctr_iv);
        let mut off = 0;
        while off < chunk.len() {
            let mut ks = aes::Block::from(ctr.to_be_bytes());
            aes.encrypt_block(&mut ks);
            for i in 0..16.min(chunk.len() - off) {
                chunk[off + i] ^= ks[i];
            }
            off += 16;
            ctr = ctr.wrapping_add(1);
        }
    }
    // Trailing 137 bytes must stay plaintext.
    assert_eq!(
        &enc_video[2 * MEDIA_CTR_BLOCK_SIZE..],
        &plain_video[2 * MEDIA_CTR_BLOCK_SIZE..]
    );

    let mut ctr_blob = Vec::with_capacity(48);
    ctr_blob.extend_from_slice(&ctr_key);
    ctr_blob.extend_from_slice(&ctr_iv);
    let ctr_url = format!(
        "https://dl.zdn.vn/vid.mp4?e2esession={}&version=2",
        B64.encode(&ctr_blob)
    );
    assert_eq!(strip_e2ee_media_url(&ctr_url), "https://dl.zdn.vn/vid.mp4");
    let dec_video = decrypt_e2ee_media_bytes(&ctr_url, &enc_video).expect("ctr dec");
    assert_eq!(dec_video, plain_video);
}

#[test]
fn e2ee_sqlite_store_persistence_and_isolation() {
    let store = E2eeStore::open_in_memory().expect("open mem store");
    assert!(store.load_identity().expect("load").is_none());

    let ik = generate_identity_key_pair("1000001", DEVICE_ID_WEB);
    let id = StoredIdentity {
        uin: "1000001".into(),
        device_id: DEVICE_ID_WEB,
        registration_id: 4321,
        key_pair: ik.clone(),
        current_op_id: 20,
        last_init_ts: 1700000000,
    };
    store.save_identity(&id).expect("save id");
    let loaded = store.load_identity().expect("load id").expect("some id");
    assert_eq!(loaded.registration_id, 4321);
    assert_eq!(loaded.key_pair.public_key, ik.public_key);

    let spk = generate_signed_prekey(&ik, 4322).expect("spk");
    store.save_signed_prekey(&spk, 1700000001).expect("save spk");
    assert!(store.load_signed_prekey(4322).expect("load spk").is_some());

    let opks = generate_prekeys(4324, 3).expect("opks");
    store.save_prekeys(&opks, 1700000002).expect("save opks");
    assert!(store.load_prekey(4324).expect("load opk").is_some());
    store.remove_prekey(4324).expect("remove opk");
    assert!(store.load_prekey(4324).expect("load removed").is_none());

    let mut rec = SessionRecord::default();
    let bob_ik = SignalKeyPair::generate().expect("bob ik");
    let bob_spk = generate_signed_prekey(&bob_ik, 5001).expect("bob spk");
    let bundle = PreKeyBundle {
        registration_id: 5000,
        device_id: DEVICE_ID_MOBILE,
        pre_key_id: None,
        pre_key_public: None,
        signed_pre_key_id: bob_spk.key_id,
        signed_pre_key_public: bob_spk.key_pair.public_key.to_vec(),
        signed_pre_key_signature: bob_spk.signature.to_vec(),
        identity_key: bob_ik.public_key.to_vec(),
    };
    init_session_alice(&mut rec, &ik, 4321, &bundle, 1700000003).expect("init");
    store
        .save_session("999.0", &rec, 1700000003)
        .expect("save session");
    let reloaded = store
        .load_session("999.0")
        .expect("load session")
        .expect("some session");
    assert!(reloaded.open_session.is_some());

    store
        .upsert_peer("999", true, &[0, 2], false, 1700000004)
        .expect("upsert peer");
    assert!(store.is_peer_enabled("999"));
    assert!(!store.is_peer_enabled("888"));
}

#[test]
fn websocket_e2ee_classification_queue_order_and_more_flag() {
    let ev = |cmd: u16| WsEvent {
        cmd,
        sub_cmd: 0,
        version: 1,
        payload: Value::Null,
    };

    for cmd in [
        CMD_E2EE_RECEIVE_ONEONE,
        CMD_E2EE_RECEIVE_GROUP,
        CMD_E2EE_PUSH_MISS,
        CMD_PULL_MSG_513,
        CMD_PULL_MSG_713,
        CMD_PULL_MSG_514,
        CMD_PULL_MSG_515,
        CMD_PULL_MSG_715,
    ] {
        assert!(ev(cmd).is_e2ee_message_ish(), "expected {cmd} e2ee message");
        assert!(ev(cmd).is_chat_ish(), "expected {cmd} chat-ish");
        assert!(!ev(cmd).is_e2ee_session_ish(), "unexpected {cmd} session");
    }

    for cmd in [
        CMD_E2EE_SESSION_OFFLINE_PC,
        CMD_E2EE_SESSION_OFFLINE_WEB,
        CMD_E2EE_OFFLINE_ACK_1_1,
        CMD_E2EE_OFFLINE_ACK_GROUP,
        CMD_E2EE_INIT_SESSION,
        CMD_E2EE_ACK_INIT_SESSION,
        CMD_E2EE_NOTIFY_DELETE_KEY,
        CMD_E2EE_REQUEST_PREKEYS,
        CMD_E2EE_DISABLE,
        CMD_E2EE_ENABLE,
    ] {
        assert!(ev(cmd).is_e2ee_session_ish(), "expected {cmd} session");
        assert!(!ev(cmd).is_chat_ish(), "{cmd} must NOT be chat-ish");
    }

    assert!(ev(CMD_PUSH_MSG_1_1).is_plain_chat_ish());
    assert!(ev(CMD_PUSH_MSG_1_1).is_chat_ish());

    let auth = json!({
        "data": {
            "qCmds": [
                { "cmd": CMD_E2EE_OFFLINE_ACK_1_1, "subCmd": 0 },
                { "cmd": CMD_PULL_MSG_514, "subCmd": 0 },
                { "cmd": CMD_E2EE_SESSION_OFFLINE_WEB, "subCmd": 0 },
                { "cmd": CMD_PULL_MSG_515, "subCmd": 0 },
                { "cmd": CMD_PULL_MSG_1_1, "subCmd": 0 }
            ],
            "ctrl_qCmds": [
                { "cmd": CMD_CTRL_PULL_CTRL, "subCmd": 0 }
            ]
        }
    });
    let ordered: Vec<u16> = queues_from_auth_for_test(&auth)
        .into_iter()
        .map(|(c, _)| c)
        .collect();
    assert_eq!(
        ordered,
        vec![
            CMD_CTRL_PULL_CTRL,
            CMD_PULL_MSG_1_1,
            CMD_PULL_MSG_515,
            CMD_E2EE_SESSION_OFFLINE_WEB,
            CMD_PULL_MSG_514,
            CMD_E2EE_OFFLINE_ACK_1_1,
        ]
    );

    assert!(payload_has_more(&json!({ "data": { "more": 1 } })));
    assert!(payload_has_more(&json!({ "data": { "more": true } })));
    assert!(!payload_has_more(&json!({ "data": { "more": 0 } })));
    assert!(!payload_has_more(&json!({ "data": { "more": false } })));
    assert!(!payload_has_more(&json!({ "data": {} })));
}

#[test]
fn decide_need_register_covers_server_missing_mismatch_and_transport_error() {
    assert!(decide_need_register(None, Ok(None)));
    assert!(decide_need_register(None, Ok(Some(10))));
    assert!(decide_need_register(None, Err(())));
    assert!(decide_need_register(Some(10), Ok(None)));
    assert!(!decide_need_register(Some(10), Ok(Some(10))));
    assert!(decide_need_register(Some(10), Ok(Some(11))));
    assert!(!decide_need_register(Some(10), Err(())));
}

#[test]
fn e2ee_manager_decrypt_ws_payload_and_outbound_roundtrip() {
    let self_uin = "100001";
    let peer_uid = "200002";
    let self_reg_id = 7000_u32;
    let peer_reg_id = 8000_u32;

    let self_ik = generate_identity_key_pair(self_uin, DEVICE_ID_WEB);
    let self_spk = generate_signed_prekey(&self_ik, self_reg_id + 1).expect("self spk");
    let self_opks = generate_prekeys(self_reg_id + 3, 2).expect("self opks");

    let store = E2eeStore::open_in_memory().expect("open mem store");
    store
        .save_identity(&StoredIdentity {
            uin: self_uin.to_string(),
            device_id: DEVICE_ID_WEB,
            registration_id: self_reg_id,
            key_pair: self_ik.clone(),
            current_op_id: 2,
            last_init_ts: 1000,
        })
        .expect("save self id");
    store
        .save_signed_prekey(&self_spk, 1000)
        .expect("save self spk");
    store.save_prekeys(&self_opks, 1000).expect("save self opks");
    store
        .upsert_peer(peer_uid, true, &[DEVICE_ID_PC], false, 1000)
        .expect("upsert peer");

    let mgr = E2eeManager::new_for_test(self_uin, store);

    let peer_ik = generate_identity_key_pair(peer_uid, DEVICE_ID_PC);
    let mut peer_rec = SessionRecord::default();
    let self_bundle = PreKeyBundle {
        registration_id: self_reg_id,
        device_id: DEVICE_ID_WEB,
        pre_key_id: Some(self_opks[0].key_id),
        pre_key_public: Some(self_opks[0].key_pair.public_key.to_vec()),
        signed_pre_key_id: self_spk.key_id,
        signed_pre_key_public: self_spk.key_pair.public_key.to_vec(),
        signed_pre_key_signature: self_spk.signature.to_vec(),
        identity_key: self_ik.public_key.to_vec(),
    };
    init_session_alice(&mut peer_rec, &peer_ik, peer_reg_id, &self_bundle, 1001)
        .expect("peer init alice");

    let in_text_cipher = encrypt_message(&mut peer_rec, &peer_ik, "Chào buổi sáng!".as_bytes())
        .expect("peer enc text")
        .to_wire_base64();
    let in_stk_id = encrypt_message(&mut peer_rec, &peer_ik, &encode_le_u32(98765))
        .expect("peer enc stk id")
        .to_wire_base64();
    let in_stk_cat = encrypt_message(&mut peer_rec, &peer_ik, &encode_le_u32(54321))
        .expect("peer enc stk cat")
        .to_wire_base64();
    let in_stk_type = encrypt_message(&mut peer_rec, &peer_ik, &encode_le_u32(3))
        .expect("peer enc stk type")
        .to_wire_base64();
    let bogus_group_cipher = encrypt_message(&mut peer_rec, &peer_ik, b"group-secret")
        .expect("peer enc group")
        .to_wire_base64();

    let payload = json!({
        "data": {
            "msgs": [
                {
                    "msgId": "201",
                    "uidFrom": peer_uid,
                    "idTo": self_uin,
                    "msgType": "webchat",
                    "content": in_text_cipher,
                    "paramsExt": { "platformType": DEVICE_ID_PC }
                },
                {
                    "msgId": "202",
                    "uidFrom": peer_uid,
                    "idTo": self_uin,
                    "msgType": "chat.sticker",
                    "content": {
                        "id": in_stk_id,
                        "catId": in_stk_cat,
                        "type": in_stk_type,
                    },
                    "paramsExt": { "platformType": DEVICE_ID_PC }
                },
                {
                    "msgId": "203",
                    "uidFrom": "0",
                    "idTo": peer_uid,
                    "msgType": "webchat",
                    "content": bogus_group_cipher,
                    "paramsExt": { "platformType": DEVICE_ID_WEB }
                }
            ],
            "groupMsgs": [
                {
                    "msgId": "301",
                    "uidFrom": peer_uid,
                    "idTo": "999888",
                    "msgType": "webchat",
                    "content": bogus_group_cipher,
                    "paramsExt": { "platformType": DEVICE_ID_PC }
                }
            ]
        }
    });

    let dec = mgr.decrypt_ws_payload(self_uin, CMD_E2EE_RECEIVE_ONEONE, &payload);
    let msgs = dec
        .pointer("/data/msgs")
        .and_then(Value::as_array)
        .expect("msgs array");
    assert_eq!(msgs.len(), 2, "own WEB device echo must be dropped");
    assert_eq!(msgs[0]["content"], "Chào buổi sáng!");
    assert_eq!(msgs[1]["content"]["id"], 98765);
    assert_eq!(msgs[1]["content"]["catId"], 54321);
    assert_eq!(msgs[1]["content"]["type"], 3);

    let gmsgs = dec
        .pointer("/data/groupMsgs")
        .and_then(Value::as_array)
        .expect("groupMsgs array");
    assert_eq!(gmsgs.len(), 1);
    assert_eq!(gmsgs[0]["content"], E2EE_UNDECRYPTABLE_TEXT);

    let out_text = mgr
        .encrypt_1_1_text_entries(self_uin, peer_uid, "Cảm ơn bạn nhé!", None, 1002)
        .expect("encrypt outbound text");
    assert_eq!(out_text.len(), 1);
    assert_eq!(out_text[0].to_uid, peer_uid);
    assert_eq!(out_text[0].device_id, DEVICE_ID_PC);
    assert_eq!(out_text[0].sender_iid, self_reg_id);
    assert_eq!(out_text[0].remote_iid, peer_reg_id);

    let (mt, body) = split_type_and_msg(&out_text[0].message_cipher).expect("split out text");
    assert_eq!(mt, SIGNAL_TYPE_WHISPER);
    let peer_pt = decrypt_whisper_message(&mut peer_rec, &peer_ik, &body, 1003)
        .expect("peer decrypt out text");
    assert_eq!(String::from_utf8(peer_pt).expect("utf8"), "Cảm ơn bạn nhé!");

    let out_stk = mgr
        .encrypt_1_1_sticker_entries(self_uin, peer_uid, 11122, 33344, 7, 1004)
        .expect("encrypt outbound sticker");
    assert_eq!(out_stk.len(), 1);
    let (_, id_body) = split_type_and_msg(&out_stk[0].sticker_id_cipher).expect("split id");
    let (_, cat_body) = split_type_and_msg(&out_stk[0].cate_id_cipher).expect("split cat");
    let (_, type_body) = split_type_and_msg(&out_stk[0].type_cipher).expect("split type");
    assert_eq!(
        decode_le_u32(&decrypt_whisper_message(&mut peer_rec, &peer_ik, &id_body, 1005).expect("dec id")),
        Some(11122)
    );
    assert_eq!(
        decode_le_u32(&decrypt_whisper_message(&mut peer_rec, &peer_ik, &cat_body, 1005).expect("dec cat")),
        Some(33344)
    );
    assert_eq!(
        decode_le_u32(&decrypt_whisper_message(&mut peer_rec, &peer_ik, &type_body, 1005).expect("dec type")),
        Some(7)
    );
}
