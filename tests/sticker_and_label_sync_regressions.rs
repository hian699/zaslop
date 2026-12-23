use serde_json::json;
use zalo_rust::call::decode_polled_control_events;
use zalo_rust::chat::{
    apply_label_assignment, build_conv_labels_update_params, extract_label_convers_controls,
    find_label_for_thread, normalize_zalo_label_color_rgb, parse_conv_labels_response,
    resolve_zalo_label_text, ConversationLabel,
};
use zalo_rust::gui::animated_media::{
    is_animated_gif, transcode_sprite_sheet_to_gif, STICKER_ANIM_MAX_DIM,
};

#[test]
fn sticker_anim_max_dim_preserves_high_res_sprites() {
    const {
        assert!(STICKER_ANIM_MAX_DIM >= 320);
    }
    let frame_w = 260u32;
    let frame_h = 260u32;
    let mut sheet = image::RgbaImage::new(frame_w * 2, frame_h);
    for y in 0..frame_h {
        for x in 0..frame_w {
            sheet.put_pixel(x, y, image::Rgba([220, 60, 40, 255]));
            sheet.put_pixel(x + frame_w, y, image::Rgba([40, 140, 240, 255]));
        }
    }
    let mut png_bytes = Vec::new();
    image::DynamicImage::ImageRgba8(sheet)
        .write_to(&mut std::io::Cursor::new(&mut png_bytes), image::ImageFormat::Png)
        .expect("encode sprite png");
    let (gif_bytes, first_frame) =
        transcode_sprite_sheet_to_gif(&png_bytes, 2, 120, STICKER_ANIM_MAX_DIM)
            .expect("transcode 260px sprite sheet");
    assert!(is_animated_gif(&gif_bytes));
    assert_eq!(first_frame.width(), 260);
    assert_eq!(first_frame.height(), 260);
    let decoded = image::load_from_memory(&gif_bytes).expect("decode output gif");
    assert_eq!(decoded.width(), 260);
    assert_eq!(decoded.height(), 260);
}

#[test]
fn parse_conv_labels_handles_string_array_and_object_shapes() {
    let string_resp = json!({
        "error_code": 0,
        "data": {
            "version": 12,
            "lastUpdateTime": 1700000000,
            "labelData": serde_json::to_string(&json!([
                { "id": 4, "textKey": "STR_LABEL_FRIEND", "color": "#7562d8", "offset": 3, "conversations": ["1001", "g9001"], "customFlag": 7 },
                { "id": 1, "textKey": "STR_LABEL_CUST", "color": "#d91b1b", "offset": 0, "conversations": ["2002"] },
                { "id": 7, "text": "SEP490", "color": "#15a85f", "offset": 1, "conversations": ["9002"] }
            ])).expect("serialize labelData")
        }
    });
    let snap = parse_conv_labels_response(&string_resp).expect("parse string labelData");
    assert_eq!(snap.version, 12);
    assert_eq!(snap.last_update_time, 1_700_000_000);
    assert_eq!(snap.labels.len(), 3);
    assert_eq!(snap.labels[0].id, 1);
    assert_eq!(snap.labels[0].text, "Khách hàng");
    assert_eq!(snap.labels[1].id, 7);
    assert_eq!(snap.labels[1].text, "SEP490");
    assert_eq!(snap.labels[2].id, 4);
    assert_eq!(snap.labels[2].text, "Bạn bè");
    assert_eq!(snap.labels[2].extra.get("customFlag"), Some(&json!(7)));

    let map_resp = json!({
        "error_code": 0,
        "data": {
            "version": 15,
            "labelData": {
                "a": { "id": 5, "textKey": "STR_LABEL_TODO", "color": "#f0b004", "offset": 2, "conversations": [3003] },
                "b": { "id": 2, "textKey": "STR_LABEL_FAMILY", "color": "#4bc377", "offset": 0, "conversations": [] }
            }
        }
    });
    let snap_map = parse_conv_labels_response(&map_resp).expect("parse object labelData");
    assert_eq!(snap_map.version, 15);
    assert_eq!(snap_map.labels.len(), 2);
    assert_eq!(snap_map.labels[0].text, "Gia đình");
    assert_eq!(snap_map.labels[1].text, "Trả lời sau");
    assert_eq!(snap_map.labels[1].conversations, vec!["3003"]);
}

#[test]
fn resolve_label_text_and_colors_match_zalo_buckets() {
    assert_eq!(resolve_zalo_label_text(Some("STR_LABEL_WORK"), "Work"), "Công việc");
    assert_eq!(resolve_zalo_label_text(Some("STR_LABEL_COWORKER"), "Co"), "Đồng nghiệp");
    assert_eq!(resolve_zalo_label_text(None, "  SEP490  "), "SEP490");

    assert_eq!(normalize_zalo_label_color_rgb("#d91b1b"), (217, 27, 27));
    assert_eq!(normalize_zalo_label_color_rgb("#F42D44"), (217, 27, 27));
    assert_eq!(normalize_zalo_label_color_rgb("#15a85f"), (75, 195, 119));
    assert_eq!(normalize_zalo_label_color_rgb("#ff8c04"), (255, 105, 5));
    assert_eq!(normalize_zalo_label_color_rgb("#7562d8"), (111, 63, 207));
    assert_eq!(normalize_zalo_label_color_rgb("#0068ff"), (0, 104, 255));
    assert_eq!(normalize_zalo_label_color_rgb("#123456"), (0x12, 0x34, 0x56));
    assert_eq!(normalize_zalo_label_color_rgb("invalid"), (111, 63, 207));
}

