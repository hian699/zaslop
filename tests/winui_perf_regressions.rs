#![cfg(windows)]

use std::path::Path;
use std::time::{Duration, Instant};

use zalo_rust::winui::{
    active_mention_query, build_toast_xml, classify_group_member_role, compute_wheel_scroll_target,
    format_reaction_tooltip, next_timer_delay, parse_toast_activation, toast_file_uri, TimerNeeds,
    ToastAction, ToastPayload,
};

#[test]
fn active_mention_query_parses_valid_triggers_and_rejects_noise() {
    assert_eq!(active_mention_query("@"), Some((0, "")));
    assert_eq!(active_mention_query("@Minh"), Some((0, "Minh")));
    assert_eq!(active_mention_query("hello @An"), Some((6, "An")));
    assert_eq!(active_mention_query("a\n@B"), Some((2, "B")));
    assert_eq!(active_mention_query("email@test.com"), None);
    assert_eq!(active_mention_query("@Minh "), None);
    assert_eq!(active_mention_query(""), None);
    assert_eq!(active_mention_query("@one two three four five"), None);
}

#[test]
fn idle_logged_in_state_schedules_no_timer() {
    let now = Instant::now();
    assert_eq!(next_timer_delay(now, TimerNeeds::default()), None);
}

#[test]
fn active_sync_schedules_progress_refresh_timer() {
    let now = Instant::now();
    assert_eq!(
        next_timer_delay(
            now,
            TimerNeeds {
                sync_active: true,
                ..TimerNeeds::default()
            }
        ),
        Some(Duration::from_millis(500))
    );
}

#[test]
fn active_typing_uses_remaining_expiry_instead_of_fixed_polling() {
    let now = Instant::now();
    let delay = next_timer_delay(
        now,
        TimerNeeds {
            next_typing_expiry: Some(now + Duration::from_secs(3)),
            ..TimerNeeds::default()
        },
    );
    assert_eq!(delay, Some(Duration::from_secs(3)));

    let expired = next_timer_delay(
        now,
        TimerNeeds {
            next_typing_expiry: Some(now),
            ..TimerNeeds::default()
        },
    );
    assert_eq!(expired, Some(Duration::from_millis(50)));
}

#[test]
fn qr_countdown_ticks_at_most_once_per_second() {
    let now = Instant::now();
    assert_eq!(
        next_timer_delay(
            now,
            TimerNeeds {
                qr_countdown_active: true,
                qr_expires_at: Some(now + Duration::from_secs(45)),
                ..TimerNeeds::default()
            }
        ),
        Some(Duration::from_secs(1))
    );
    assert_eq!(
        next_timer_delay(
            now,
            TimerNeeds {
                qr_countdown_active: true,
                qr_expires_at: Some(now + Duration::from_millis(300)),
                ..TimerNeeds::default()
            }
        ),
        Some(Duration::from_millis(300))
    );
    assert_eq!(
        next_timer_delay(
            now,
            TimerNeeds {
                qr_countdown_active: true,
                qr_expires_at: None,
                ..TimerNeeds::default()
            }
        ),
        Some(Duration::from_secs(1))
    );
}

#[test]
fn banner_auto_dismiss_schedules_remaining_delay_and_stops_when_cleared() {
    let now = Instant::now();
    assert_eq!(
        next_timer_delay(
            now,
            TimerNeeds {
                banner_expires_at: Some(now + Duration::from_secs(4)),
                ..TimerNeeds::default()
            }
        ),
        Some(Duration::from_secs(4))
    );
    assert_eq!(
        next_timer_delay(
            now,
            TimerNeeds {
                banner_expires_at: Some(now),
                ..TimerNeeds::default()
            }
        ),
        Some(Duration::from_millis(50))
    );
    assert_eq!(
        next_timer_delay(
            now,
            TimerNeeds {
                banner_expires_at: None,
                ..TimerNeeds::default()
            }
        ),
        None
    );
}

#[test]
fn idle_lock_voice_and_post_render_select_earliest_deadline() {
    let now = Instant::now();
    assert_eq!(
        next_timer_delay(
            now,
            TimerNeeds {
                idle_lock_remaining: Some(Duration::from_secs(30)),
                ..TimerNeeds::default()
            }
        ),
        Some(Duration::from_secs(30))
    );
    assert_eq!(
        next_timer_delay(
            now,
            TimerNeeds {
                idle_lock_remaining: Some(Duration::from_millis(10)),
                ..TimerNeeds::default()
            }
        ),
        Some(Duration::from_millis(250))
    );
    assert_eq!(
        next_timer_delay(
            now,
            TimerNeeds {
                voice_active: true,
                idle_lock_remaining: Some(Duration::from_secs(30)),
                ..TimerNeeds::default()
            }
        ),
        Some(Duration::from_millis(400))
    );
    assert_eq!(
        next_timer_delay(
            now,
            TimerNeeds {
                voice_active: true,
                pending_post_render: true,
                next_typing_expiry: Some(now + Duration::from_secs(2)),
                ..TimerNeeds::default()
            }
        ),
        Some(Duration::from_millis(32))
    );
    assert_eq!(
        next_timer_delay(
            now,
            TimerNeeds {
                shell_unrequested: true,
                quit_deadline: Some(now),
                pending_post_render: true,
                ..TimerNeeds::default()
            }
        ),
        Some(Duration::from_millis(16))
    );
}

#[test]
fn wheel_scroll_target_scales_notches_accumulates_and_clamps() {
    let now = Instant::now();
    assert_eq!(
        compute_wheel_scroll_target(500.0, 500.0, 0.0, -120, 3, None, now),
        None
    );
    assert_eq!(
        compute_wheel_scroll_target(500.0, 2000.0, 400.0, 0, 3, None, now),
        None
    );
    assert_eq!(
        compute_wheel_scroll_target(500.0, 2000.0, 400.0, -120, 0, None, now),
        None
    );
    assert_eq!(
        compute_wheel_scroll_target(500.0, 2000.0, 400.0, -120, 3, None, now),
        Some((825.0, false))
    );
    assert_eq!(
        compute_wheel_scroll_target(800.0, 2300.0, 600.0, 120, 3, None, now),
        Some((120.0, false))
    );
    let recent = Some((825.0, now));
    assert_eq!(
        compute_wheel_scroll_target(
            500.0,
            2000.0,
            420.0,
            -120,
            3,
            recent,
            now + Duration::from_millis(320),
        ),
        Some((1250.0, false))
    );
    assert_eq!(
        compute_wheel_scroll_target(
            500.0,
            2000.0,
            420.0,
            -120,
            3,
            recent,
            now + Duration::from_millis(600),
        ),
        Some((845.0, false))
    );
    assert_eq!(
        compute_wheel_scroll_target(500.0, 2000.0, 400.0, -120, u32::MAX, None, now),
        Some((825.0, false))
    );
    assert_eq!(
        compute_wheel_scroll_target(500.0, 2000.0, 50.0, 120, 3, None, now),
        Some((0.0, false))
    );
    assert_eq!(
        compute_wheel_scroll_target(500.0, 2000.0, 1450.0, -120, 3, None, now),
        Some((1500.0, false))
    );
    assert_eq!(
        compute_wheel_scroll_target(500.0, 2000.0, 400.0, -30, 3, None, now),
        Some((506.25, false))
    );
    // Reverse immediately from the new bottom after the extent shrinks mid-burst.
    assert_eq!(
        compute_wheel_scroll_target(500.0, 1200.0, 700.0, 120, 3, recent, now),
        Some((275.0, false))
    );
}

#[test]
fn stable_message_key_ignores_index_shifts_and_deduplicates_collisions() {
    use std::collections::HashSet;
    use zalo_rust::winui::stable_message_key;

    let mut seen_before = HashSet::new();
    let k1 = stable_message_key("m100", "", 1000, false, &mut seen_before);
    let mut seen_after = HashSet::new();
    let _prepended = stable_message_key("m099", "", 900, false, &mut seen_after);
    let k1_after = stable_message_key("m100", "", 1000, false, &mut seen_after);
    assert_eq!(k1, "msg-m100");
    assert_eq!(k1, k1_after);

    let dup = stable_message_key("m100", "", 1000, false, &mut seen_after);
    assert_eq!(dup, "msg-m100-d1");

    let cli = stable_message_key("", "c77", 2000, true, &mut seen_after);
    assert_eq!(cli, "msg-cli-c77");

    let fallback = stable_message_key("", "", 3000, true, &mut seen_after);
    assert_eq!(fallback, "msg-ts-3000-1");
}

#[test]
fn toast_file_uri_normalizes_verbatim_prefix_and_encodes_spaces_and_unicode() {
    assert_eq!(
        toast_file_uri(Path::new(r"\\?\C:\Users\Nhật Anh\cache\a b#1.png")),
        Some("file:///C:/Users/Nh%E1%BA%ADt%20Anh/cache/a%20b%231.png".to_owned())
    );
    assert_eq!(
        toast_file_uri(Path::new(r"C:\data\icon.png")),
        Some("file:///C:/data/icon.png".to_owned())
    );
    assert_eq!(toast_file_uri(Path::new("")), None);
}

