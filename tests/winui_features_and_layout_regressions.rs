#![cfg(windows)]

use std::time::{Duration, Instant};

use zalo_rust::chat::ChatMessage;
use zalo_rust::winui::{
    clamp_popover_bounds, compute_wheel_scroll_target, compute_wheel_scroll_target_with_speed,
    default_settings_snapshot_for_test, next_timer_delay, palette_custom_colors_for_test,
    workspace_content_column_width, TimerNeeds,
};

#[test]
fn workspace_content_column_width_handles_narrow_normal_and_ultrawide() {
    assert_eq!(workspace_content_column_width(0.0, 760.0), 0.0);
    assert_eq!(workspace_content_column_width(30.0, 760.0), 0.0);
    assert_eq!(workspace_content_column_width(500.0, 760.0), 460.0);
    assert_eq!(workspace_content_column_width(1500.0, 760.0), 760.0);
    assert_eq!(workspace_content_column_width(f64::NAN, 760.0), 0.0);
    assert_eq!(workspace_content_column_width(900.0, f64::INFINITY), 860.0);
}

#[test]
fn clamp_popover_bounds_keeps_popover_inside_pane() {
    let (w, h, left) = clamp_popover_bounds(320.0, 260.0, 400.0, 360.0, 200.0);
    assert!(w <= 320.0 && w > 0.0);
    assert!(h <= 260.0 && h > 0.0);
    assert!(left >= 0.0);
    assert!(left + w <= 320.0 + 1e-6);

    let (w2, h2, left2) = clamp_popover_bounds(900.0, 600.0, 340.0, 380.0, 120.0);
    assert_eq!((w2, h2, left2), (340.0, 380.0, 120.0));
}

#[test]
fn wheel_scroll_speed_scales_step_and_clamps_bounds() {
    let now = Instant::now();
    let base = compute_wheel_scroll_target(600.0, 4000.0, 1000.0, -120, 1, None, now)
        .map(|(y, _)| y)
        .unwrap_or(0.0);
    let faster = compute_wheel_scroll_target_with_speed(
        600.0, 4000.0, 1000.0, -120, 1, None, now, 2.0,
    )
    .map(|(y, _)| y)
    .unwrap_or(0.0);
    let slower = compute_wheel_scroll_target_with_speed(
        600.0, 4000.0, 1000.0, -120, 1, None, now, 0.5,
    )
    .map(|(y, _)| y)
    .unwrap_or(0.0);
    assert!(faster > base);
    assert!(base > slower);
    assert!(slower > 1000.0);

    let invalid = compute_wheel_scroll_target_with_speed(
        600.0,
        4000.0,
        1000.0,
        -120,
        1,
        None,
        now,
        f32::NAN,
    )
    .map(|(y, _)| y)
    .unwrap_or(0.0);
    assert_eq!(invalid, base);
}

#[test]
fn timer_schedules_recording_and_active_call_intervals() {
    let now = Instant::now();
    assert_eq!(
        next_timer_delay(
            now,
            TimerNeeds {
                voice_recording: true,
                ..TimerNeeds::default()
            }
        ),
        Some(Duration::from_millis(100))
    );
    assert_eq!(
        next_timer_delay(
            now,
            TimerNeeds {
                call_active: true,
                ..TimerNeeds::default()
            }
        ),
        Some(Duration::from_secs(1))
    );
    assert_eq!(
        next_timer_delay(
            now,
            TimerNeeds {
                voice_recording: true,
                call_active: true,
                ..TimerNeeds::default()
            }
        ),
        Some(Duration::from_millis(100))
    );
}

#[test]
fn app_settings_defaults_and_url_extraction_are_safe() {
    let (scroll_speed, has_pin, tray_mode) = default_settings_snapshot_for_test();
    assert!((0.5..=4.0).contains(&scroll_speed));
    assert_eq!(tray_mode, zalo_rust::gui::TrayBubbleMode::Full);
    assert!(!has_pin);

    let msg = ChatMessage {
        id: "m1".into(),
        text: "hello https://example.com/a".into(),
        ..Default::default()
    };
    assert_eq!(
        zalo_rust::chat::extract_first_url(&msg.text).as_deref(),
        Some("https://example.com/a")
    );
}

#[test]
fn hidden_chat_pin_roundtrip_and_in_memory_sqlite() {
    let mut store =
        zalo_rust::store::MessageStore::open(":memory:").expect("in-memory sqlite should open");
    store
        .set_group_note("g1", "note-test", 100)
        .expect("set_group_note");
    assert_eq!(store.get_group_note("g1"), "note-test");
    assert!(store.add_group_watch("g1", "Deploy").expect("add watch"));
    assert_eq!(store.list_group_watch("g1"), vec!["deploy".to_owned()]);

    let (salt, hash) =
        zalo_rust::app_lock::create_hidden_pin_digest("1234").expect("pin digest creation");
    assert!(zalo_rust::app_lock::hidden_chat_requires_pin(
        true, &salt, &hash
    ));
    assert!(zalo_rust::app_lock::verify_hidden_pin_digest(
        "1234", &salt, &hash
    ));
    assert!(!zalo_rust::app_lock::verify_hidden_pin_digest(
        "9999", &salt, &hash
    ));
    assert!(!zalo_rust::app_lock::hidden_chat_requires_pin(
        true, &salt, ""
    ));
}

#[test]
fn custom_palette_applies_valid_hex_and_ignores_invalid_hex() {
    let base = palette_custom_colors_for_test(true, None, None, None, None);

    let applied = palette_custom_colors_for_test(
        true,
        Some("#112233"),
        Some("#445566"),
        Some("#778899"),
        Some("#AABBCC"),
    );
    assert_eq!(applied.0, (0x11, 0x22, 0x33));
    assert_eq!(applied.1, (0x44, 0x55, 0x66));
    assert_eq!(applied.2, (0x77, 0x88, 0x99));
    assert_eq!(applied.3, (0xAA, 0xBB, 0xCC));

    assert_eq!(
        palette_custom_colors_for_test(true, Some("not-a-color"), Some("#XYZ"), None, None),
        base
    );
}

#[test]
fn ui_lang_and_tray_bubble_mode_work() {
    let vi = zalo_rust::gui::UiLang::from_setting("Tiếng Việt");
    let en = zalo_rust::gui::UiLang::from_setting("English");
    assert_eq!(vi.pick("Tin nhắn", "Messages"), "Tin nhắn");
    assert_eq!(en.pick("Tin nhắn", "Messages"), "Messages");

    let modes = [
        zalo_rust::gui::TrayBubbleMode::Full,
        zalo_rust::gui::TrayBubbleMode::Simple,
        zalo_rust::gui::TrayBubbleMode::Off,
    ];
    assert_ne!(modes[0], modes[1]);
    assert_ne!(modes[1], modes[2]);
}

#[test]
fn in_memory_thread_script_crud_roundtrip() {
    let mut store =
        zalo_rust::store::MessageStore::open(":memory:").expect("in-memory sqlite should open");
    let sid = store
        .save_thread_script("t1", "Hello", "print(\"hi\");", "manual", "", true)
        .expect("save_thread_script");
    assert!(sid > 0);
    let scripts = store.list_thread_scripts("t1");
    assert_eq!(scripts.len(), 1);
    assert!(scripts[0].enabled);

    store
        .set_thread_script_enabled(sid, false)
        .expect("set_thread_script_enabled");
    assert!(!store.list_thread_scripts("t1")[0].enabled);

    store
        .delete_thread_script(sid, "t1")
        .expect("delete_thread_script");
    assert!(store.list_thread_scripts("t1").is_empty());
}
