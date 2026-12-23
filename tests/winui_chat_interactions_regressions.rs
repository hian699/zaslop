#![cfg(windows)]

use std::time::{Duration, Instant};

use serde_json::json;
use zalo_rust::chat::{BoardTopic, ChatMessage, SidebarMember, SidebarPresentation, Thread};
use zalo_rust::winui::{
    compute_transcript_jump_offset, format_typing_indicator_label, is_all_mention_token,
    next_timer_delay, record_live_incoming_unread, resolve_mention_user_profile,
    resolve_message_sender_profile, resolve_pinned_items, PinnedMessageItem, TimerNeeds,
};

fn member(id: &str, name: &str) -> SidebarMember {
    SidebarMember {
        id: id.to_owned(),
        name: name.to_owned(),
        avatar: None,
        role: String::new(),
    }
}

#[test]
fn resolve_message_sender_profile_covers_dm_group_oa_cloud_and_unsafe_ids() {
    let own = "900001";
    let friend_thread = Thread {
        id: "123456".into(),
        name: "Nguyễn An".into(),
        ..Default::default()
    };
    let incoming_dm = ChatMessage {
        id: "m1".into(),
        sender: "Nguyễn An".into(),
        ..Default::default()
    };
    assert_eq!(
        resolve_message_sender_profile(&friend_thread, &[], own, &incoming_dm, "Nguyễn An"),
        Some(("123456".into(), "Nguyễn An".into()))
    );

    let cloud_thread = Thread {
        id: own.into(),
        name: "Cloud của tôi".into(),
        ..Default::default()
    };
    assert_eq!(
        resolve_message_sender_profile(&cloud_thread, &[], own, &incoming_dm, "Cloud của tôi"),
        None
    );

    let oa_thread = Thread {
        id: "0".into(),
        name: "Zalo".into(),
        presentation: SidebarPresentation {
            is_oa: Some(true),
            ..Default::default()
        },
        ..Default::default()
    };
    assert_eq!(
        resolve_message_sender_profile(&oa_thread, &[], own, &incoming_dm, "Zalo"),
        None
    );

    let group_thread = Thread {
        id: "888888".into(),
        name: "Nhóm thử".into(),
        is_group: true,
        presentation: SidebarPresentation {
            members: vec![member("234567", "Trần Bình")],
            ..Default::default()
        },
        ..Default::default()
    };

    let mut wire_msg = ChatMessage {
        id: "m2".into(),
        sender: "Bình".into(),
        ..Default::default()
    };
    wire_msg.wire_ref.sender = Some(json!("234567"));
    assert_eq!(
        resolve_message_sender_profile(&group_thread, &[], own, &wire_msg, "Trần Bình"),
        Some(("234567".into(), "Trần Bình".into()))
    );

    let hist_msg = ChatMessage {
        id: "m3".into(),
        sender: "Bình".into(),
        history_source: Some(json!({"senderId": "234567"})),
        ..Default::default()
    };
    assert_eq!(
        resolve_message_sender_profile(&group_thread, &[], own, &hist_msg, "Trần Bình"),
        Some(("234567".into(), "Trần Bình".into()))
    );

    let name_only_msg = ChatMessage {
        id: "m4".into(),
        sender: "trần bình".into(),
        ..Default::default()
    };
    assert_eq!(
        resolve_message_sender_profile(&group_thread, &[], own, &name_only_msg, "trần bình"),
        Some(("234567".into(), "trần bình".into()))
    );

    let friend_fallback = Thread {
        id: "345678".into(),
        name: "Lê Chi".into(),
        ..Default::default()
    };
    let friend_msg = ChatMessage {
        id: "m5".into(),
        sender: "Lê Chi".into(),
        ..Default::default()
    };
    assert_eq!(
        resolve_message_sender_profile(
            &group_thread,
            &[friend_fallback],
            own,
            &friend_msg,
            "Lê Chi"
        ),
        Some(("345678".into(), "Lê Chi".into()))
    );

    let unsafe_member_group = Thread {
        id: "888889".into(),
        name: "Nhóm lỗi".into(),
        is_group: true,
        presentation: SidebarPresentation {
            members: vec![member("../bad", "Người lạ")],
            ..Default::default()
        },
        ..Default::default()
    };
    let unsafe_msg = ChatMessage {
        id: "m6".into(),
        sender: "Người lạ".into(),
        ..Default::default()
    };
    assert_eq!(
        resolve_message_sender_profile(&unsafe_member_group, &[], own, &unsafe_msg, "Người lạ"),
        None
    );
}

