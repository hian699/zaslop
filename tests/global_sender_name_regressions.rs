use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use zalo_rust::chat::{ChatMessage, SidebarPresentation, Thread};
use zalo_rust::gui::is_displayable_sender_name;
use zalo_rust::store::{MessageStore, StoredMessage, StoredThread};
use zalo_rust::sync_proto::{
    collect_unresolved_sync2_message_global_ids, is_opaque_global_sender_id,
    sync2_message_to_stored_message_with_names, Sync2Mention, Sync2MessageChunk, Sync2MessageRecord,
    Sync2MetaData, Sync2PartitionRecord, Sync2Quote, ZNoiseIdMap,
};

fn temp_db(tag: &str) -> std::path::PathBuf {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!(
        "ctdz-global-sender-{tag}-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir.join("history.db")
}

#[test]
fn opaque_global_sender_id_and_displayable_name_predicates_avoid_false_positives() {
    assert!(is_opaque_global_sender_id("CVGOP0NRICKC3UFMKRPPRH0123456789"));
    assert!(is_opaque_global_sender_id("SI3CK9AF63A7AJAI2BO5GLABA8IAQQ80"));
    assert!(is_opaque_global_sender_id("gCVGOP0NRICKC3UFMKRPPRH0123456789"));

    // Must not misclassify real names, all-letter uppercase tags, short strings, or pure numeric UIDs.
    assert!(!is_opaque_global_sender_id("Nguyễn Văn A"));
    assert!(!is_opaque_global_sender_id("NguyenVanThanh1234567890"));
    assert!(!is_opaque_global_sender_id("CTDOZLITEOFFICIALSUPPORT"));
    assert!(!is_opaque_global_sender_id("8412345678901234567890"));
    assert!(!is_opaque_global_sender_id("CVGOP0NR12"));

    assert!(!is_displayable_sender_name("CVGOP0NRICKC3UFMKRPPRH0123456789"));
    assert!(!is_displayable_sender_name("841234567890"));
    assert!(!is_displayable_sender_name("0"));
    assert!(!is_displayable_sender_name("Hội thoại CVGOP0NR"));
    assert!(!is_displayable_sender_name("Người dùng 8412345"));
    assert!(is_displayable_sender_name("Trần Minh"));
    assert!(is_displayable_sender_name("Đtc"));
}

#[test]
fn collect_unresolved_sync2_message_global_ids_inspects_senders_quotes_and_mentions() {
    let mut noise_map = ZNoiseIdMap::default();
    noise_map.insert_pair("111222333", "MAPPED00000000000000000000000001");

    let chunk = Sync2MessageChunk {
        platform: 1,
        partitions: vec![Sync2PartitionRecord {
            id: "group/99887766".into(),
            messages: vec![Sync2MessageRecord {
                sender_id: "CVGOP0NRICKC3UFMKRPPRH0123456789".into(),
                client_id: 1001,
                msg_type: 1,
                timestamp: 1_797_400_000_000,
                global_id: "70001".into(),
                content: "À cái đấy trước t thi r".into(),
                meta: Some(Sync2MetaData {
                    quote: Some(Sync2Quote {
                        owner_id: "QUOTE0OWNER123456789ABCDEFGHIJKL".into(),
                        ..Default::default()
                    }),
                    mentions: vec![
                        Sync2Mention {
                            uid: "MENTION1USER234567890ABCDEFGHIJK".into(),
                            pos: 0,
                            len: 4,
                            mention_type: 1,
                        },
                        Sync2Mention {
                            uid: "MAPPED00000000000000000000000001".into(),
                            pos: 5,
                            len: 4,
                            mention_type: 1,
                        },
                        Sync2Mention {
                            uid: "84999888777".into(),
                            pos: 10,
                            len: 4,
                            mention_type: 1,
                        },
                    ],
                    ..Default::default()
                }),
                ..Default::default()
            }],
        }],
    };

    let missing = collect_unresolved_sync2_message_global_ids(&chunk, &noise_map);
    assert_eq!(
        missing,
        vec![
            "CVGOP0NRICKC3UFMKRPPRH0123456789".to_string(),
            "QUOTE0OWNER123456789ABCDEFGHIJKL".to_string(),
            "MENTION1USER234567890ABCDEFGHIJK".to_string(),
        ]
    );
}

#[test]
fn sync2_message_to_stored_message_with_names_resolves_group_sender_and_quote_author() {
    let mut noise_map = ZNoiseIdMap::default();
    noise_map.insert_pair("84123456789", "CVGOP0NRICKC3UFMKRPPRH0123456789");
    noise_map.insert_pair("84987654321", "QUOTE0OWNER123456789ABCDEFGHIJKL");

    let mut names = HashMap::new();
    names.insert("84123456789".to_string(), "Trần Minh".to_string());
    names.insert("84987654321".to_string(), "Lan Anh".to_string());

    let rec = Sync2MessageRecord {
        sender_id: "CVGOP0NRICKC3UFMKRPPRH0123456789".into(),
        client_id: 2002,
        msg_type: 0,
        timestamp: 1_797_400_100_000,
        global_id: "70002".into(),
        content: "À cái đấy trước t thi r".into(),
        meta: Some(Sync2MetaData {
            quote: Some(Sync2Quote {
                owner_id: "QUOTE0OWNER123456789ABCDEFGHIJKL".into(),
                from_d: "QUOTE0OWNER123456789ABCDEFGHIJKL".into(),
                msg: "Đề câu 2".into(),
                cli_msg_id: 1999,
                global_msg_id: "70000".into(),
                ..Default::default()
            }),
            ..Default::default()
        }),
        ..Default::default()
    };

    let sm = sync2_message_to_stored_message_with_names(
        &rec,
        "group/99887766",
        "84000000001",
        "Tôi",
        "",
        &noise_map,
        Some(&names),
    )
    .expect("stored message");

    assert_eq!(sm.thread_id, "99887766");
    assert_eq!(sm.sender_id, "84123456789");
    assert_eq!(sm.sender_name, "Trần Minh");
    let raw: serde_json::Value = serde_json::from_str(&sm.raw_json).unwrap();
    assert_eq!(raw["reply_to_owner"].as_str(), Some("84987654321"));
    assert_eq!(raw["reply_to_sender"].as_str(), Some("Lan Anh"));
}

#[test]
fn message_store_repairs_poisoned_global_sender_rows_and_hydrates_sidebar_uid() {
    let db_path = temp_db("repair");
    let mut store = MessageStore::open(db_path.to_str().unwrap()).unwrap();
    let tid = "99887766".to_string();
    store
        .upsert_thread(&StoredThread {
            thread_id: tid.clone(),
            name: "Nhóm Ôn Thi".to_string(),
            is_group: true,
            last_ts: 1_797_400_200_000,
            vanish_duration_sec: 0,
            vanish_started_at_sec: 0,
            last_read_msg_id: String::new(),
        })
        .unwrap();

    let gid = "CVGOP0NRICKC3UFMKRPPRH0123456789".to_string();
    store
        .upsert_message(&StoredMessage {
            msg_id: "m_poison_1".to_string(),
            thread_id: tid.clone(),
            sender_id: gid.clone(),
            sender_name: String::new(),
            text: "À cái đấy trước t thi r".to_string(),
            msg_type: "chat.text".to_string(),
            ts: 1_797_400_100_000,
            is_outgoing: false,
            raw_json: String::new(),
        })
        .unwrap();
    store
        .upsert_message(&StoredMessage {
            msg_id: "m_poison_2".to_string(),
            thread_id: tid.clone(),
            sender_id: gid.clone(),
            sender_name: gid.clone(),
            text: ":)))".to_string(),
            msg_type: "chat.text".to_string(),
            ts: 1_797_400_200_000,
            is_outgoing: false,
            raw_json: String::new(),
        })
        .unwrap();

    let unresolved = store.collect_unresolved_global_sender_ids().unwrap();
    assert_eq!(unresolved, vec![gid.clone()]);

    let mut gid_to_uid = HashMap::new();
    gid_to_uid.insert(gid, "84123456789".to_string());
    let mut uid_to_name = HashMap::new();
    uid_to_name.insert("84123456789".to_string(), "Trần Minh".to_string());

    let affected = store
        .repair_global_sender_identities(&gid_to_uid, &uid_to_name)
        .unwrap();
    assert_eq!(affected, vec![tid.clone()]);
    assert!(store.collect_unresolved_global_sender_ids().unwrap().is_empty());

    let mut threads = vec![Thread {
        id: tid.clone(),
        name: "Nhóm Ôn Thi".to_string(),
        is_group: true,
        ..Default::default()
    }];
    store.hydrate_threads(&mut threads, 50).unwrap();
    let t = &threads[0];
    assert_eq!(t.messages.len(), 2);
    for m in &t.messages {
        assert_eq!(m.sender, "Trần Minh");
        assert_eq!(
            zalo_rust::chat::sidebar_sender_id(m).as_deref(),
            Some("84123456789")
        );
    }
    let _ = std::fs::remove_dir_all(db_path.parent().unwrap());
}

#[test]
fn group_sidebar_preview_never_prefixes_opaque_global_id() {
    let mut t = Thread {
        id: "99887766".to_string(),
        name: "Nhóm Ôn Thi".to_string(),
        preview: "À cái đấy trước t thi r".to_string(),
        is_group: true,
        presentation: SidebarPresentation {
            last_sender: "CVGOP0NRICKC3UFMKRPPRH0123456789".to_string(),
            last_message_ts: 1_797_400_100_000,
            ..Default::default()
        },
        messages: vec![ChatMessage {
            id: "m1".to_string(),
            sender: "CVGOP0NRICKC3UFMKRPPRH0123456789".to_string(),
            text: "À cái đấy trước t thi r".to_string(),
            ts: 1_797_400_100_000,
            is_outgoing: false,
            ..Default::default()
        }],
        ..Default::default()
    };
    assert_eq!(t.sidebar_preview(), "À cái đấy trước t thi r");

    t.messages[0].sender = "Trần Minh".to_string();
    t.presentation.last_sender = "Trần Minh".to_string();
    assert_eq!(t.sidebar_preview(), "Trần Minh: À cái đấy trước t thi r");
}

#[test]
fn stored_message_from_chat_message_preserves_wire_sender_uid_and_opaque_gid() {
    let mut named_msg = ChatMessage {
        id: "m_named".to_string(),
        sender: "Trần Minh".to_string(),
        text: "Xin chào".to_string(),
        is_outgoing: false,
        ..Default::default()
    };
    named_msg.wire_ref.sender = Some(serde_json::json!("84123456789"));
    let sm_named = StoredMessage::from(&named_msg);
    assert_eq!(sm_named.sender_id, "84123456789");
    assert_eq!(sm_named.sender_name, "Trần Minh");

    let gid = "SNPCFKPPLG206ERVCG8A9SI92Q6UGBO0";
    let gid_msg = ChatMessage {
        id: "m_gid".to_string(),
        sender: gid.to_string(),
        text: "Link record".to_string(),
        is_outgoing: false,
        ..Default::default()
    };
    let sm_gid = StoredMessage::from(&gid_msg);
    assert_eq!(sm_gid.sender_id, gid);
    assert_eq!(sm_gid.sender_name, gid);
}

#[test]
fn repair_global_sender_identities_repairs_rows_with_empty_sender_id_and_global_sender_name() {
    let mut store = MessageStore::open(":memory:").unwrap();
    let tid = "77889900".to_string();
    store
        .upsert_thread(&StoredThread {
            thread_id: tid.clone(),
            name: "Lớp Tiếng Hoa".to_string(),
            is_group: true,
            last_ts: 1_797_400_100_000,
            vanish_duration_sec: 0,
            vanish_started_at_sec: 0,
            last_read_msg_id: String::new(),
        })
        .unwrap();

    let gid = "SNPCFKPPLG206ERVCG8A9SI92Q6UGBO0".to_string();
    store
        .upsert_message(&StoredMessage {
            msg_id: "m_empty_sid".to_string(),
            thread_id: tid.clone(),
            sender_id: String::new(),
            sender_name: gid.clone(),
            text: "đây là link record".to_string(),
            msg_type: "chat.text".to_string(),
            ts: 1_797_400_100_000,
            is_outgoing: false,
            raw_json: String::new(),
        })
        .unwrap();

    let mut gid_to_uid = HashMap::new();
    gid_to_uid.insert(gid, "84555666777".to_string());
    let mut uid_to_name = HashMap::new();
    uid_to_name.insert("84555666777".to_string(), "Nguyễn Lan".to_string());

    let affected = store
        .repair_global_sender_identities(&gid_to_uid, &uid_to_name)
        .unwrap();
    assert_eq!(affected, vec![tid.clone()]);
    assert!(store.collect_unresolved_global_sender_ids().unwrap().is_empty());

    let mut threads = vec![Thread {
        id: tid,
        name: "Lớp Tiếng Hoa".to_string(),
        is_group: true,
        ..Default::default()
    }];
    store.hydrate_threads(&mut threads, 50).unwrap();
    let msg = &threads[0].messages[0];
    assert_eq!(msg.sender, "Nguyễn Lan");
    assert_eq!(
        zalo_rust::chat::sidebar_sender_id(msg).as_deref(),
        Some("84555666777")
    );
}

#[test]
fn upsert_message_upgrades_opaque_sender_when_resolved_copy_arrives() {
    let mut store = MessageStore::open(":memory:").unwrap();
    let tid = "77889901".to_string();
    store
        .upsert_thread(&StoredThread {
            thread_id: tid.clone(),
            name: "Nhóm Test".to_string(),
            is_group: true,
            last_ts: 1_797_400_100_000,
            vanish_duration_sec: 0,
            vanish_started_at_sec: 0,
            last_read_msg_id: String::new(),
        })
        .unwrap();

    let gid = "GEV3A74L9SPAV5RNP1DI4QD316PS5AO0".to_string();
    store
        .upsert_message(&StoredMessage {
            msg_id: "m_upgrade".to_string(),
            thread_id: tid.clone(),
            sender_id: gid.clone(),
            sender_name: gid,
            text: "Dạ em có".to_string(),
            msg_type: "chat.text".to_string(),
            ts: 1_797_400_100_000,
            is_outgoing: false,
            raw_json: String::new(),
        })
        .unwrap();

    store
        .upsert_message(&StoredMessage {
            msg_id: "m_upgrade".to_string(),
            thread_id: tid.clone(),
            sender_id: "84777888999".to_string(),
            sender_name: "Trần Hưng".to_string(),
            text: "Dạ em có".to_string(),
            msg_type: "chat.text".to_string(),
            ts: 1_797_400_100_000,
            is_outgoing: false,
            raw_json: String::new(),
        })
        .unwrap();

    let mut threads = vec![Thread {
        id: tid,
        name: "Nhóm Test".to_string(),
        is_group: true,
        ..Default::default()
    }];
    store.hydrate_threads(&mut threads, 50).unwrap();
    let msg = &threads[0].messages[0];
    assert_eq!(msg.sender, "Trần Hưng");
    assert_eq!(
        zalo_rust::chat::sidebar_sender_id(msg).as_deref(),
        Some("84777888999")
    );
}

#[test]
fn merge_thread_into_upgrades_opaque_sender_and_missing_wire_uid() {
    let gid = "SNPCFKPPLG206ERVCG8A9SI92Q6UGBO0";
    let mut target = Thread {
        id: "77889902".to_string(),
        name: "Nhóm Merge".to_string(),
        is_group: true,
        messages: vec![ChatMessage {
            id: "m_merge".to_string(),
            sender: gid.to_string(),
            text: "Tin nhắn cũ".to_string(),
            ts: 1_797_400_100_000,
            is_outgoing: false,
            ..Default::default()
        }],
        ..Default::default()
    };
    let mut resolved = ChatMessage {
        id: "m_merge".to_string(),
        sender: "Nguyễn Lan".to_string(),
        text: "Tin nhắn cũ".to_string(),
        ts: 1_797_400_100_000,
        is_outgoing: false,
        ..Default::default()
    };
    resolved.wire_ref.sender = Some(serde_json::json!("84555666777"));
    let incoming = Thread {
        id: "77889902".to_string(),
        name: "Nhóm Merge".to_string(),
        is_group: true,
        messages: vec![resolved],
        ..Default::default()
    };

    zalo_rust::chat::merge_thread_into(&mut target, incoming, false);
    assert_eq!(target.messages.len(), 1);
    assert_eq!(target.messages[0].sender, "Nguyễn Lan");
    assert_eq!(
        zalo_rust::chat::sidebar_sender_id(&target.messages[0]).as_deref(),
        Some("84555666777")
    );
}