use serde_json::json;
use zalo_rust::chat::{apply_board_topics, parse_board_topics, ChatMessage};

#[test]
fn parses_direct_and_group_pin_lists() {
    let direct = json!({"error_code": 0, "data": {
        "version": 5,
        "topics": [{"id": "a", "type": 2, "params": "{\"global_msg_id\":42,\"client_msg_id\":\"99\",\"title\":\"  Tin nhắn cũ  \"}"}]
    }});
    let group = json!({"error_code": 0, "data": {
        "boardVersion": 9,
        "items": [
            {"topicId": 7, "topicType": "2", "params": {"global_msg_id": "123", "client_msg_id": 99, "title": "Tin nhóm"}},
            {"id": "note", "type": 0, "params": {"title": "Ghi chú"}}
        ]
    }});

    let direct = parse_board_topics(&direct).unwrap();
    assert_eq!(direct.len(), 1);
    assert_eq!(direct[0].id, "a");
    assert_eq!(direct[0].server_message_id.as_deref(), Some("42"));
    assert_eq!(direct[0].client_message_id.as_deref(), Some("99"));
    assert_eq!(direct[0].title, "Tin nhắn cũ");

    let group = parse_board_topics(&group).unwrap();
    assert_eq!(group.len(), 1);
    assert_eq!(group[0].id, "7");
    assert_eq!(group[0].server_message_id.as_deref(), Some("123"));
    assert_eq!(group[0].title, "Tin nhóm");
}

#[test]
fn distinguishes_an_empty_pin_list_from_an_invalid_snapshot() {
    for valid in [
        json!({"error_code": 0, "data": {"topics": []}}),
        json!({"error_code": "0", "data": "{\"items\":[]}"}),
        json!({"data": {"items": [{"id": "poll", "type": 3}]}}),
    ] {
        assert!(parse_board_topics(&valid).unwrap().is_empty(), "{valid}");
    }
    for invalid in [
        json!({"error_code": "114", "data": {"topics": []}}),
        json!({"data": {"version": 1}}),
        json!({"data": {"items": null}}),
        json!({"data": {"topics": [{}]}}),
        json!({"data": {"items": [{"type": 2, "params": {}}]}}),
        json!({"data": {"items": [{"id": "a", "type": "bad"}]}}),
        json!({"data": {"topics": [{"id": "a", "type": 2, "params": "bad JSON"}]}}),
    ] {
        assert!(parse_board_topics(&invalid).is_err(), "{invalid}");
    }
}

#[test]
fn reapplies_a_pin_after_history_load_and_clears_it_after_remote_unpin() {
    let pins = parse_board_topics(&json!({"data": {"topics": [
        {"id": "old-pin", "type": 2, "params": {"global_msg_id": "73", "title": "Old message"}}
    ]}}))
    .unwrap();
    let mut messages = Vec::new();
    assert!(!apply_board_topics(&mut messages, &pins));
    messages.push(ChatMessage {
        id: "73".into(),
        ..Default::default()
    });
    assert!(apply_board_topics(&mut messages, &pins));
    assert!(messages[0].is_pinned);
    assert_eq!(messages[0].board_topic_id, "old-pin");
    assert!(!apply_board_topics(&mut messages, &pins));
    assert!(apply_board_topics(&mut messages, &[]));
    assert!(!messages[0].is_pinned);
    assert!(messages[0].board_topic_id.is_empty());
}

#[test]
fn board_references_prefer_server_ids_and_do_not_pin_ambiguous_client_ids() {
    let mut messages = vec![
        ChatMessage {
            id: "73".into(),
            client_message_id: "42".into(),
            ..Default::default()
        },
        ChatMessage {
            id: "74".into(),
            client_message_id: "42".into(),
            ..Default::default()
        },
    ];
    let snapshot = |params| {
        parse_board_topics(&json!({"data": {"items": [
            {"id": "a", "type": 2, "params": params}
        ]}}))
        .unwrap()
    };
    let pins = snapshot(json!({"global_msg_id": "74", "client_msg_id": "42"}));
    assert!(apply_board_topics(&mut messages, &pins));
    assert!(!messages[0].is_pinned);
    assert!(messages[1].is_pinned);
    for pins in [
        snapshot(json!({"client_msg_id": "42"})),
        snapshot(json!({"global_msg_id": "75", "client_msg_id": "42"})),
    ] {
        apply_board_topics(&mut messages, &pins);
        assert!(messages.iter().all(|m| !m.is_pinned));
    }
}