#[test]
fn resolve_pinned_items_preserves_ids_and_deduplicates_topics() {
    let thread = Thread {
        id: "g1".into(),
        is_group: true,
        messages: vec![
            ChatMessage {
                id: "m1".into(),
                sender: "An".into(),
                text: "  Tin ghim một  ".into(),
                is_pinned: true,
                board_topic_id: "t1".into(),
                ..Default::default()
            },
            ChatMessage {
                id: String::new(),
                client_message_id: "c2".into(),
                sender: "Bình".into(),
                text: "Tin ghim theo client id".into(),
                is_pinned: false,
                ..Default::default()
            },
        ],
        ..Default::default()
    };
    let topics = vec![
        BoardTopic {
            id: "t1".into(),
            server_message_id: Some("m1".into()),
            client_message_id: None,
            title: "Trùng với m1".into(),
        },
        BoardTopic {
            id: "t2".into(),
            server_message_id: None,
            client_message_id: Some("c2".into()),
            title: "Trùng với c2".into(),
        },
        BoardTopic {
            id: "t3".into(),
            server_message_id: Some("m999".into()),
            client_message_id: Some("c999".into()),
            title: "Chưa tải trong lịch sử".into(),
        },
        BoardTopic {
            id: "t4".into(),
            server_message_id: None,
            client_message_id: Some("c888".into()),
            title: String::new(),
        },
    ];

    let items = resolve_pinned_items(&thread, &topics, 80);
    assert_eq!(
        items,
        vec![
            PinnedMessageItem {
                preview: "An: Tin ghim một".into(),
                message_id: Some("m1".into()),
            },
            PinnedMessageItem {
                preview: "Bình: Tin ghim theo client id".into(),
                message_id: Some("c2".into()),
            },
            PinnedMessageItem {
                preview: "Chưa tải trong lịch sử".into(),
                message_id: Some("m999".into()),
            },
            PinnedMessageItem {
                preview: "[Tin nhắn]".into(),
                message_id: Some("c888".into()),
            },
        ]
    );
}

#[test]
fn compute_transcript_jump_offset_centers_and_clamps_safely() {
    assert_eq!(
        compute_transcript_jump_offset(0, 0.0, 60.0, 500.0, 2000.0),
        0.0
    );
    let mid = compute_transcript_jump_offset(10, 900.0, 80.0, 500.0, 2000.0);
    assert!((mid - 704.0).abs() < 1e-6, "unexpected mid offset: {mid}");
    assert_eq!(
        compute_transcript_jump_offset(40, 1950.0, 60.0, 500.0, 2000.0),
        1500.0
    );
    assert_eq!(
        compute_transcript_jump_offset(5, 200.0, 60.0, 600.0, 400.0),
        0.0
    );
    assert_eq!(
        compute_transcript_jump_offset(5, f64::NAN, 60.0, 500.0, 2000.0),
        0.0
    );
    assert_eq!(
        compute_transcript_jump_offset(5, 200.0, f64::INFINITY, 500.0, 2000.0),
        0.0
    );
}