#[test]
fn assignment_and_update_params_round_trip_group_and_dm_ids() {
    let mut extra = serde_json::Map::new();
    extra.insert("keepField".to_string(), json!("preserved"));
    let labels = vec![
        ConversationLabel {
            id: 1,
            text: "Khách hàng".to_string(),
            text_key: Some("STR_LABEL_CUST".to_string()),
            color: "#d91b1b".to_string(),
            offset: 0,
            emoji: String::new(),
            conversations: vec!["111".to_string(), "g9999".to_string()],
            extra,
        },
        ConversationLabel {
            id: 2,
            text: "SEP490".to_string(),
            text_key: None,
            color: "#4bc377".to_string(),
            offset: 1,
            emoji: String::new(),
            conversations: vec![],
            extra: serde_json::Map::new(),
        },
    ];

    assert!(labels[0].contains_thread("9999", true));
    assert!(labels[0].contains_thread("g9999", true));
    assert!(!labels[0].contains_thread("9999", false));
    assert_eq!(find_label_for_thread(&labels, "9999", true).map(|l| l.id), Some(1));

    let reassigned = apply_label_assignment(&labels, "9999", true, Some(2));
    assert!(!reassigned[0].contains_thread("9999", true));
    assert!(reassigned[1].contains_thread("9999", true));
    assert_eq!(reassigned[1].conversations, vec!["g9999"]);

    let cleared = apply_label_assignment(&reassigned, "111", false, None);
    assert!(cleared[0].conversations.is_empty());

    let params = build_conv_labels_update_params(&cleared, 42, "test-imei").expect("build params");
    assert_eq!(params["version"], 42);
    assert_eq!(params["imei"], "test-imei");
    let raw_data = params["labelData"].as_str().expect("labelData string");
    let parsed: serde_json::Value = serde_json::from_str(raw_data).expect("valid labelData json");
    assert_eq!(parsed[0]["keepField"], "preserved");
    assert_eq!(parsed[0]["textKey"], "STR_LABEL_CUST");
    assert_eq!(parsed[1]["conversations"], json!(["g9999"]));
}

#[test]
fn label_convers_control_event_triggers_resync_flag() {
    let payload = json!({
        "controls": [
            {
                "content": serde_json::to_string(&json!({
                    "act_type": "label_convers",
                    "act": "update"
                })).expect("serialize content")
            }
        ]
    });
    assert!(extract_label_convers_controls(&payload));
    let initial = decode_polled_control_events(&payload, true, 1_700_000_000);
    assert!(initial.label_convers_needs_resync);
    let live = decode_polled_control_events(&payload, false, 1_700_000_000);
    assert!(live.label_convers_needs_resync);

    let unrelated = json!({
        "controls": [
            { "content": { "act_type": "pinned_convers", "act": "update" } }
        ]
    });
    assert!(!extract_label_convers_controls(&unrelated));
    assert!(!decode_polled_control_events(&unrelated, false, 1_700_000_000).label_convers_needs_resync);
}

#[test]
fn sticker_messages_disallow_reactions_while_text_and_gifs_remain_reactable() {
    use zalo_rust::chat::{is_sticker_like_message, ChatMessage};
    use zalo_rust::message_model::MessageKind;

    let base_msg = || ChatMessage {
        id: "8543437613506".to_string(),
        client_message_id: "1700000000000".to_string(),
        sender: "Bạn".to_string(),
        text: String::new(),
        ts: 1_700_000_000_000,
        ..Default::default()
    };

    let mut normal_sticker = base_msg();
    normal_sticker.sticker_id = Some(18009);
    normal_sticker.sticker_cate_id = Some(10130);
    assert!(is_sticker_like_message(&normal_sticker));

    let mut kind_sticker = base_msg();
    kind_sticker.kind = MessageKind::Sticker;
    assert!(is_sticker_like_message(&kind_sticker));

    let mut text_placeholder_sticker = base_msg();
    text_placeholder_sticker.text = "[Nhãn dán]".to_string();
    assert!(is_sticker_like_message(&text_placeholder_sticker));

    let mut text_msg = base_msg();
    text_msg.text = "Xin chào".to_string();
    assert!(!is_sticker_like_message(&text_msg));

    let mut gif_msg = base_msg();
    gif_msg.kind = MessageKind::Gif;
    gif_msg.sticker_id = Some(18009);
    assert!(!is_sticker_like_message(&gif_msg));

    #[cfg(target_os = "windows")]
    {
        use zalo_rust::winui::winui_message_can_react;

        assert!(!winui_message_can_react(&normal_sticker));
        assert!(!winui_message_can_react(&kind_sticker));

        let mut ami_sticker = base_msg();
        ami_sticker.link_thumb = Some("https://cdn.example/ami_fat_cat_01.png".to_string());
        assert!(!winui_message_can_react(&ami_sticker));

        assert!(!winui_message_can_react(&text_placeholder_sticker));
        assert!(winui_message_can_react(&text_msg));
        assert!(winui_message_can_react(&gif_msg));
    }
}
