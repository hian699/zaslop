use serde_json::json;
use zalo_rust::chat::{
    build_native_video_forward_params, extract_async_upload_controls, parse_chat_message,
    probe_mp4_metadata, video_upload_endpoints, AsyncUploadDone, ChatMessage, ContactCardData,
    NativeVideoForward, Thread,
};
use zalo_rust::message_model::MessageKind;
use zalo_rust::store::{MessageStore, StoredMessage};

fn mp4_box(fourcc: &[u8; 4], payload: &[u8]) -> Vec<u8> {
    let total = (8 + payload.len()) as u32;
    let mut out = Vec::with_capacity(total as usize);
    out.extend_from_slice(&total.to_be_bytes());
    out.extend_from_slice(fourcc);
    out.extend_from_slice(payload);
    out
}

fn build_synthetic_moov(
    timescale: u32,
    duration: u32,
    width: u32,
    height: u32,
    matrix: [i32; 9],
) -> Vec<u8> {
    let mut mvhd = vec![0u8; 100];
    mvhd[12..16].copy_from_slice(&timescale.to_be_bytes());
    mvhd[16..20].copy_from_slice(&duration.to_be_bytes());

    let mut tkhd = vec![0u8; 84];
    for (i, val) in matrix.iter().enumerate() {
        let off = 40 + i * 4;
        tkhd[off..off + 4].copy_from_slice(&(*val as u32).to_be_bytes());
    }
    tkhd[76..80].copy_from_slice(&(width << 16).to_be_bytes());
    tkhd[80..84].copy_from_slice(&(height << 16).to_be_bytes());

    let trak = mp4_box(b"trak", &mp4_box(b"tkhd", &tkhd));
    let mut moov_payload = mp4_box(b"mvhd", &mvhd);
    moov_payload.extend_from_slice(&trak);
    mp4_box(b"moov", &moov_payload)
}

#[test]
fn video_upload_endpoints_match_zalo_pc_table() {
    assert_eq!(
        video_upload_endpoints(false),
        ("/api/message/video/file/upload", "/api/message/video/thumb/upload", 2)
    );
    assert_eq!(
        video_upload_endpoints(true),
        ("/api/group/video/file/upload", "/api/group/video/thumb/upload", 11)
    );
}

#[test]
fn extract_async_upload_controls_handles_photo_success_and_video_done() {
    let payload = json!({
        "controls": [
            {
                "content": {
                    "act_type": "photo_success",
                    "photoId": "112233",
                    "data": {
                        "org": "https://cdn.zalo/thumb/org.jpg",
                        "hd": "https://cdn.zalo/thumb/hd.jpg",
                        "thumb": "https://cdn.zalo/thumb/small.jpg"
                    }
                }
            },
            {
                "content": {
                    "act_type": "photo_success",
                    "fileId": 445566_u64,
                    "data": "{\"hdUrl\":\"https://cdn.zalo/thumb/hd2.jpg\"}"
                }
            },
            {
                "content": {
                    "act_type": "video_done",
                    "fileId": "778899",
                    "data": { "url": "https://cdn.zalo/video/clip.mp4" }
                }
            }
        ]
    });

    assert_eq!(
        extract_async_upload_controls(&payload),
        vec![
            AsyncUploadDone {
                file_id: "112233".into(),
                primary_url: "https://cdn.zalo/thumb/org.jpg".into(),
                aac_url: None,
            },
            AsyncUploadDone {
                file_id: "445566".into(),
                primary_url: "https://cdn.zalo/thumb/hd2.jpg".into(),
                aac_url: None,
            },
            AsyncUploadDone {
                file_id: "778899".into(),
                primary_url: "https://cdn.zalo/video/clip.mp4".into(),
                aac_url: None,
            },
        ]
    );
}