#[test]
fn resolve_mention_user_profile_handles_all_utf16_members_and_fallbacks() {
    assert!(is_all_mention_token("@All"));
    assert!(is_all_mention_token("@tất cả"));
    assert!(is_all_mention_token("@Tat ca"));
    assert!(!is_all_mention_token("@Nguyễn An"));

    let own_uin = "900001";
    let own_name = "Hian Dev";
    let group_thread = Thread {
        id: "g100".into(),
        name: "Team".into(),
        is_group: true,
        presentation: SidebarPresentation {
            members: vec![member("111222", "Nguyễn Đăng An")],
            ..Default::default()
        },
        ..Default::default()
    };

    let mention_text = "😀 @Nguyễn Đăng An xem nhé";
    let start_utf16 = mention_text.encode_utf16().take_while(|&u| u != b'@' as u16).count();
    let len_utf16 = "@Nguyễn Đăng An".encode_utf16().count();
    let mut wire_msg = ChatMessage {
        id: "m10".into(),
        text: mention_text.into(),
        ..Default::default()
    };
    wire_msg.wire_ref.fields.insert(
        "mentions".into(),
        json!([
            {"uid": "-1", "pos": 0, "len": 4},
            {"uid": "111222", "pos": start_utf16, "len": len_utf16}
        ]),
    );
    assert_eq!(
        resolve_mention_user_profile(
            &group_thread,
            &[],
            own_uin,
            own_name,
            &wire_msg,
            mention_text,
            "@All"
        ),
        None
    );
    assert_eq!(
        resolve_mention_user_profile(
            &group_thread,
            &[],
            own_uin,
            own_name,
            &wire_msg,
            mention_text,
            "@Nguyễn Đăng An"
        ),
        Some(("111222".into(), "Nguyễn Đăng An".into()))
    );

    let mut all_only_msg = ChatMessage {
        id: "m11".into(),
        text: "@Nguyễn Đăng An xin chào".into(),
        ..Default::default()
    };
    all_only_msg.wire_ref.fields.insert(
        "mentions".into(),
        json!([{"uid": "-1", "pos": 0, "len": "@Nguyễn Đăng An".encode_utf16().count()}]),
    );
    let empty_group = Thread {
        id: "g101".into(),
        is_group: true,
        ..Default::default()
    };
    assert_eq!(
        resolve_mention_user_profile(
            &empty_group,
            &[],
            own_uin,
            own_name,
            &all_only_msg,
            "@Nguyễn Đăng An xin chào",
            "@Nguyễn Đăng An"
        ),
        None
    );

    let mut resolved_map_msg = ChatMessage {
        id: "m12".into(),
        text: "@Lan ơi".into(),
        ..Default::default()
    };
    resolved_map_msg
        .resolved_mention_uids
        .insert("@lan".into(), "333444".into());
    assert_eq!(
        resolve_mention_user_profile(
            &empty_group,
            &[],
            own_uin,
            own_name,
            &resolved_map_msg,
            "@Lan ơi",
            "@Lan"
        ),
        Some(("333444".into(), "Lan".into()))
    );

    let dm_thread = Thread {
        id: "555666".into(),
        name: "Phạm Mai".into(),
        ..Default::default()
    };
    let dm_msg = ChatMessage {
        id: "m13".into(),
        text: "@Phạm Mai @Hian Dev".into(),
        ..Default::default()
    };
    assert_eq!(
        resolve_mention_user_profile(
            &dm_thread,
            &[],
            own_uin,
            own_name,
            &dm_msg,
            &dm_msg.text,
            "@Phạm Mai"
        ),
        Some(("555666".into(), "Phạm Mai".into()))
    );
    assert_eq!(
        resolve_mention_user_profile(
            &dm_thread,
            &[],
            own_uin,
            own_name,
            &dm_msg,
            &dm_msg.text,
            "@Hian Dev"
        ),
        Some((own_uin.into(), own_name.into()))
    );
}

