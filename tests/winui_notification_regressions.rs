#![cfg(windows)]

use zalo_rust::chat::{merge_previews_for_account, ChatMessage, Thread};
use zalo_rust::winui::{live_toast_message, live_toast_title};

#[test]
fn live_chat_toast_does_not_require_unread_metadata() {
    let mut threads = Vec::new();
    merge_previews_for_account(
        &mut threads,
        &serde_json::json!({"data": {"msgs": [{
            "msgId": "1001", "cliMsgId": "1735000000000", "uidFrom": "888888888888888888",
            "idTo": "769390114667130285", "msgType": "chat.text",
            "content": "Tin nhắn mới", "ts": 1_735_000_000_000_i64
        }]}}),
        Some("769390114667130285"),
    );
    let incoming = &threads[0];
    assert!(incoming.unread.unread_ids.is_empty());
    assert_eq!(
        live_toast_message(incoming, None).map(|m| m.id.as_str()),
        Some("1001")
    );

    let mut existing = Thread::default();
    existing.unread.advance_seen("1000");
    assert!(live_toast_message(incoming, Some(&existing)).is_some());
    existing.unread.advance_seen("1001");
    assert!(live_toast_message(incoming, Some(&existing)).is_none());
}

#[test]
fn live_chat_toast_skips_known_and_silent_messages() {
    let message = ChatMessage {
        id: "1001".into(),
        ts: 1_735_000_000_000,
        ..Default::default()
    };
    let mut incoming = Thread {
        messages: vec![message.clone()],
        ..Default::default()
    };
    let mut existing = incoming.clone();
    assert!(live_toast_message(&incoming, Some(&existing)).is_none());
    existing.messages.clear();
    existing.presentation.last_message_id = message.id.clone();
    assert!(live_toast_message(&incoming, Some(&existing)).is_none());
    existing.presentation.last_message_id.clear();
    existing.presentation.last_message_ts = message.ts + 1;
    assert!(live_toast_message(&incoming, Some(&existing)).is_none());

    incoming.messages[0].is_outgoing = true;
    assert!(live_toast_message(&incoming, None).is_none());
    incoming.messages[0].is_outgoing = false;
    incoming.messages[0].kind = zalo_rust::message_model::MessageKind::System;
    assert!(live_toast_message(&incoming, None).is_none());
    incoming.messages[0] = message;
    incoming.messages[0].unread_policy = zalo_rust::message_model::UnreadPolicy::from_raw(
        &serde_json::json!({"paramsExt": {"countUnread": 0}}),
    );
    assert!(live_toast_message(&incoming, None).is_none());
}

#[test]
fn direct_toast_uses_contact_or_message_name_instead_of_generated_id() {
    let mut incoming = Thread {
        id: "4311722283055730356".into(),
        name: "Người dùng 4311722283055730356".into(),
        ..Default::default()
    };
    let mut existing = incoming.clone();
    existing.name = "  Minh Anh  ".into();
    existing.presentation.contact_name = true;
    let mut message = ChatMessage {
        sender: incoming.id.clone(),
        ..Default::default()
    };
    assert_eq!(
        live_toast_title(&incoming, Some(&existing), &message),
        Some("Minh Anh")
    );
    assert_eq!(live_toast_title(&incoming, None, &message), None);

    message.sender = "Anh Nguyễn".into();
    assert_eq!(
        live_toast_title(&incoming, None, &message),
        Some("Anh Nguyễn")
    );
    incoming.name = "Tên hồ sơ".into();
    assert_eq!(
        live_toast_title(&incoming, Some(&existing), &message),
        Some("Minh Anh")
    );
}

#[test]
fn group_toast_does_not_use_the_sender_as_the_group_name() {
    let mut incoming = Thread {
        id: "42".into(),
        name: "Nhóm 42".into(),
        is_group: true,
        ..Default::default()
    };
    let message = ChatMessage {
        sender: "Minh Anh".into(),
        ..Default::default()
    };
    assert_eq!(live_toast_title(&incoming, None, &message), None);
    incoming.name = "Nhóm học".into();
    assert_eq!(
        live_toast_title(&incoming, None, &message),
        Some("Nhóm học")
    );
}