#[test]
fn native_video_forward_params_match_pc_contract_for_dm_and_group() {
    let dm = build_native_video_forward_params(&NativeVideoForward {
        clean_target: "12345678",
        is_group: false,
        client_id: 1_797_843_711_000,
        imei: "imei-test",
        video_url: "https://video.dlmd.me/clip.mp4",
        thumb_url: "https://cdn.zalo/thumb.jpg",
        duration_ms: 0,
        width: 0,
        height: 0,
        file_size: 4096,
        caption: "  Xem ne  ",
    });
    assert_eq!(dm["toId"], "12345678");
    assert!(dm.get("grid").is_none());
    assert_eq!(dm["msgType"], 5);
    assert_eq!(dm["zsource"], 704);
    assert_eq!(dm["clientId"], "1797843711000");
    let info: serde_json::Value =
        serde_json::from_str(dm["msgInfo"].as_str().unwrap_or("")).expect("valid msgInfo JSON");
    assert_eq!(info["videoUrl"], "https://video.dlmd.me/clip.mp4");
    assert_eq!(info["thumbUrl"], "https://cdn.zalo/thumb.jpg");
    assert_eq!(info["duration"], 1);
    assert_eq!(info["width"], 1);
    assert_eq!(info["height"], 1);
    assert_eq!(info["fileSize"], 4096);
    assert_eq!(info["videoRotation"], 0);
    assert_eq!(info["title"], "Xem ne");
    let props_str = info["properties"]
        .as_str()
        .expect("properties must be serialized as a JSON string");
    let props: serde_json::Value =
        serde_json::from_str(props_str).expect("properties must be valid JSON");
    assert_eq!(props["type"], 1003);

    let grp = build_native_video_forward_params(&NativeVideoForward {
        clean_target: "987654321",
        is_group: true,
        client_id: 1_797_843_712_000,
        imei: "imei-test",
        video_url: "https://video.dlmd.me/group.mp4",
        thumb_url: "https://cdn.zalo/gthumb.jpg",
        duration_ms: 15_500,
        width: 720,
        height: 1280,
        file_size: 99_000,
        caption: "",
    });
    assert_eq!(grp["grid"], "987654321");
    assert_eq!(grp["visibility"], 0);
    assert_eq!(grp["msgType"], 5);
    let grp_info: serde_json::Value =
        serde_json::from_str(grp["msgInfo"].as_str().unwrap_or("")).expect("valid group msgInfo");
    assert_eq!(grp_info["duration"], 15_500);
    assert_eq!(grp_info["width"], 720);
    assert_eq!(grp_info["height"], 1280);
}

#[test]
fn probe_mp4_metadata_swaps_dimensions_on_portrait_rotation_matrix() {
    let identity = [1 << 16, 0, 0, 0, 1 << 16, 0, 0, 0, 1 << 30];
    let landscape = build_synthetic_moov(1000, 12_500, 1920, 1080, identity);
    assert_eq!(probe_mp4_metadata(&landscape), Some((12_500, 1920, 1080)));

    let rot90 = [0, 1 << 16, 0, -(1 << 16), 0, 0, 0, 0, 1 << 30];
    let portrait = build_synthetic_moov(1000, 8_000, 1920, 1080, rot90);
    assert_eq!(probe_mp4_metadata(&portrait), Some((8_000, 1080, 1920)));
}

#[test]
fn video_sqlite_roundtrip_preserves_kind_dimensions_duration_and_size() {
    let mut store = MessageStore::open(":memory:").expect("open in-memory store");
    let tid = "111222333".to_string();
    let video = ChatMessage {
        id: "vid_1".into(),
        sender: "Tôi".into(),
        text: "[Video]".into(),
        is_outgoing: true,
        ts: 1_797_843_720_000,
        kind: MessageKind::Video,
        link_url: Some("https://video.dlmd.me/v1.mp4".into()),
        link_thumb: Some("https://cdn.zalo/v1.jpg".into()),
        link_title: Some("Video".into()),
        link_src: Some("Video Zalo".into()),
        media_size: Some([720, 1280]),
        history_source: Some(json!({
            "duration": 15000,
            "fileSize": 2048000,
        })),
        ..Default::default()
    };
    let mut sm = StoredMessage::from(&video);
    sm.thread_id = tid.clone();
    assert_eq!(sm.msg_type, "chat.video.msg");
    store.upsert_message(&sm).expect("upsert video message");

    let mut threads = vec![Thread {
        id: tid.clone(),
        name: "Test".into(),
        ..Default::default()
    }];
    store.hydrate_threads(&mut threads, 50).expect("hydrate");
    let loaded = threads[0]
        .messages
        .iter()
        .find(|m| m.id == "vid_1")
        .expect("video message loaded");
    assert_eq!(loaded.kind, MessageKind::Video);
    assert_eq!(loaded.media_size, Some([720, 1280]));
    assert_eq!(loaded.link_thumb.as_deref(), Some("https://cdn.zalo/v1.jpg"));
    assert_eq!(loaded.link_url.as_deref(), Some("https://video.dlmd.me/v1.mp4"));
    let src = loaded.history_source.as_ref().expect("history_source restored");
    assert_eq!(src["duration"], 15000);
    assert_eq!(src["fileSize"], 2048000);
}