#[test]
fn timer_schedules_highlight_expiration() {
    let now = Instant::now();
    assert_eq!(
        next_timer_delay(
            now,
            TimerNeeds {
                highlight_expires_at: Some(now + Duration::from_millis(600)),
                ..TimerNeeds::default()
            }
        ),
        Some(Duration::from_millis(600))
    );
    assert_eq!(
        next_timer_delay(
            now,
            TimerNeeds {
                highlight_expires_at: Some(now),
                ..TimerNeeds::default()
            }
        ),
        Some(Duration::from_millis(50))
    );
}

#[test]
fn live_incoming_unread_marks_badge_for_background_and_inactive_threads() {
    use std::collections::HashSet;

    let own = "900001";
    let mut thread = Thread {
        id: "555666".into(),
        name: "Lê Nhựt Anh".into(),
        ..Default::default()
    };
    let incoming_one = ChatMessage {
        id: "1001".into(),
        sender: "Lê Nhựt Anh".into(),
        text: "tại không qua đc ma thuật đen".into(),
        is_outgoing: false,
        ..Default::default()
    };
    let prev = HashSet::new();
    assert!(record_live_incoming_unread(
        &mut thread,
        std::slice::from_ref(&incoming_one),
        &prev,
        false,
        own
    ));
    assert_eq!(thread.unread.badge(false).as_deref(), Some("1"));

    let mut seen_thread = Thread {
        id: "555667".into(),
        name: "Minh".into(),
        ..Default::default()
    };
    seen_thread.unread.last_seen_id = Some("2000".into());
    let incoming_two = ChatMessage {
        id: "2001".into(),
        sender: "Minh".into(),
        text: "Alo".into(),
        is_outgoing: false,
        ..Default::default()
    };
    assert!(record_live_incoming_unread(
        &mut seen_thread,
        std::slice::from_ref(&incoming_two),
        &prev,
        false,
        own
    ));
    assert_eq!(seen_thread.unread.badge(false).as_deref(), Some("1"));

    seen_thread.messages.push(incoming_two.clone());
    assert!(record_live_incoming_unread(
        &mut seen_thread,
        std::slice::from_ref(&incoming_two),
        &prev,
        true,
        own
    ));
    assert_eq!(seen_thread.unread.badge(false), None);
    assert_eq!(seen_thread.unread.last_seen_id.as_deref(), Some("2001"));

    let out_other_device = ChatMessage {
        id: "3000".into(),
        sender: "Tôi".into(),
        text: "Đã trả lời trên điện thoại".into(),
        is_outgoing: true,
        ..Default::default()
    };
    assert!(record_live_incoming_unread(
        &mut thread,
        std::slice::from_ref(&out_other_device),
        &prev,
        false,
        own
    ));
    assert_eq!(thread.unread.badge(false), None);
}

#[test]
fn typing_indicator_label_formats_dm_and_group_members() {
    let dm = Thread {
        id: "123".into(),
        name: "Lê Nhựt Anh".into(),
        ..Default::default()
    };
    assert_eq!(
        format_typing_indicator_label(&dm, &[], "123"),
        "Lê Nhựt Anh đang soạn tin"
    );

    let dm_placeholder = Thread {
        id: "124".into(),
        name: "Người dùng 124".into(),
        ..Default::default()
    };
    assert_eq!(
        format_typing_indicator_label(&dm_placeholder, &[], "124"),
        "Người dùng đang soạn tin"
    );

    let group = Thread {
        id: "g1".into(),
        name: "Nhóm".into(),
        is_group: true,
        presentation: SidebarPresentation {
            members: vec![member("234", "Trần Bình")],
            ..Default::default()
        },
        ..Default::default()
    };
    assert_eq!(
        format_typing_indicator_label(&group, &[], "234"),
        "Trần Bình đang soạn tin"
    );
    let friend = Thread {
        id: "345".into(),
        name: "Phạm Chi".into(),
        ..Default::default()
    };
    assert_eq!(
        format_typing_indicator_label(&group, &[friend], "345"),
        "Phạm Chi đang soạn tin"
    );
    assert_eq!(
        format_typing_indicator_label(&group, &[], "999"),
        "Ai đó đang soạn tin"
    );
}