#[test]
fn build_toast_xml_escapes_text_and_includes_avatar_photo_and_inline_reply() {
    let avatar = Path::new(r"C:\cache\av.png");
    let photo = Path::new(r"C:\cache\photo 1.png");
    let xml = build_toast_xml(&ToastPayload {
        seq: 42,
        thread_id: Some("123456"),
        is_group: true,
        title: "Nhóm <A&B>",
        subtitle: Some("Minh \"Pro\""),
        body: "Xem ảnh 'này' nhé\u{0007}",
        avatar_path: Some(avatar),
        hero_image_path: Some(photo),
        allow_reply: true,
    });
    assert!(xml.contains(r#"launch="open|42|123456|1""#));
    assert!(xml.contains(
        r#"placement="appLogoOverride" hint-crop="circle" src="file:///C:/cache/av.png""#
    ));
    assert!(xml.contains(r#"<text hint-maxLines="1">Nhóm &lt;A&amp;B&gt;</text>"#));
    assert!(xml.contains(r#"<text hint-maxLines="1">Minh &quot;Pro&quot;</text>"#));
    assert!(xml.contains(r#"<text hint-maxLines="3">Xem ảnh &apos;này&apos; nhé</text>"#));
    assert!(xml.contains(r#"<image src="file:///C:/cache/photo%201.png" />"#));
    assert!(
        xml.contains(r#"<input id="reply" type="text" placeHolderContent="Trả lời nhanh..." />"#)
    );
    assert!(xml.contains(r#"<action content="Gửi" activationType="background" arguments="reply|42|123456|1" hint-inputId="reply" />"#));
    assert!(xml.contains(r#"<audio silent="true" />"#));
}

#[test]
fn build_toast_xml_omits_actions_and_images_when_locked_or_disallowed() {
    let xml = build_toast_xml(&ToastPayload {
        seq: 7,
        thread_id: Some("999"),
        is_group: false,
        title: "Zaslop",
        subtitle: None,
        body: "Bạn có tin nhắn mới.",
        avatar_path: None,
        hero_image_path: None,
        allow_reply: false,
    });
    assert!(!xml.contains("<actions>"));
    assert!(!xml.contains("<image "));
    assert!(xml.contains(r#"<text hint-maxLines="3">Bạn có tin nhắn mới.</text>"#));
}

#[test]
fn parse_toast_activation_handles_quick_reply_open_thread_and_fallbacks() {
    assert_eq!(
        parse_toast_activation("reply|9|u1|0", Some("  xin chào  ")),
        (
            9,
            ToastAction::QuickReply {
                thread_id: "u1".to_owned(),
                is_group: false,
                text: "xin chào".to_owned(),
            }
        )
    );
    assert_eq!(
        parse_toast_activation("reply|10|g2|1", Some("   ")),
        (
            10,
            ToastAction::OpenThread {
                thread_id: "g2".to_owned(),
            }
        )
    );
    assert_eq!(
        parse_toast_activation("open|11|u3|0", None),
        (
            11,
            ToastAction::OpenThread {
                thread_id: "u3".to_owned(),
            }
        )
    );
    assert_eq!(
        parse_toast_activation("open|12", None),
        (12, ToastAction::OpenApp)
    );
    assert_eq!(
        parse_toast_activation("garbage", None),
        (0, ToastAction::OpenApp)
    );
}

#[test]
fn pending_toast_deadline_schedules_on_demand_timer() {
    let now = Instant::now();
    assert_eq!(
        next_timer_delay(
            now,
            TimerNeeds {
                next_toast_deadline: Some(now + Duration::from_millis(900)),
                ..TimerNeeds::default()
            }
        ),
        Some(Duration::from_millis(900))
    );
    assert_eq!(
        next_timer_delay(
            now,
            TimerNeeds {
                next_toast_deadline: Some(now),
                ..TimerNeeds::default()
            }
        ),
        Some(Duration::from_millis(50))
    );
}

#[test]
fn group_member_role_distinguishes_creator_from_admin() {
    assert_eq!(classify_group_member_role("creator"), (0, Some("Trưởng nhóm")));
    assert_eq!(classify_group_member_role("owner"), (0, Some("Trưởng nhóm")));
    assert_eq!(classify_group_member_role("admin"), (1, Some("Phó nhóm")));
    assert_eq!(classify_group_member_role("deputy"), (1, Some("Phó nhóm")));
    assert_eq!(classify_group_member_role("member"), (2, None));
    assert_eq!(classify_group_member_role(""), (2, None));
}

#[test]
fn apply_aliases_to_threads_updates_personal_threads_only() {
    use std::collections::HashMap;
    use zalo_rust::chat::{apply_aliases_to_threads, Thread};

    let mut threads = vec![
        Thread {
            id: "u1".to_owned(),
            name: "Original Name".to_owned(),
            is_group: false,
            ..Default::default()
        },
        Thread {
            id: "g1".to_owned(),
            name: "Group Name".to_owned(),
            is_group: true,
            ..Default::default()
        },
        Thread {
            id: "u2".to_owned(),
            name: "Keep Me".to_owned(),
            is_group: false,
            ..Default::default()
        },
    ];
    let mut aliases = HashMap::new();
    aliases.insert("u1".to_owned(), "Anh Hai".to_owned());
    aliases.insert("g1".to_owned(), "Should Ignore".to_owned());
    aliases.insert("u2".to_owned(), "   ".to_owned());

    apply_aliases_to_threads(&mut threads, &aliases);

    assert_eq!(threads[0].name, "Anh Hai");
    assert!(threads[0].presentation.contact_name);
    assert_eq!(threads[1].name, "Group Name");
    assert_eq!(threads[2].name, "Keep Me");
}

#[test]
fn format_reaction_tooltip_lists_named_reactors_and_unknown_remainder() {
    use std::collections::BTreeMap;
    use zalo_rust::reactions::ReactionSummary;

    let mut counts = BTreeMap::new();
    counts.insert("u1".to_owned(), 1);
    counts.insert("me".to_owned(), 2);
    let summaries = vec![ReactionSummary {
        emoji: "❤️".to_owned(),
        count: 4,
        reactor_ids: vec!["u1".to_owned(), "me".to_owned()],
        r_type: Some(5),
        count_is_lower_bound: false,
        reactor_counts: counts,
    }];
    let tip = format_reaction_tooltip(&summaries, &[], |uid| match uid {
        "u1" => "Minh".to_owned(),
        "me" => "Bạn".to_owned(),
        _ => "Người dùng Zalo".to_owned(),
    });
    assert_eq!(
        tip.as_deref(),
        Some("Minh: ❤️\nBạn: ❤️ ×2\nVà 1 lượt khác")
    );

    let unknown_only = vec![ReactionSummary {
        emoji: "😍".to_owned(),
        count: 2,
        reactor_ids: Vec::new(),
        r_type: Some(3),
        count_is_lower_bound: false,
        reactor_counts: BTreeMap::new(),
    }];
    assert_eq!(
        format_reaction_tooltip(&unknown_only, &[], |_| "X".to_owned()).as_deref(),
        Some("😍 2\nChưa có danh sách người thả")
    );

    let legacy = vec!["👍".to_owned(), "👍".to_owned(), "❤️".to_owned()];
    assert_eq!(
        format_reaction_tooltip(&[], &legacy, |_| "X".to_owned()).as_deref(),
        Some("👍 2 · ❤️ 1\nChưa có danh sách người thả")
    );
}

#[test]
fn apply_composer_format_wraps_and_strips_markdown_for_zalo_rtf() {
    use zalo_rust::chat::extract_zalo_rtf_text_properties;
    use zalo_rust::winui::{apply_composer_format, ComposerFormatKind};

    let bold = apply_composer_format("xin chào", ComposerFormatKind::Bold);
    assert_eq!(bold, "xin **chào**");
    let (clean, props) = extract_zalo_rtf_text_properties(&bold);
    assert_eq!(clean, "xin chào");
    assert!(props.as_deref().is_some_and(|p| p.contains("\"styles\"")));
    assert_eq!(
        apply_composer_format(&bold, ComposerFormatKind::Bold),
        "xin chào"
    );

    assert_eq!(
        apply_composer_format("hi", ComposerFormatKind::Italic),
        "*hi*"
    );
    assert_eq!(
        apply_composer_format("hi", ComposerFormatKind::Underline),
        "__hi__"
    );
    assert_eq!(
        apply_composer_format("hi", ComposerFormatKind::Strike),
        "~~hi~~"
    );
    assert_eq!(
        apply_composer_format("Mục A\nMục B", ComposerFormatKind::Bullet),
        "- Mục A\n- Mục B"
    );
    assert_eq!(
        apply_composer_format("Mục A", ComposerFormatKind::Numbered),
        "1. Mục A"
    );
    assert_eq!(
        apply_composer_format("Tiêu đề", ComposerFormatKind::Heading),
        "## Tiêu đề"
    );
    assert_eq!(
        apply_composer_format("## **Xin** __chào__ ~~bạn~~", ComposerFormatKind::Clear),
        "Xin chào bạn"
    );
}

#[test]
fn quick_messages_store_crud_and_filter() {
    use zalo_rust::chat::QuickMessageItem;
    use zalo_rust::store::MessageStore;
    use zalo_rust::winui::filter_quick_messages;

    let mut store = MessageStore::open(":memory:").expect("open in-memory sqlite");
    let local_id = store
        .upsert_quick_message(0, "/xc", "Xin chào anh chị!", 100)
        .expect("insert local quick message");
    store
        .replace_remote_quick_messages(
            &[QuickMessageItem {
                id: 0,
                remote_id: 42,
                keyword: "camon".to_owned(),
                message: "Cảm ơn bạn rất nhiều".to_owned(),
            }],
            200,
        )
        .expect("replace remote quick messages");

    let items = store.list_quick_messages();
    assert_eq!(items.len(), 2);

    let by_kw = filter_quick_messages(&items, "/XC");
    assert_eq!(by_kw.len(), 1);
    assert_eq!(by_kw[0].keyword, "xc");

    let by_body = filter_quick_messages(&items, "nhiều");
    assert_eq!(by_body.len(), 1);
    assert_eq!(by_body[0].remote_id, 42);

    assert!(store.delete_quick_message(local_id, 0).expect("delete local"));
    assert_eq!(store.list_quick_messages().len(), 1);
}

#[test]
fn bank_accounts_store_crud_and_message_format() {
    use zalo_rust::chat::BankAccountItem;
    use zalo_rust::store::MessageStore;
    use zalo_rust::winui::format_bank_card_message;

    let mut store = MessageStore::open(":memory:").expect("open in-memory sqlite");
    let sample = BankAccountItem {
        id: 0,
        remote_id: 0,
        bin: "970436".to_owned(),
        bank_name: "Vietcombank".to_owned(),
        bank_number: "0123456789".to_owned(),
        holder_name: "NGUYEN VAN A".to_owned(),
        is_default: true,
    };
    let id = store
        .upsert_bank_account(&sample, 300)
        .expect("insert bank account");
    let list = store.list_bank_accounts();
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].bank_number, "0123456789");

    let text = format_bank_card_message(&list[0]);
    assert!(text.contains("Vietcombank"));
    assert!(text.contains("0123456789"));
    assert!(text.contains("NGUYEN VAN A"));

    assert!(store.delete_bank_account(id, 0).expect("delete bank account"));
    assert!(store.list_bank_accounts().is_empty());
}

#[test]
fn poll_create_validation_enforces_question_and_min_two_options() {
    use zalo_rust::winui::validate_poll_inputs;

    assert!(validate_poll_inputs("   ", &["A".into(), "B".into()]).is_err());
    assert!(validate_poll_inputs("Ăn gì?", &["Phở".into(), "phở".into(), " ".into()]).is_err());

    let (q, opts) = validate_poll_inputs(
        "  Trưa nay ăn gì? ",
        &[" Phở ".into(), "Bún bò".into(), "phở".into(), "".into()],
    )
    .expect("valid poll inputs");
    assert_eq!(q, "Trưa nay ăn gì?");
    assert_eq!(opts, vec!["Phở".to_owned(), "Bún bò".to_owned()]);
}

#[test]
fn png_dimensions_parses_ihdr_and_rejects_invalid_inputs() {
    use zalo_rust::winui::png_dimensions;

    let mut valid = Vec::with_capacity(24);
    valid.extend_from_slice(b"\x89PNG\r\n\x1a\n");
    valid.extend_from_slice(&13u32.to_be_bytes());
    valid.extend_from_slice(b"IHDR");
    valid.extend_from_slice(&1920u32.to_be_bytes());
    valid.extend_from_slice(&1080u32.to_be_bytes());
    assert_eq!(png_dimensions(&valid), Some((1920, 1080)));

    let mut zero_dim = valid.clone();
    zero_dim[16..20].copy_from_slice(&0u32.to_be_bytes());
    assert_eq!(png_dimensions(&zero_dim), None);

    assert_eq!(png_dimensions(&valid[..20]), None);
    assert_eq!(png_dimensions(b"not a png header at all!!"), None);
}

#[test]
fn compute_photo_lightbox_size_preserves_native_size_and_aspect_ratio() {
    use zalo_rust::winui::compute_photo_lightbox_size;

    assert_eq!(
        compute_photo_lightbox_size(Some((400, 300)), 1200.0, 800.0, 100.0),
        (400.0, 300.0)
    );
    assert_eq!(
        compute_photo_lightbox_size(Some((2400, 1200)), 1200.0, 800.0, 100.0),
        (1200.0, 600.0)
    );
    assert_eq!(
        compute_photo_lightbox_size(Some((2400, 1200)), 1200.0, 800.0, 200.0),
        (2400.0, 1200.0)
    );
    assert_eq!(
        compute_photo_lightbox_size(Some((1000, 2000)), 1200.0, 800.0, 300.0),
        (1200.0, 2400.0)
    );
    assert_eq!(
        compute_photo_lightbox_size(None, 1000.0, 700.0, 150.0),
        (1500.0, 1050.0)
    );
    assert_eq!(
        compute_photo_lightbox_size(Some((0, 500)), 1000.0, 700.0, 100.0),
        (1000.0, 700.0)
    );
}

#[test]
fn update_transcript_pin_state_unpins_on_small_upward_scroll_and_snaps_on_growth() {
    use zalo_rust::winui::update_transcript_pin_state;

    assert_eq!(
        update_transcript_pin_state(true, Some(1500.0), 2000.0, 500.0, 1499.5, 2000.0, 500.0),
        (false, false)
    );
    assert_eq!(
        update_transcript_pin_state(true, Some(1500.0), 2000.0, 500.0, 1500.0, 2200.0, 500.0),
        (true, true)
    );
    assert_eq!(
        update_transcript_pin_state(false, Some(800.0), 2000.0, 500.0, 800.0, 2200.0, 500.0),
        (false, false)
    );
    assert_eq!(
        update_transcript_pin_state(false, Some(1400.0), 2000.0, 500.0, 1490.0, 2000.0, 500.0),
        (true, false)
    );
}

#[test]
fn message_entrance_pose_differentiates_outgoing_incoming_and_reduced_motion() {
    use zalo_rust::winui::{message_entrance_pose, MessageEntranceKind, MessageEntrancePhase};

    let now = Instant::now();
    let reveal = MessageEntrancePhase::Revealing {
        finish_at: now + Duration::from_millis(280),
    };

    let out_enter = message_entrance_pose(
        MessageEntranceKind::Outgoing,
        MessageEntrancePhase::Entering,
        false,
    );
    assert_eq!(out_enter.opacity, 0.0);
    assert!(out_enter.translate_x > 0.0);
    assert!(out_enter.translate_y > 0.0);
    assert!(out_enter.scale < 1.0);
    assert_eq!(out_enter.opacity_ms, None);
    assert_eq!(out_enter.transform_ms, None);

    let in_enter = message_entrance_pose(
        MessageEntranceKind::Incoming,
        MessageEntrancePhase::Entering,
        false,
    );
    assert_eq!(in_enter.opacity, 0.0);
    assert!(in_enter.translate_x < 0.0);
    assert!(in_enter.translate_y > 0.0);
    assert!(in_enter.scale < 1.0);
    assert_eq!(in_enter.opacity_ms, None);
    assert_eq!(in_enter.transform_ms, None);

    for kind in [MessageEntranceKind::Outgoing, MessageEntranceKind::Incoming] {
        let rev = message_entrance_pose(kind, reveal, false);
        assert_eq!(rev.opacity, 1.0);
        assert_eq!((rev.translate_x, rev.translate_y), (0.0, 0.0));
        assert_eq!(rev.scale, 1.0);
        assert!(rev.opacity_ms.is_some_and(|ms| ms > 0));
        assert!(rev.transform_ms.is_some_and(|ms| ms > 0));

        let rm_enter = message_entrance_pose(kind, MessageEntrancePhase::Entering, true);
        assert_eq!(rm_enter.opacity, 0.0);
        assert_eq!((rm_enter.translate_x, rm_enter.translate_y), (0.0, 0.0));
        assert_eq!(rm_enter.scale, 1.0);
        assert_eq!(rm_enter.opacity_ms, None);
        assert_eq!(rm_enter.transform_ms, None);

        let rm_rev = message_entrance_pose(kind, reveal, true);
        assert_eq!(rm_rev.opacity, 1.0);
        assert_eq!((rm_rev.translate_x, rm_rev.translate_y), (0.0, 0.0));
        assert_eq!(rm_rev.scale, 1.0);
        assert!(rm_rev.opacity_ms.is_some_and(|ms| ms > 0));
        assert_eq!(rm_rev.transform_ms, None);
    }
}

#[test]
fn message_entrance_lifecycle_promotes_schedules_and_prunes_to_idle() {
    use std::collections::HashMap;
    use zalo_rust::winui::{
        advance_message_entrances, next_entrance_delay, MessageEntranceKind, MessageEntrancePhase,
    };

    let t0 = Instant::now();
    let mut map: HashMap<String, (MessageEntranceKind, MessageEntrancePhase)> = HashMap::new();
    assert_eq!(next_entrance_delay(&map, t0), None);

    map.insert(
        "msg-out-1".to_owned(),
        (MessageEntranceKind::Outgoing, MessageEntrancePhase::Entering),
    );
    let enter_delay = next_entrance_delay(&map, t0);
    assert_eq!(enter_delay, Some(Duration::from_millis(16)));
    assert_eq!(
        next_timer_delay(
            t0,
            TimerNeeds {
                message_entrance_delay: enter_delay,
                ..TimerNeeds::default()
            }
        ),
        Some(Duration::from_millis(16))
    );

    assert!(advance_message_entrances(&mut map, t0, false));
    assert!(matches!(
        map.get("msg-out-1"),
        Some((
            MessageEntranceKind::Outgoing,
            MessageEntrancePhase::Revealing { .. }
        ))
    ));
    let reveal_delay = next_entrance_delay(&map, t0);
    assert_eq!(reveal_delay, Some(Duration::from_millis(280)));

    assert!(!advance_message_entrances(
        &mut map,
        t0 + Duration::from_millis(100),
        false
    ));
    assert!(advance_message_entrances(
        &mut map,
        t0 + Duration::from_millis(280),
        false
    ));
    assert!(map.is_empty());
    assert_eq!(next_entrance_delay(&map, t0 + Duration::from_millis(280)), None);
    assert_eq!(
        next_timer_delay(
            t0 + Duration::from_millis(280),
            TimerNeeds {
                message_entrance_delay: next_entrance_delay(
                    &map,
                    t0 + Duration::from_millis(280),
                ),
                ..TimerNeeds::default()
            }
        ),
        None
    );
}

#[test]
fn zalo_emoji_pack_covers_all_nine_official_categories_and_aliases() {
    use zalo_rust::gui::color_emoji::{
        zalo_emoji_category_count, zalo_emoji_category_len, zalo_emoji_png,
    };

    assert_eq!(zalo_emoji_category_count(), 9);
    assert_eq!(zalo_emoji_category_len(0), 86);
    let total: usize = (0..9).map(zalo_emoji_category_len).sum();
    assert!(total > 1000);
    for key in [":)", ":D", ":d", "/-heart", "👍", "❤️", "❤", "😀", "🇻🇳"] {
        let png = zalo_emoji_png(key).unwrap_or_else(|| panic!("missing official emoji {key:?}"));
        assert!(png.len() > 8);
        assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
    }
}

#[test]
fn zalo_emoji_segment_parser_handles_jumbo_inline_and_ignores_urls_and_times() {
    use zalo_rust::gui::color_emoji::{
        extract_jumbo_zalo_emojis, split_zalo_emoji_segments, InlineEmojiSegment,
    };

    assert_eq!(extract_jumbo_zalo_emojis("👍").map(|v| v.len()), Some(1));
    assert_eq!(
        extract_jumbo_zalo_emojis(":) ❤️").map(|v| v.len()),
        Some(2)
    );
    assert_eq!(extract_jumbo_zalo_emojis("hello 👍"), None);

    let segs = split_zalo_emoji_segments("ngồi thử :))");
    assert_eq!(segs.len(), 2);
    assert!(matches!(segs[0], InlineEmojiSegment::Text("ngồi thử ")));
    assert!(matches!(segs[1], InlineEmojiSegment::Emoji(":))", _)));

    let plain = split_zalo_emoji_segments("https://zalo.me 21:44 a:b");
    assert_eq!(plain.len(), 1);
    assert!(matches!(
        plain[0],
        InlineEmojiSegment::Text("https://zalo.me 21:44 a:b")
    ));
}

#[test]
fn sprite_sheet_transcode_produces_looping_gif_without_ghosting() {
    use image::codecs::gif::GifDecoder;
    use image::{AnimationDecoder, ImageFormat, Rgba, RgbaImage};
    use std::io::Cursor;
    use zalo_rust::gui::animated_media::{is_animated_gif, transcode_sprite_sheet_to_gif};

    let mut sheet = RgbaImage::from_pixel(96, 32, Rgba([0, 0, 0, 0]));
    for y in 0..8u32 {
        for x in 0..8u32 {
            sheet.put_pixel(x + 2, y + 2, Rgba([255, 0, 0, 255]));
            sheet.put_pixel(32 + x + 10, y + 10, Rgba([0, 200, 0, 255]));
            sheet.put_pixel(64 + x + 18, y + 18, Rgba([0, 100, 255, 255]));
        }
    }
    let mut png_bytes = Vec::new();
    sheet
        .write_to(&mut Cursor::new(&mut png_bytes), ImageFormat::Png)
        .expect("encode synthetic sprite sheet");

    let (gif_bytes, first_frame) =
        transcode_sprite_sheet_to_gif(&png_bytes, 3, 120, 64).expect("transcode sprite to gif");
    assert_eq!(first_frame.dimensions(), (32, 32));
    assert!(is_animated_gif(&gif_bytes));

    let decoder = GifDecoder::new(Cursor::new(&gif_bytes)).expect("decode generated gif");
    let frames = decoder
        .into_frames()
        .collect_frames()
        .expect("collect gif frames");
    assert_eq!(frames.len(), 3);
    assert_eq!(frames[1].buffer().get_pixel(2, 2)[3], 0);
    assert!(frames[1].buffer().get_pixel(12, 12)[3] > 0);
}

#[test]
fn prepare_animated_gif_passthrough_and_static_rejection() {
    use image::{ImageFormat, Rgba, RgbaImage};
    use std::io::Cursor;
    use zalo_rust::gui::animated_media::{is_animated_gif, prepare_animated_gif};

    let ami_gif = include_bytes!("../src/assets/ami_fat_cat/ami_fat_cat_01.gif");
    assert!(is_animated_gif(ami_gif));
    let (out_bytes, first_frame) =
        prepare_animated_gif(ami_gif, 160).expect("ami gif should pass through");
    assert_eq!(out_bytes, ami_gif);
    assert!(first_frame.width() > 0 && first_frame.height() > 0);

    let mut static_png = Vec::new();
    RgbaImage::from_pixel(16, 16, Rgba([10, 20, 30, 255]))
        .write_to(&mut Cursor::new(&mut static_png), ImageFormat::Png)
        .expect("encode static png");
    assert!(prepare_animated_gif(&static_png, 160).is_none());
}

#[test]
fn sticker_item_is_animated_classification() {
    use zalo_rust::chat::StickerItem;

    let static_png = StickerItem {
        sticker_id: 1,
        cate_id: 100,
        sticker_type: 7,
        label: "Static".to_owned(),
        ..Default::default()
    };
    assert!(!static_png.is_animated());

    let sprite = StickerItem {
        sticker_id: 2,
        cate_id: 100,
        sprite_url: "https://zalo-api.zadn.vn/sprite.png".to_owned(),
        total_frames: 6,
        ..Default::default()
    };
    assert!(sprite.is_animated());

    let webp = StickerItem {
        sticker_id: 3,
        cate_id: 100,
        webp_url: "https://zalo-api.zadn.vn/sticker.webp".to_owned(),
        ext: 2,
        ..Default::default()
    };
    assert!(webp.is_animated());

    let gif = StickerItem {
        sticker_id: 4,
        cate_id: 100,
        gif_url: "https://zalo-api.zadn.vn/sticker.gif".to_owned(),
        ..Default::default()
    };
    assert!(gif.is_animated());
}

#[test]
fn giphy_gif_list_and_send_params_match_zalo_wire_schema() {
    use serde_json::json;
    use zalo_rust::chat::{
        build_gif_chunk_params, build_giphy_send_params, parse_giphy_gif_list, GifChunkMeta,
    };

    let payload = json!({
        "error_code": 0,
        "data": {
            "data_list": [
                {
                    "id": "abc123",
                    "preview": { "url": "http://media.giphy.com/p.gif" },
                    "normal": { "url": "http://media.giphy.com/n.gif", "width": 200, "height": 150 },
                    "original": { "url": "http://media.giphy.com/o.gif", "width": 480, "height": 360 }
                },
                {
                    "id": "empty",
                    "preview": { "url": "https://example.com/only_preview.gif" }
                }
            ]
        }
    });
    let items = parse_giphy_gif_list(&payload);
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].id, "abc123");
    assert_eq!(items[0].preview_url, "https://media.giphy.com/p.gif");
    assert_eq!(items[0].thumb_url, "https://media.giphy.com/n.gif");
    assert_eq!(items[0].gif_url, "https://media.giphy.com/o.gif");
    assert_eq!((items[0].width, items[0].height), (480, 360));

    let dm_giphy = build_giphy_send_params("12345", false, 999, &items[0]);
    assert_eq!(dm_giphy["toid"], "12345");
    assert_eq!(dm_giphy["type"], 0);
    assert_eq!(dm_giphy["clientId"], "999");
    assert_eq!(dm_giphy["href"], "https://media.giphy.com/o.gif");
    assert_eq!(dm_giphy["thumb"], "https://media.giphy.com/n.gif");
    assert_eq!(dm_giphy["contentId"], "abc123");
    assert_eq!(dm_giphy["msg"], "");

    let grp_giphy = build_giphy_send_params("67890", true, 1000, &items[0]);
    assert_eq!(grp_giphy["grid"], "67890");
    assert_eq!(grp_giphy["visibility"], 0);
    assert_eq!(grp_giphy["type"], 0);

    let dm_chunk = build_gif_chunk_params(&GifChunkMeta {
        target: "12345",
        is_group: false,
        client_id: 777,
        file_name: "ami_fat_cat_03.gif",
        total_size: 364_754,
        width: 240,
        height: 240,
        caption: "",
        thumb_url: "https://zdn.vn/thumb.jpg",
        checksum: "deadbeef",
        total_chunks: 1,
        chunk_id: 1,
        imei: "test-imei",
    });
    assert_eq!(dm_chunk["toid"], "12345");
    assert_eq!(dm_chunk["type"], 1);
    assert_eq!(dm_chunk["msg"], "");
    assert_eq!(dm_chunk["clientId"], "777");
    assert_eq!(dm_chunk["thumb"], "https://zdn.vn/thumb.jpg");
    assert_eq!(dm_chunk["checksum"], "deadbeef");
    assert_eq!(dm_chunk["totalChunk"], 1);
    assert_eq!(dm_chunk["chunkId"], 1);

    let grp_chunk = build_gif_chunk_params(&GifChunkMeta {
        target: "67890",
        is_group: true,
        client_id: 778,
        file_name: "ami_fat_cat_03.gif",
        total_size: 364_754,
        width: 240,
        height: 240,
        caption: "",
        thumb_url: "https://zdn.vn/thumb.jpg",
        checksum: "deadbeef",
        total_chunks: 1,
        chunk_id: 1,
        imei: "test-imei",
    });
    assert_eq!(grp_chunk["grid"], "67890");
    assert_eq!(grp_chunk["visibility"], 0);
    assert_eq!(grp_chunk["type"], 1);
}

#[test]
fn real_gif_message_is_photo_media_and_not_hijacked_as_fake_sticker() {
    use zalo_rust::chat::ChatMessage;
    use zalo_rust::gui::winui_bridge::{photo_caption, photo_url, sticker_target};
    use zalo_rust::message_model::MessageKind;

    let msg = ChatMessage {
        id: "g1".to_owned(),
        text: "[GIF]".to_owned(),
        kind: MessageKind::Gif,
        link_url: Some("https://photo-stal.zdn.vn/ami_fat_cat_03.gif".to_owned()),
        photo_original_url: Some("https://photo-stal.zdn.vn/ami_fat_cat_03.gif".to_owned()),
        link_thumb: Some("https://photo-stal.zdn.vn/thumb.jpg".to_owned()),
        link_title: Some("[GIF]".to_owned()),
        link_src: Some("Hình ảnh Zalo".to_owned()),
        ..Default::default()
    };
    assert!(sticker_target(&msg).is_none());
    assert_eq!(
        photo_url(&msg).as_deref(),
        Some("https://photo-stal.zdn.vn/ami_fat_cat_03.gif")
    );
    assert!(photo_caption(&msg).is_none());
    assert!(msg.effective_oa_card().is_none());
}

#[test]
fn reaction_picker_canvas_offset_keeps_picker_above_and_in_bounds() {
    use zalo_rust::winui::reaction_picker_canvas_offset;

    let (out_left, out_top) = reaction_picker_canvas_offset(true, false);
    assert!(out_top < 0.0);
    assert!(out_left <= -180.0);

    let (in_left, in_top) = reaction_picker_canvas_offset(false, false);
    assert!(in_top < 0.0);
    assert!(106.0 + in_left >= 0.0);
    assert!(in_left + 180.0 <= 100.0);

    let (left_aligned, left_top) = reaction_picker_canvas_offset(false, true);
    assert!(left_top < 0.0);
    assert!(94.0 + left_aligned >= 16.0);
}

#[test]
fn bubble_min_width_for_reactions_prevents_short_bubble_shift() {
    use zalo_rust::winui::bubble_min_width_for_reactions;

    assert_eq!(bubble_min_width_for_reactions(0, 0), 48.0);
    assert_eq!(bubble_min_width_for_reactions(1, 0), 48.0);
    assert_eq!(bubble_min_width_for_reactions(1, 1), 84.0);
    assert_eq!(bubble_min_width_for_reactions(2, 2), 102.0);
    assert_eq!(bubble_min_width_for_reactions(3, 4), 118.0);
    assert_eq!(bubble_min_width_for_reactions(5, 8), 118.0);
}

#[test]
fn avatar_image_key_matches_modern_and_legacy_prefixes() {
    use zalo_rust::winui::is_avatar_image_key;

    assert!(is_avatar_image_key("avt_abc"));
    assert!(is_avatar_image_key("ava_abc"));
    assert!(!is_avatar_image_key("thumb_abc"));
    assert!(!is_avatar_image_key("hd_abc"));
    assert!(!is_avatar_image_key("stk_1_2"));
    assert!(!is_avatar_image_key(""));
}

#[test]
fn circular_avatar_png_is_square_centered_and_four_way_symmetric() {
    use eframe::egui::{Color32, ColorImage};
    use zalo_rust::winui::encode_circular_avatar_png_bytes;

    let landscape_w = 160usize;
    let landscape_h = 120usize;
    let blue = Color32::from_rgba_unmultiplied(20, 120, 240, 255);
    let red = Color32::from_rgba_unmultiplied(240, 20, 20, 255);
    let mut landscape_pixels = Vec::with_capacity(landscape_w * landscape_h);
    for _y in 0..landscape_h {
        for x in 0..landscape_w {
            if (20..140).contains(&x) {
                landscape_pixels.push(blue);
            } else {
                landscape_pixels.push(red);
            }
        }
    }
    let landscape = ColorImage {
        size: [landscape_w, landscape_h],
        pixels: landscape_pixels,
    };
    let png = encode_circular_avatar_png_bytes(&landscape).expect("encode landscape avatar");
    let decoded = image::load_from_memory(&png)
        .expect("decode landscape avatar png")
        .to_rgba8();
    assert_eq!(decoded.dimensions(), (120, 120));
    for corner in [(0, 0), (119, 0), (0, 119), (119, 119)] {
        assert_eq!(decoded.get_pixel(corner.0, corner.1).0, [0, 0, 0, 0]);
    }
    assert_eq!(decoded.get_pixel(60, 60).0, [20, 120, 240, 255]);
    let top = decoded.get_pixel(60, 0).0[3];
    let bottom = decoded.get_pixel(60, 119).0[3];
    let left = decoded.get_pixel(0, 60).0[3];
    let right = decoded.get_pixel(119, 60).0[3];
    assert!(top > 0);
    assert_eq!(top, bottom);
    assert_eq!(top, left);
    assert_eq!(top, right);
    for inward in [(60, 1), (60, 118), (1, 60), (118, 60)] {
        assert_eq!(decoded.get_pixel(inward.0, inward.1).0[3], 255);
    }

    let portrait = ColorImage::new([100, 140], Color32::from_rgba_unmultiplied(10, 200, 90, 255));
    let portrait_png = encode_circular_avatar_png_bytes(&portrait).expect("encode portrait avatar");
    let portrait_decoded = image::load_from_memory(&portrait_png)
        .expect("decode portrait avatar png")
        .to_rgba8();
    assert_eq!(portrait_decoded.dimensions(), (100, 100));
    for corner in [(0, 0), (99, 0), (0, 99), (99, 99)] {
        assert_eq!(
            portrait_decoded.get_pixel(corner.0, corner.1).0,
            [0, 0, 0, 0]
        );
    }
    let p_top = portrait_decoded.get_pixel(50, 0).0[3];
    assert!(p_top > 0);
    assert_eq!(p_top, portrait_decoded.get_pixel(50, 99).0[3]);
    assert_eq!(p_top, portrait_decoded.get_pixel(0, 50).0[3]);
    assert_eq!(p_top, portrait_decoded.get_pixel(99, 50).0[3]);
    for inward in [(50, 1), (50, 98), (1, 50), (98, 50)] {
        assert_eq!(portrait_decoded.get_pixel(inward.0, inward.1).0[3], 255);
    }

    let empty = ColorImage {
        size: [0, 0],
        pixels: Vec::new(),
    };
    assert!(encode_circular_avatar_png_bytes(&empty).is_none());
}

#[test]
fn separated_delivery_status_maps_all_states() {
    use zalo_rust::message_model::DeliveryState as D;
    use zalo_rust::winui::separated_delivery_status;

    assert_eq!(separated_delivery_status(D::Pending), Some(("Đang gửi", false)));
    assert_eq!(
        separated_delivery_status(D::ServerAccepted),
        Some(("Đã gửi", false))
    );
    assert_eq!(
        separated_delivery_status(D::Delivered),
        Some(("Đã nhận", false))
    );
    assert_eq!(separated_delivery_status(D::Read), Some(("Đã xem", false)));
    assert_eq!(
        separated_delivery_status(D::Failed),
        Some(("Gửi lỗi", true))
    );
    assert_eq!(separated_delivery_status(D::Unknown), None);
    assert_eq!(separated_delivery_status(D::DeliveryUnknown), None);
}

#[test]
fn find_existing_local_attachment_detects_downloaded_file_and_blocks_traversal() {
    use zalo_rust::winui::find_existing_local_attachment;

    let dir = tempfile::tempdir().expect("tempdir");
    let file_path = dir.path().join("zaslop.zip");
    std::fs::write(&file_path, b"zip-bytes").expect("write zip");

    assert_eq!(
        find_existing_local_attachment(dir.path(), "zaslop.zip"),
        Some(file_path)
    );
    assert_eq!(find_existing_local_attachment(dir.path(), "missing.zip"), None);
    assert_eq!(
        find_existing_local_attachment(dir.path(), "../zaslop.zip"),
        None
    );
    assert_eq!(
        find_existing_local_attachment(dir.path(), "sub/zaslop.zip"),
        None
    );
    assert_eq!(
        find_existing_local_attachment(dir.path(), r"sub\zaslop.zip"),
        None
    );
    assert_eq!(find_existing_local_attachment(dir.path(), ""), None);
}

#[test]
fn reaction_bubble_bottom_padding_prevents_timestamp_overlap() {
    use zalo_rust::winui::reaction_bubble_bottom_padding;

    let reacted_std = reaction_bubble_bottom_padding(9.0, true, true);
    let reacted_file = reaction_bubble_bottom_padding(10.0, true, true);
    let reacted_media = reaction_bubble_bottom_padding(7.0, true, true);
    assert!(reacted_std >= 16.0);
    assert!(reacted_file >= 16.0);
    assert!(reacted_media >= 16.0);
    assert!(reacted_std + 1.0 - (24.0 - 15.0) > 0.0);

    assert_eq!(reaction_bubble_bottom_padding(9.0, false, true), 12.0);
    assert!(reaction_bubble_bottom_padding(9.0, false, true) + 1.0 - (24.0 - 15.0) > 0.0);
    assert_eq!(reaction_bubble_bottom_padding(14.0, false, true), 14.0);
    assert_eq!(reaction_bubble_bottom_padding(9.0, false, false), 9.0);
}

#[test]
fn reaction_picker_canvas_offset_with_clear_keeps_picker_in_bounds() {
    use zalo_rust::winui::{reaction_picker_canvas_offset, reaction_picker_canvas_offset_with_clear};

    assert_eq!(
        reaction_picker_canvas_offset_with_clear(true, false, false),
        reaction_picker_canvas_offset(true, false)
    );
    let (out_base, out_top) = reaction_picker_canvas_offset_with_clear(true, false, false);
    let (out_clear, out_clear_top) = reaction_picker_canvas_offset_with_clear(true, false, true);
    assert!(out_top < 0.0);
    assert_eq!(out_clear_top, out_top);
    assert!(out_clear < out_base);
    assert!(out_clear <= -220.0);

    let (in_clear, in_top) = reaction_picker_canvas_offset_with_clear(false, false, true);
    assert!(in_top < 0.0);
    assert!(106.0 + in_clear >= 0.0);
    assert!(in_clear + 226.0 <= 130.0);

    let (left_clear, left_top) = reaction_picker_canvas_offset_with_clear(false, true, true);
    assert!(left_top < 0.0);
    assert!(94.0 + left_clear >= 16.0);
}

#[test]
fn resolve_selected_own_reaction_and_can_clear_cover_all_sources() {
    use std::collections::BTreeMap;
    use zalo_rust::chat::ChatMessage;
    use zalo_rust::reactions::{ReactionEvent, ReactionInbox, ReactionSummary};
    use zalo_rust::winui::{can_clear_own_reaction, resolve_selected_own_reaction};

    let me = "123456";
    let peer = "999999";

    let mut peer_counts = BTreeMap::new();
    peer_counts.insert(peer.to_owned(), 1);
    let peer_only = ChatMessage {
        id: "m1".to_owned(),
        reaction_summaries: vec![ReactionSummary {
            emoji: "😆".to_owned(),
            count: 1,
            reactor_ids: vec![peer.to_owned()],
            r_type: Some(0),
            reactor_counts: peer_counts,
            ..Default::default()
        }],
        ..Default::default()
    };
    let inbox = ReactionInbox::default();
    assert_eq!(
        resolve_selected_own_reaction(&peer_only, &inbox, me, None),
        None
    );
    assert!(!can_clear_own_reaction(&peer_only, &inbox, me, None));

    let mut own_counts = BTreeMap::new();
    own_counts.insert(me.to_owned(), 2);
    let own_via_uin = ChatMessage {
        id: "m2".to_owned(),
        reaction_summaries: vec![ReactionSummary {
            emoji: "❤️".to_owned(),
            count: 2,
            reactor_ids: vec![me.to_owned()],
            r_type: Some(5),
            reactor_counts: own_counts,
            ..Default::default()
        }],
        ..Default::default()
    };
    assert_eq!(
        resolve_selected_own_reaction(&own_via_uin, &inbox, me, None).map(|e| e.0),
        Some("❤️")
    );
    assert!(can_clear_own_reaction(&own_via_uin, &inbox, me, None));

    let own_via_zero = ChatMessage {
        id: "m3".to_owned(),
        reaction_summaries: vec![ReactionSummary {
            emoji: "😮".to_owned(),
            count: 1,
            reactor_ids: vec!["0".to_owned()],
            r_type: Some(32),
            ..Default::default()
        }],
        ..Default::default()
    };
    assert_eq!(
        resolve_selected_own_reaction(&own_via_zero, &inbox, me, None).map(|e| e.0),
        Some("😮")
    );
    assert!(can_clear_own_reaction(&own_via_zero, &inbox, me, None));

    let mut live_msg = ChatMessage {
        id: "m4".to_owned(),
        ..Default::default()
    };
    let mut live_inbox = ReactionInbox::default();
    live_inbox.record_new(&[
        ReactionEvent {
            message_id: "m4".to_owned(),
            sender_id: me.to_owned(),
            event_id: "10".to_owned(),
            r_type: 3,
            emoji: "👍".to_owned(),
            ts: 1_700_000_001_000,
            ..Default::default()
        },
        ReactionEvent {
            message_id: "m4".to_owned(),
            sender_id: me.to_owned(),
            event_id: "11".to_owned(),
            r_type: 0,
            emoji: "😆".to_owned(),
            ts: 1_700_000_001_500,
            ..Default::default()
        },
    ]);
    live_inbox.apply_to(std::slice::from_mut(&mut live_msg));
    assert_eq!(live_inbox.own_event_count(&live_msg, me), 2);
    assert_eq!(live_inbox.latest_event_ts_ms(&live_msg), 1_700_000_001_500);
    assert_eq!(
        resolve_selected_own_reaction(&live_msg, &live_inbox, me, None).map(|e| e.0),
        Some("😆")
    );
    assert!(can_clear_own_reaction(&live_msg, &live_inbox, me, None));

    assert_eq!(
        resolve_selected_own_reaction(&live_msg, &live_inbox, me, Some(Some("😢"))).map(|e| e.0),
        Some("😢")
    );
    assert_eq!(
        resolve_selected_own_reaction(&live_msg, &live_inbox, me, Some(None)),
        None
    );
    assert!(!can_clear_own_reaction(&live_msg, &live_inbox, me, Some(None)));

    let clear_ts = live_inbox.latest_event_ts_ms(&live_msg) + 1;
    live_inbox.record_new(&[ReactionEvent {
        message_id: "m4".to_owned(),
        sender_id: me.to_owned(),
        event_id: "12".to_owned(),
        r_type: -1,
        ts: clear_ts,
        ..Default::default()
    }]);
    live_inbox.apply_to(std::slice::from_mut(&mut live_msg));
    assert_eq!(live_inbox.own_event_count(&live_msg, me), 3);
    assert_eq!(
        resolve_selected_own_reaction(&live_msg, &live_inbox, me, None),
        None
    );
    assert!(!can_clear_own_reaction(&live_msg, &live_inbox, me, None));

    let unattributed = ChatMessage {
        id: "m5".to_owned(),
        reaction_summaries: vec![ReactionSummary {
            emoji: "😆".to_owned(),
            count: 1,
            r_type: Some(0),
            ..Default::default()
        }],
        ..Default::default()
    };
    assert_eq!(
        resolve_selected_own_reaction(&unattributed, &inbox, me, None),
        None
    );
    assert!(can_clear_own_reaction(&unattributed, &inbox, me, None));
}

#[test]
fn official_bubble_card_spec_has_uniform_8px_radius_and_visible_borders_in_both_modes() {
    use zalo_rust::winui::{
        message_bubble_overhang, official_bubble_card_spec, reaction_bubble_bottom_padding,
        standard_bubble_padding,
    };

    let (d_in_r, d_out_r, d_in_a, d_out_a, d_shadow_a, d_react_a) =
        official_bubble_card_spec(true);
    assert_eq!(d_in_r, 5.5);
    assert_eq!(d_out_r, 6.5);
    assert_eq!(d_in_a, 255);
    assert_eq!(d_out_a, 255);
    assert!(d_shadow_a >= 120);
    assert_eq!(d_react_a, 255);

    let (l_in_r, l_out_r, l_in_a, l_out_a, l_shadow_a, l_react_a) =
        official_bubble_card_spec(false);
    assert_eq!(l_in_r, 6.5);
    assert_eq!(l_out_r, 7.0);
    assert!(l_in_a >= 48);
    assert!(l_out_a >= 48);
    assert!(l_shadow_a >= 32);
    assert!(l_react_a >= 36);

    assert_eq!(reaction_bubble_bottom_padding(12.0, true, true), 16.0);
    assert_eq!(reaction_bubble_bottom_padding(12.0, false, true), 12.0);
    assert_eq!(
        standard_bubble_padding(false, false),
        (12.0, 12.0, 12.0, 12.0)
    );
    assert_eq!(
        standard_bubble_padding(false, true),
        (12.0, 12.0, 12.0, 12.0)
    );
    assert_eq!(
        standard_bubble_padding(true, true),
        (12.0, 12.0, 12.0, 16.0)
    );

    assert_eq!(message_bubble_overhang(false, true, false, false, false), 0.0);
    assert_eq!(message_bubble_overhang(false, true, true, false, false), 12.0);
    assert_eq!(message_bubble_overhang(false, true, false, true, false), 12.0);
    assert_eq!(message_bubble_overhang(true, true, false, false, false), 15.0);
    assert_eq!(message_bubble_overhang(true, true, true, true, true), 0.0);
    assert_eq!(message_bubble_overhang(false, false, true, true, false), 0.0);
}

#[test]
fn reaction_bar_bottom_margin_overhangs_middle_of_group_bubbles_without_pushing_up() {
    use zalo_rust::winui::reaction_bar_bottom_margin;

    assert_eq!(reaction_bar_bottom_margin(0.0, false), -12.0);
    assert_eq!(reaction_bar_bottom_margin(12.0, false), 0.0);
    assert_eq!(reaction_bar_bottom_margin(15.0, false), 0.0);
    assert_eq!(reaction_bar_bottom_margin(0.0, true), 0.0);
}

#[test]
fn transcript_paint_order_paints_upper_rows_above_lower_and_elevates_active_picker_row() {
    use zalo_rust::winui::transcript_paint_order;

    assert!(transcript_paint_order(0, None).is_empty());
    assert_eq!(transcript_paint_order(4, None), vec![3, 2, 1, 0]);
    assert_eq!(transcript_paint_order(5, Some(2)), vec![4, 3, 1, 2, 0]);
    assert_eq!(transcript_paint_order(5, Some(0)), vec![4, 3, 2, 1, 0]);
    assert_eq!(transcript_paint_order(5, Some(5)), vec![4, 3, 2, 1, 0]);
}

#[test]
fn normalize_clickable_web_url_accepts_web_links_and_rejects_unsafe_inputs() {
    use zalo_rust::winui::normalize_clickable_web_url;

    assert_eq!(
        normalize_clickable_web_url("https://example.com/path?a=1"),
        Some("https://example.com/path?a=1".to_owned())
    );
    assert_eq!(
        normalize_clickable_web_url("  http://example.org  "),
        Some("http://example.org/".to_owned())
    );
    assert_eq!(
        normalize_clickable_web_url("www.example.com/a"),
        Some("https://www.example.com/a".to_owned())
    );
    assert_eq!(normalize_clickable_web_url("javascript:alert(1)"), None);
    assert_eq!(normalize_clickable_web_url("file:///C:/Windows/System32"), None);
    assert_eq!(normalize_clickable_web_url("ms-msdt:/id PCWDiagnostic"), None);
    assert_eq!(normalize_clickable_web_url(""), None);
    assert_eq!(normalize_clickable_web_url("hello world"), None);
    assert_eq!(normalize_clickable_web_url("example"), None);
}

#[test]
fn parse_inline_md_runs_links_both_scheme_and_www_bare_urls() {
    use zalo_rust::gui::{parse_inline_md_runs, InlineMdRun};

    let runs = parse_inline_md_runs("Xem https://example.com/a, hoặc www.example.org/b.", false);
    let links: Vec<(String, String)> = runs
        .into_iter()
        .filter_map(|run| match run {
            InlineMdRun::Link { label, url } => Some((label, url)),
            _ => None,
        })
        .collect();
    assert_eq!(
        links,
        vec![
            (
                "https://example.com/a".to_owned(),
                "https://example.com/a".to_owned()
            ),
            (
                "www.example.org/b".to_owned(),
                "https://www.example.org/b".to_owned()
            ),
        ]
    );
}

#[test]
fn right_sidebar_swipe_lifecycle_supports_open_close_reversal_and_reduced_motion() {
    use zalo_rust::winui::{
        advance_right_sidebar_phase, next_right_sidebar_delay, right_sidebar_pose,
        transition_right_sidebar_phase, RightSidebarPhase,
    };

    let t0 = Instant::now();
    let panel_w = 344.0;

    let mut phase = transition_right_sidebar_phase(RightSidebarPhase::Closed, true, t0, false);
    assert_eq!(phase, RightSidebarPhase::OpeningMount);
    let mount_pose = right_sidebar_pose(phase, true, panel_w);
    assert_eq!(mount_pose.translate_x, panel_w);
    assert!(mount_pose.transform_ms.is_none());
    assert!(!mount_pose.interactive);
    assert_eq!(
        next_right_sidebar_delay(phase, t0),
        Some(Duration::from_millis(16))
    );
    assert_eq!(
        next_timer_delay(
            t0,
            TimerNeeds {
                info_sidebar_delay: next_right_sidebar_delay(phase, t0),
                ..TimerNeeds::default()
            }
        ),
        Some(Duration::from_millis(16))
    );

    assert!(advance_right_sidebar_phase(&mut phase, t0 + Duration::from_millis(16)));
    assert!(matches!(phase, RightSidebarPhase::OpeningSlide { .. }));
    let slide_pose = right_sidebar_pose(phase, true, panel_w);
    assert_eq!(slide_pose.translate_x, 0.0);
    assert!(slide_pose.transform_ms.is_some());
    assert!(slide_pose.interactive);

    assert!(advance_right_sidebar_phase(&mut phase, t0 + Duration::from_millis(300)));
    assert_eq!(phase, RightSidebarPhase::Open);
    assert_eq!(next_right_sidebar_delay(phase, t0), None);
    let open_pose = right_sidebar_pose(phase, true, panel_w);
    assert_eq!(open_pose.translate_x, 0.0);
    assert!(open_pose.transform_ms.is_none());
    assert!(open_pose.interactive);

    phase = transition_right_sidebar_phase(phase, false, t0 + Duration::from_millis(400), false);
    assert!(matches!(phase, RightSidebarPhase::ClosingSlide { .. }));
    let closing_pose = right_sidebar_pose(phase, false, panel_w);
    assert_eq!(closing_pose.translate_x, panel_w);
    assert!(closing_pose.transform_ms.is_some());
    assert!(!closing_pose.interactive);

    let reversed =
        transition_right_sidebar_phase(phase, true, t0 + Duration::from_millis(450), false);
    assert!(matches!(reversed, RightSidebarPhase::OpeningSlide { .. }));

    assert!(advance_right_sidebar_phase(&mut phase, t0 + Duration::from_millis(650)));
    assert_eq!(phase, RightSidebarPhase::Closed);
    assert_eq!(next_right_sidebar_delay(phase, t0), None);

    let reduced_open = transition_right_sidebar_phase(RightSidebarPhase::Closed, true, t0, true);
    assert_eq!(reduced_open, RightSidebarPhase::Open);
    let reduced_close = transition_right_sidebar_phase(reduced_open, false, t0, true);
    assert_eq!(reduced_close, RightSidebarPhase::Closed);
}

#[test]
fn sidebar_width_clamp_and_pointer_resize_respect_bounds() {
    use zalo_rust::winui::{
        clamp_sidebar_width, sidebar_width_from_pointer, COMPACT_SIDEBAR_WIDTH,
        DEFAULT_SIDEBAR_WIDTH, MAX_SIDEBAR_WIDTH, MIN_SIDEBAR_WIDTH,
    };

    assert_eq!(clamp_sidebar_width(None, 1280.0), DEFAULT_SIDEBAR_WIDTH);
    assert_eq!(clamp_sidebar_width(None, 900.0), COMPACT_SIDEBAR_WIDTH);
    assert_eq!(clamp_sidebar_width(Some(100.0), 1280.0), MIN_SIDEBAR_WIDTH);
    assert_eq!(clamp_sidebar_width(Some(999.0), 1280.0), MAX_SIDEBAR_WIDTH);
    assert_eq!(clamp_sidebar_width(Some(500.0), 800.0), 376.0);
    assert_eq!(clamp_sidebar_width(Some(f64::NAN), 1280.0), DEFAULT_SIDEBAR_WIDTH);
    assert_eq!(
        clamp_sidebar_width(Some(f64::INFINITY), 900.0),
        COMPACT_SIDEBAR_WIDTH
    );

    assert_eq!(sidebar_width_from_pointer(408.0, 408.0, 344.0, 1280.0), 344.0);
    assert_eq!(sidebar_width_from_pointer(468.0, 408.0, 344.0, 1280.0), 404.0);
    assert_eq!(sidebar_width_from_pointer(100.0, 408.0, 344.0, 1280.0), MIN_SIDEBAR_WIDTH);
    assert_eq!(sidebar_width_from_pointer(900.0, 408.0, 344.0, 1280.0), MAX_SIDEBAR_WIDTH);
}

#[test]
fn info_quick_action_tile_metrics_align_one_and_two_line_captions() {
    use zalo_rust::winui::{
        INFO_QUICK_ACTION_CAPTION_HEIGHT, INFO_QUICK_ACTION_ICON_SIZE,
        INFO_QUICK_ACTION_PADDING_Y, INFO_QUICK_ACTION_ROW_SPACING,
        INFO_QUICK_ACTION_TILE_HEIGHT,
    };

    assert_eq!(
        INFO_QUICK_ACTION_PADDING_Y * 2.0
            + INFO_QUICK_ACTION_ICON_SIZE
            + INFO_QUICK_ACTION_ROW_SPACING
            + INFO_QUICK_ACTION_CAPTION_HEIGHT,
        INFO_QUICK_ACTION_TILE_HEIGHT
    );
    assert!(INFO_QUICK_ACTION_CAPTION_HEIGHT >= 32.0);
}

#[test]
fn media_viewer_wheel_zoom_steps_clamps_and_snaps_near_100() {
    use zalo_rust::winui::{
        compute_media_viewer_wheel_zoom, MEDIA_VIEWER_MAX_ZOOM, MEDIA_VIEWER_MIN_ZOOM,
    };

    assert_eq!(compute_media_viewer_wheel_zoom(100.0, 0), 100.0);
    assert_eq!(compute_media_viewer_wheel_zoom(100.0, 120), 125.0);
    assert_eq!(compute_media_viewer_wheel_zoom(100.0, -120), 75.0);
    assert_eq!(
        compute_media_viewer_wheel_zoom(490.0, 120),
        MEDIA_VIEWER_MAX_ZOOM
    );
    assert_eq!(
        compute_media_viewer_wheel_zoom(35.0, -120),
        MEDIA_VIEWER_MIN_ZOOM
    );
    assert_eq!(compute_media_viewer_wheel_zoom(96.0, 30), 100.0);
    assert_eq!(compute_media_viewer_wheel_zoom(104.0, -30), 100.0);
}

#[test]
fn media_viewer_display_size_preserves_ratio_and_swaps_for_quarter_turns() {
    use zalo_rust::winui::compute_media_viewer_display_size;

    assert_eq!(
        compute_media_viewer_display_size(Some((400, 300)), 0, 1032.0, 732.0, 100.0),
        (400.0, 300.0)
    );
    assert_eq!(
        compute_media_viewer_display_size(Some((400, 300)), 1, 1032.0, 732.0, 100.0),
        (300.0, 400.0)
    );
    assert_eq!(
        compute_media_viewer_display_size(Some((400, 300)), 2, 1032.0, 732.0, 100.0),
        (400.0, 300.0)
    );
    assert_eq!(
        compute_media_viewer_display_size(Some((400, 300)), 3, 1032.0, 732.0, 100.0),
        (300.0, 400.0)
    );
    assert_eq!(
        compute_media_viewer_display_size(Some((2000, 1000)), 0, 1032.0, 732.0, 100.0),
        (1000.0, 500.0)
    );
    assert_eq!(
        compute_media_viewer_display_size(Some((2000, 1000)), 1, 1032.0, 732.0, 100.0),
        (350.0, 700.0)
    );
}

#[test]
fn media_viewer_zoom_pan_anchors_cursor_and_clamps_to_overflow() {
    use zalo_rust::winui::{clamp_media_viewer_pan, compute_media_viewer_zoom_pan};

    assert_eq!(
        clamp_media_viewer_pan((80.0, -40.0), (1000.0, 700.0), (800.0, 600.0)),
        (0.0, 0.0)
    );
    assert_eq!(
        clamp_media_viewer_pan((999.0, -999.0), (1000.0, 700.0), (1400.0, 900.0)),
        (200.0, -100.0)
    );

    let anchored = compute_media_viewer_zoom_pan(
        100.0,
        200.0,
        (0.0, 0.0),
        (600.0, 400.0),
        (1000.0, 700.0),
        (2000.0, 1400.0),
    );
    assert_eq!(anchored, (-100.0, -50.0));

    let reset = compute_media_viewer_zoom_pan(
        200.0,
        100.0,
        (-100.0, -50.0),
        (600.0, 400.0),
        (1000.0, 700.0),
        (1000.0, 700.0),
    );
    assert_eq!(reset, (0.0, 0.0));
}

#[test]
fn media_viewer_date_and_time_formatters_match_vietnamese_labels() {
    use zalo_rust::winui::{
        format_media_date_header_from_parts, format_media_viewer_time_from_parts,
    };

    assert_eq!(
        format_media_date_header_from_parts(100, 22, 12, 2026, 100, 2026),
        "Hôm nay"
    );
    assert_eq!(
        format_media_date_header_from_parts(99, 21, 12, 2026, 100, 2026),
        "Hôm qua"
    );
    assert_eq!(
        format_media_date_header_from_parts(80, 2, 12, 2026, 100, 2026),
        "02/12"
    );
    assert_eq!(
        format_media_date_header_from_parts(10, 31, 12, 2025, 100, 2026),
        "31/12/2025"
    );
    assert_eq!(
        format_media_viewer_time_from_parts(10, 59, 100, 22, 12, 2026, 100, 2026),
        "10:59 Hôm nay"
    );
}

#[test]
fn media_viewer_layout_size_caps_large_images_and_swaps_quarter_turns() {
    use zalo_rust::winui::{compute_media_viewer_layout_size, MEDIA_VIEWER_MAX_LAYOUT_DIM};

    assert_eq!(
        compute_media_viewer_layout_size(Some((800, 600)), 0, 1032.0, 732.0),
        (800.0, 600.0)
    );
    assert_eq!(
        compute_media_viewer_layout_size(Some((800, 600)), 1, 1032.0, 732.0),
        (600.0, 800.0)
    );
    assert_eq!(
        compute_media_viewer_layout_size(Some((4096, 2048)), 0, 1032.0, 732.0),
        (MEDIA_VIEWER_MAX_LAYOUT_DIM, 1024.0)
    );
    assert_eq!(
        compute_media_viewer_layout_size(Some((4096, 2048)), 3, 1032.0, 732.0),
        (1024.0, MEDIA_VIEWER_MAX_LAYOUT_DIM)
    );
    assert_eq!(
        compute_media_viewer_layout_size(None, 0, 1032.0, 732.0),
        (1000.0, 700.0)
    );
    assert_eq!(
        compute_media_viewer_layout_size(None, 0, 100.0, 80.0),
        (160.0, 120.0)
    );
}

#[test]
fn reaction_picker_stagger_pose_slides_up_left_to_right_and_respects_reduced_motion() {
    use std::time::Duration;
    use zalo_rust::winui::{
        reaction_picker_icon_pose, reaction_picker_pill_pose, reaction_picker_stagger_delay,
    };

    let pill_initial = reaction_picker_pill_pose(0, 1.0, false);
    assert_eq!(pill_initial.opacity, 0.0);
    assert!(pill_initial.translate_y > 0.0);
    assert!(pill_initial.scale < 1.0);
    assert!(pill_initial.opacity_ms.is_some());
    assert!(pill_initial.transform_ms.is_some());

    for index in 0..6 {
        let pose = reaction_picker_icon_pose(index, 0, 1.0, false);
        assert_eq!(pose.opacity, 0.0);
        assert!(pose.translate_y > 0.0);
        assert!(pose.scale < 1.0);
        assert!(pose.opacity_ms.is_some());
        assert!(pose.transform_ms.is_some());
    }

    let pill_open = reaction_picker_pill_pose(2, 1.0, false);
    assert_eq!(pill_open.opacity, 1.0);
    assert_eq!(pill_open.translate_y, 0.0);
    assert_eq!(pill_open.scale, 1.0);

    for index in 0..2 {
        let pose = reaction_picker_icon_pose(index, 2, 1.0, false);
        assert_eq!(pose.opacity, 1.0);
        assert_eq!(pose.translate_y, 0.0);
        assert_eq!(pose.scale, 1.0);
    }
    for index in 2..6 {
        let pose = reaction_picker_icon_pose(index, 2, 1.0, false);
        assert_eq!(pose.opacity, 0.0);
        assert!(pose.translate_y > 0.0);
    }

    let reduced_pill = reaction_picker_pill_pose(0, 1.0, true);
    let reduced_icon = reaction_picker_icon_pose(5, 0, 1.0, true);
    assert_eq!(reduced_pill.opacity, 1.0);
    assert_eq!(reduced_pill.translate_y, 0.0);
    assert_eq!(reduced_pill.scale, 1.0);
    assert_eq!(reduced_pill.opacity_ms, None);
    assert_eq!(reduced_pill.transform_ms, None);
    assert_eq!(reduced_icon.opacity, 1.0);
    assert_eq!(reduced_icon.translate_y, 0.0);
    assert_eq!(reduced_icon.scale, 1.0);
    assert_eq!(reduced_icon.opacity_ms, None);
    assert_eq!(reduced_icon.transform_ms, None);

    assert_eq!(reaction_picker_stagger_delay(0, 1.0), Duration::from_millis(16));
    assert_eq!(reaction_picker_stagger_delay(1, 1.0), Duration::from_millis(28));
    assert_eq!(reaction_picker_stagger_delay(1, 2.0), Duration::from_millis(14));
}

#[test]
fn media_viewer_reaction_picker_offset_stays_inside_right_margin_with_and_without_clear() {
    use zalo_rust::winui::media_viewer_reaction_picker_offset;

    let (left_base, top_base) = media_viewer_reaction_picker_offset(false);
    let (left_clear, top_clear) = media_viewer_reaction_picker_offset(true);
    let picker_w_base = 242.0;
    let picker_w_clear = 289.0;

    assert!(left_base < 0.0);
    assert!(top_base < 0.0);
    assert_eq!(top_base, top_clear);
    assert!(left_clear < left_base);
    assert!(left_base + picker_w_base <= 108.0);
    assert!(left_clear + picker_w_clear <= 108.0);
    assert_eq!(left_base + picker_w_base, left_clear + picker_w_clear);
}

#[test]
fn media_viewer_client_point_to_canvas_maps_scaled_dpi_and_rejects_chrome_areas() {
    use zalo_rust::winui::media_viewer_client_point_to_canvas;

    let win_size = (1120.0, 760.0);
    let canvas_bounds = (0.0, 32.0, 984.0, 700.0);

    assert_eq!(
        media_viewer_client_point_to_canvas(492, 366, 1120, 760, win_size, canvas_bounds),
        Some((492.0, 334.0))
    );
    assert_eq!(
        media_viewer_client_point_to_canvas(738, 549, 1680, 1140, win_size, canvas_bounds),
        Some((492.0, 334.0))
    );
    assert_eq!(
        media_viewer_client_point_to_canvas(400, 16, 1120, 760, win_size, canvas_bounds),
        None
    );
    assert_eq!(
        media_viewer_client_point_to_canvas(1020, 300, 1120, 760, win_size, canvas_bounds),
        None
    );
    assert_eq!(
        media_viewer_client_point_to_canvas(400, 730, 1120, 760, win_size, canvas_bounds),
        None
    );
    assert_eq!(
        media_viewer_client_point_to_canvas(100, 100, 0, 760, win_size, canvas_bounds),
        None
    );
}

#[test]
fn video_letterbox_rect_preserves_aspect_ratio_for_landscape_and_portrait() {
    use zalo_rust::winui::compute_video_letterbox_rect;

    assert_eq!(compute_video_letterbox_rect(1920, 1080, 0, 720), (0, 0, 0, 0));
    assert_eq!(
        compute_video_letterbox_rect(0, 0, 1280, 720),
        (0, 0, 1280, 720)
    );
    assert_eq!(
        compute_video_letterbox_rect(1920, 1080, 1280, 720),
        (0, 0, 1280, 720)
    );
    assert_eq!(
        compute_video_letterbox_rect(1920, 1080, 800, 800),
        (0, 175, 800, 625)
    );
    assert_eq!(
        compute_video_letterbox_rect(1080, 1920, 1280, 720),
        (437, 0, 842, 720)
    );
}

#[test]
fn format_media_duration_handles_zero_minutes_hours_and_non_finite() {
    use zalo_rust::winui::format_media_duration;

    assert_eq!(format_media_duration(f64::NAN), "0:00");
    assert_eq!(format_media_duration(-5.0), "0:00");
    assert_eq!(format_media_duration(0.0), "0:00");
    assert_eq!(format_media_duration(9.9), "0:09");
    assert_eq!(format_media_duration(65.2), "1:05");
    assert_eq!(format_media_duration(3723.0), "1:02:03");
}

#[test]
fn media_sidebar_scroll_offset_centers_middle_items_and_snaps_newest_to_bottom() {
    use zalo_rust::winui::compute_media_sidebar_scroll_offset;

    assert_eq!(
        compute_media_sidebar_scroll_offset(1, 0, 3, 100.0, 600.0, 400.0),
        0.0
    );
    assert_eq!(
        compute_media_sidebar_scroll_offset(2, 19, 20, 100.0, 600.0, 2200.0),
        1600.0
    );
    assert_eq!(
        compute_media_sidebar_scroll_offset(2, 10, 20, 100.0, 600.0, 2200.0),
        890.0
    );
    assert_eq!(
        compute_media_sidebar_scroll_offset(1, 0, 20, 100.0, 600.0, 2200.0),
        0.0
    );
}

#[test]
fn message_bubble_max_width_and_single_line_budget_scale_with_viewport() {
    use zalo_rust::winui::{message_bubble_max_width, message_single_line_char_budget};

    assert_eq!(message_bubble_max_width(1200.0, 0.0), 960.0);
    assert_eq!(message_bubble_max_width(960.0, 0.0), 768.0);
    assert_eq!(message_bubble_max_width(712.0, 0.0), 534.0);
    assert_eq!(message_bubble_max_width(0.0, 1000.0), 800.0);
    assert_eq!(message_bubble_max_width(f64::NAN, f64::INFINITY), 534.0);

    assert!(message_single_line_char_budget(960.0, 15.0) >= 100);
    assert!(message_single_line_char_budget(320.0, 15.0) < 44);
    let fallback_budget = message_single_line_char_budget(f64::NAN, 0.0);
    assert!((32..=160).contains(&fallback_budget));
}