#[test]
fn parse_chat_message_extracts_personal_and_oa_contact_cards() {
    let personal_wire = json!({
        "msgId": "c_1",
        "msgType": "chat.recommended",
        "uidFrom": "0",
        "ts": "1797843711000",
        "content": {
            "action": "recommened.user",
            "title": "Nhật Anh",
            "thumb": "https://s120-ava-talk.zadn.vn/1/avatar.jpg",
            "href": "https://zaloapp.com/qr/p/nhatanh",
            "params": "595722310",
            "description": "{\"phone\":\"0379697687\",\"caption\":\"0379697687\",\"qrCodeUrl\":\"https://qr-talk.zdn.vn/36/595722310/e4c6c1d7189ff1c1a88e.jpg\"}"
        }
    });
    let cm = parse_chat_message(&personal_wire).expect("parse personal contact card");
    assert_eq!(cm.kind, MessageKind::Contact);
    assert_eq!(cm.text, "[Danh thiếp] Nhật Anh");
    assert!(cm.link_desc.is_none());
    let card = cm.contact_card.expect("structured contact card");
    assert_eq!(card.user_id, "595722310");
    assert_eq!(card.display_name, "Nhật Anh");
    assert_eq!(card.phone.as_deref(), Some("0379697687"));
    assert_eq!(
        card.avatar_url.as_deref(),
        Some("https://s120-ava-talk.zadn.vn/1/avatar.jpg")
    );
    assert_eq!(
        card.qr_code_url.as_deref(),
        Some("https://qr-talk.zdn.vn/36/595722310/e4c6c1d7189ff1c1a88e.jpg")
    );
    assert!(!card.is_oa);

    let oa_wire = json!({
        "msgId": "c_2",
        "msgType": "chat.recommended",
        "uidFrom": "123",
        "ts": "1797843712000",
        "content": {
            "action": "recommened.oa",
            "title": "Zalo OA Demo",
            "thumb": "http://s120-ava-talk.zadn.vn/oa/avatar.jpg",
            "params": "99887766",
            "description": "{\"oaShortLink\":\"zalo.me/demo-oa\",\"qrCodeUrl\":\"http://qr-talk.zdn.vn/oa/code.jpg\"}"
        }
    });
    let oa_cm = parse_chat_message(&oa_wire).expect("parse OA contact card");
    assert_eq!(oa_cm.kind, MessageKind::Contact);
    let oa_card = oa_cm.contact_card.expect("structured OA card");
    assert!(oa_card.is_oa);
    assert_eq!(oa_card.oa_short_link.as_deref(), Some("zalo.me/demo-oa"));
    assert_eq!(
        oa_card.avatar_url.as_deref(),
        Some("https://s120-ava-talk.zadn.vn/oa/avatar.jpg")
    );
    assert_eq!(
        oa_card.qr_code_url.as_deref(),
        Some("https://qr-talk.zdn.vn/oa/code.jpg")
    );
}

#[test]
fn resolved_contact_card_hydrates_legacy_rows_and_skips_tombstones() {
    let legacy = ChatMessage {
        id: "legacy_c1".into(),
        sender: "Tôi".into(),
        text: "0379697687".into(),
        is_outgoing: true,
        kind: MessageKind::Link,
        link_title: Some("Nhật Anh".into()),
        link_url: Some("https://zaloapp.com/qr/p/nhatanh".into()),
        link_desc: Some("{\"phone\":\"0379697687\",\"caption\":\"0379697687\",\"qrCodeUrl\":\"https://qr-talk.zdn.vn/36/595722310/code.jpg\"}".into()),
        link_thumb: Some("https://s120-ava-talk.zadn.vn/1/avatar.jpg".into()),
        ..Default::default()
    };
    let card = legacy
        .resolved_contact_card()
        .expect("legacy contact card must hydrate");
    assert_eq!(card.display_name, "Nhật Anh");
    assert_eq!(card.phone.as_deref(), Some("0379697687"));
    assert_eq!(
        card.qr_code_url.as_deref(),
        Some("https://qr-talk.zdn.vn/36/595722310/code.jpg")
    );
    assert_eq!(
        card.avatar_url.as_deref(),
        Some("https://s120-ava-talk.zadn.vn/1/avatar.jpg")
    );

    let recalled = ChatMessage {
        text: "[Tin nhắn đã thu hồi]".into(),
        contact_card: Some(card),
        ..legacy.clone()
    };
    assert!(recalled.resolved_contact_card().is_none());
}

#[test]
fn contact_card_sqlite_roundtrip_and_legacy_row_upgrade() {
    let mut store = MessageStore::open(":memory:").expect("open in-memory store");
    let tid = "555666777".to_string();

    let structured = ChatMessage {
        id: "cc_new".into(),
        sender: "Tôi".into(),
        text: "[Danh thiếp] Nhật Anh".into(),
        is_outgoing: true,
        ts: 1_797_843_730_000,
        kind: MessageKind::Contact,
        contact_card: Some(ContactCardData {
            user_id: "595722310".into(),
            display_name: "Nhật Anh".into(),
            phone: Some("0379697687".into()),
            oa_short_link: None,
            avatar_url: Some("https://s120-ava-talk.zadn.vn/1/ava.jpg".into()),
            qr_code_url: Some("https://qr-talk.zdn.vn/36/595722310/qr.jpg".into()),
            href: Some("https://zaloapp.com/qr/p/nhatanh".into()),
            is_oa: false,
        }),
        ..Default::default()
    };
    let mut sm_new = StoredMessage::from(&structured);
    sm_new.thread_id = tid.clone();
    assert_eq!(sm_new.msg_type, "chat.contact");
    store.upsert_message(&sm_new).expect("upsert structured card");

    let legacy_row = StoredMessage {
        msg_id: "cc_legacy".into(),
        thread_id: tid.clone(),
        sender_id: "0".into(),
        sender_name: "Tôi".into(),
        is_outgoing: true,
        msg_type: "chat.recommended".into(),
        text: "0379697687".into(),
        ts: 1_797_843_731_000,
        raw_json: json!({
            "link_title": "Nhật Anh",
            "link_url": "https://zaloapp.com/qr/p/nhatanh",
            "link_desc": "{\"phone\":\"0379697687\",\"caption\":\"0379697687\",\"qrCodeUrl\":\"https://qr-talk.zdn.vn/36/595722310/legacy.jpg\"}",
            "link_thumb": "https://s120-ava-talk.zadn.vn/1/legacy.jpg"
        })
        .to_string(),
    };
    store.upsert_message(&legacy_row).expect("upsert legacy row");

    let mut threads = vec![Thread {
        id: tid.clone(),
        name: "Test".into(),
        ..Default::default()
    }];
    store.hydrate_threads(&mut threads, 50).expect("hydrate");

    let loaded_new = threads[0]
        .messages
        .iter()
        .find(|m| m.id == "cc_new")
        .expect("structured card loaded");
    assert_eq!(loaded_new.kind, MessageKind::Contact);
    assert_eq!(loaded_new.contact_card, structured.contact_card);

    let loaded_legacy = threads[0]
        .messages
        .iter()
        .find(|m| m.id == "cc_legacy")
        .expect("legacy card loaded");
    assert_eq!(loaded_legacy.kind, MessageKind::Contact);
    assert_eq!(loaded_legacy.text, "[Danh thiếp] Nhật Anh");
    assert!(loaded_legacy.link_desc.is_none());
    let upgraded = loaded_legacy.contact_card.as_ref().expect("upgraded contact card");
    assert_eq!(upgraded.display_name, "Nhật Anh");
    assert_eq!(upgraded.phone.as_deref(), Some("0379697687"));
    assert_eq!(
        upgraded.qr_code_url.as_deref(),
        Some("https://qr-talk.zdn.vn/36/595722310/legacy.jpg")
    );
}
