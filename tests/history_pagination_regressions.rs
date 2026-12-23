use zalo_rust::chat::{ChatMessage, Thread, VanishSetting};
use zalo_rust::history_sync::{
    compute_local_db_window, decide_history_load_outcome, history_window_edge, is_server_msg_id,
    next_cloud_page_action, next_escalated_db_window, oldest_server_msg_id,
    should_auto_hydrate_thread, trim_below_window, CloudPageAction, HistoryLoadOutcome,
};
use zalo_rust::store::{persist_received_messages, MessageStore, StoredMessage, StoredThread};

fn sample_stored_msg(thread_id: &str, msg_id: &str, text: &str, ts: i64) -> StoredMessage {
    StoredMessage {
        msg_id: msg_id.into(),
        thread_id: thread_id.into(),
        sender_id: "u1".into(),
        sender_name: "Alice".into(),
        text: text.into(),
        msg_type: "chat.text".into(),
        ts,
        is_outgoing: false,
        raw_json: String::new(),
    }
}

#[test]
fn oldest_server_msg_id_skips_local_synthetic_ids() {
    let msgs = vec![
        ChatMessage {
            id: "out_1700000001".into(),
            ..Default::default()
        },
        ChatMessage {
            id: "msg_1700000002".into(),
            ..Default::default()
        },
        ChatMessage {
            id: "0".into(),
            ..Default::default()
        },
        ChatMessage {
            id: "500100".into(),
            ..Default::default()
        },
        ChatMessage {
            id: "500200".into(),
            ..Default::default()
        },
    ];
    assert!(!is_server_msg_id(""));
    assert!(!is_server_msg_id("0"));
    assert!(!is_server_msg_id("out_1700000001"));
    assert!(is_server_msg_id("500100"));
    assert_eq!(oldest_server_msg_id(&msgs).as_deref(), Some("500100"));
}

#[test]
fn count_messages_tracks_total_rows_beyond_page_limit() {
    let mut store = MessageStore::open(":memory:").unwrap();
    for i in 1..=5 {
        store
            .upsert_message(&sample_stored_msg(
                "t_count",
                &format!("{}", 1000 + i),
                &format!("msg {i}"),
                i * 1000,
            ))
            .unwrap();
    }
    assert_eq!(store.count_messages("t_count").unwrap(), 5); // (INV-4)
    assert_eq!(store.count_messages("t_missing").unwrap(), 0);
    let page = store.messages_for("t_count", 2).unwrap();
    assert_eq!(page.len(), 2);
    assert!(store.count_messages("t_count").unwrap() > page.len());
}

#[test]
fn oldest_msg_id_skips_zero_and_synthetic_ids() {
    let mut store = MessageStore::open(":memory:").unwrap();
    store
        .upsert_message(&sample_stored_msg("t_zero", "0", "zero id", 1000))
        .unwrap();
    store
        .upsert_message(&sample_stored_msg(
            "t_zero",
            "out_1700000001",
            "local echo",
            2000,
        ))
        .unwrap();
    assert_eq!(store.oldest_msg_id("t_zero"), None);

    store
        .upsert_message(&sample_stored_msg("t_zero", "500100", "real older", 3000))
        .unwrap();
    store
        .upsert_message(&sample_stored_msg("t_zero", "500200", "real newer", 4000))
        .unwrap();
    assert_eq!(store.oldest_msg_id("t_zero").as_deref(), Some("500100"));
}

#[test]
fn hydrate_single_thread_returns_raw_rows_before_ram_dedup() {
    let mut store = MessageStore::open(":memory:").unwrap();
    // Target thread has 3 raw SQLite rows where two share identical text within 5 seconds,
    // so RAM dedup collapses them into 2 messages while raw_rows remains 3.
    store
        .upsert_message(&sample_stored_msg("t_target", "1001", "hello", 10_000))
        .unwrap();
    store
        .upsert_message(&sample_stored_msg("t_target", "1002", "hello", 12_000))
        .unwrap();
    store
        .upsert_message(&sample_stored_msg("t_target", "1003", "world", 20_000))
        .unwrap();
    // Unrelated thread rows must not leak into the target thread.
    store
        .upsert_message(&sample_stored_msg("t_other", "2001", "other msg", 15_000))
        .unwrap();

    let mut target = Thread {
        id: "t_target".into(),
        ..Default::default()
    };
    let raw_rows = store.hydrate_single_thread(&mut target, 50).unwrap();
    assert_eq!(raw_rows, 3); // (INV-4)
    assert_eq!(target.messages.len(), 2);
    assert!(target.messages.iter().all(|m| m.text != "other msg"));
}

#[test]
fn next_cloud_page_action_continues_when_page_has_no_new_messages_but_cursor_advances() {
    assert_eq!(
        next_cloud_page_action("500100", false, 20, 20, true, false, Some("499900".into())),
        CloudPageAction::Continue {
            next_cursor: "499900".into(),
            next_is_old: false,
        }
    );

    // Cold-storage transition (`isOld = 0` -> `1`) retries the same cursor via getoldv2.
    assert_eq!(
        next_cloud_page_action("500100", false, 20, 20, true, true, Some("500100".into())),
        CloudPageAction::SwitchToOldStorage
    );

    // Server explicitly says no more pages.
    assert_eq!(
        next_cloud_page_action("500100", true, 20, 25, false, true, Some("499900".into())),
        CloudPageAction::Exhausted
    );

    // Non-advancing or invalid ("0") cursor with more_after=true is Stalled (retryable),
    // NOT Exhausted, so it never permanently locks out load-more.
    assert_eq!(
        next_cloud_page_action("500100", true, 20, 20, true, true, Some("500100".into())),
        CloudPageAction::Stalled
    );
    assert_eq!(
        next_cloud_page_action("500100", true, 20, 20, true, true, Some("0".into())),
        CloudPageAction::Stalled
    );
    assert_eq!(
        next_cloud_page_action("500100", true, 20, 20, true, true, None),
        CloudPageAction::Stalled
    );
}

#[test]
fn decide_history_load_outcome_never_locks_out_on_transient_error() {
    assert_eq!(
        decide_history_load_outcome(true, true, 20, 20, 20, 500, true, true),
        HistoryLoadOutcome::TransientError
    );
    assert_eq!(
        decide_history_load_outcome(true, true, 20, 20, 20, 500, false, true),
        HistoryLoadOutcome::TransientError
    );
}

#[test]
fn decide_history_load_outcome_uses_raw_rows_for_local_exhaustion_and_silences_dm_auto_hydrate() {
    // RAM dedup shrank 20 raw rows to 18 messages, but raw_db_rows (20) < load_limit (500)
    // still detects local exhaustion cleanly so ReachedStart fires when server is exhausted.
    assert_eq!(
        decide_history_load_outcome(true, true, 18, 18, 20, 500, true, false),
        HistoryLoadOutcome::ReachedStart
    );

    // If SQLite hit the query cap (`raw_db_rows == load_limit`), local DB may still have older rows.
    assert_eq!(
        decide_history_load_outcome(true, true, 20, 20, 500, 500, true, false),
        HistoryLoadOutcome::Silent
    );

    // 1-1 DM auto-hydrate with no new messages must not spam the status bar.
    assert_eq!(
        decide_history_load_outcome(false, false, 10, 10, 10, 500, false, false),
        HistoryLoadOutcome::Silent
    );

    // Explicit user click on 1-1 DM shows the local-exhausted hint.
    assert_eq!(
        decide_history_load_outcome(false, true, 10, 10, 10, 500, false, false),
        HistoryLoadOutcome::DirectChatLocalExhausted
    );

    // Delivering additional messages always reports LoadedMore.
    assert_eq!(
        decide_history_load_outcome(false, false, 10, 35, 35, 500, false, false),
        HistoryLoadOutcome::LoadedMore { added: 25 }
    );
}

#[test]
fn should_auto_hydrate_thread_hydrates_dm_once_then_stops_on_subsequent_clicks() {
    // First time opening a 1-1 DM triggers one-shot hydration.
    assert!(should_auto_hydrate_thread(true, 12, false, false));
    // Once recorded in `hydrated_threads`, clicking back and forth does not re-trigger,
    // even though 1-1 DMs do not set `history_reached_start`.
    assert!(!should_auto_hydrate_thread(true, 12, true, false));
    // Even for an empty thread, `already_hydrated = true` prevents infinite loops.
    assert!(!should_auto_hydrate_thread(true, 0, true, false));
    // Threads marked reached_start do not auto-hydrate.
    assert!(!should_auto_hydrate_thread(true, 12, false, true));
}

#[test]
fn should_auto_hydrate_thread_hydrates_first_open_past_preload_count() {
    // A poll can leave 70 rows around a hole; the count must not stand in for hydration.
    let past_preload = MessageStore::PRELOAD_MSGS + 50;
    assert!(should_auto_hydrate_thread(true, past_preload, false, false));
}

#[test]
fn local_db_window_escalates_past_duplicate_window_and_resets_on_progress() {
    let first = compute_local_db_window(20, 0);
    assert_eq!(first, 500);
    // Full raw window (500 rows) collapsed to 20 deduped messages -> escalate next click to 800.
    let escalated = next_escalated_db_window(first, 500, 20, 20);
    assert_eq!(escalated, Some(800));
    assert_eq!(compute_local_db_window(20, escalated.unwrap()), 800);

    // Once new messages are delivered or DB is exhausted (< load_limit), escalation resets.
    assert_eq!(next_escalated_db_window(800, 800, 45, 20), None);
    assert_eq!(next_escalated_db_window(800, 620, 20, 20), None);
}

#[test]
fn history_persist_preserves_stored_vanish_and_read_point() {
    let mut store = MessageStore::open(":memory:").unwrap();
    store
        .upsert_thread_with_vanish_intent(
            &StoredThread {
                thread_id: "t_vanish".into(),
                name: "Group A".into(),
                is_group: true,
                last_ts: 10_000,
                vanish_duration_sec: 3600,
                vanish_started_at_sec: 1_700_000_000,
                last_read_msg_id: "999999".into(),
            },
            true,
        )
        .unwrap();

    // Simulate a stale history snapshot with older vanish settings and older read point.
    let mut stale_snapshot = Thread {
        id: "t_vanish".into(),
        name: "Group A".into(),
        is_group: true,
        vanish: Some(VanishSetting {
            duration_sec: 60,
            started_at_sec: 1_600_000_000,
        }),
        ..Default::default()
    };
    stale_snapshot.unread.last_seen_id = Some("111111".into());
    stale_snapshot.messages.push(ChatMessage {
        id: "500001".into(),
        sender: "Alice".into(),
        text: "older history msg".into(),
        ts: 5_000,
        ..Default::default()
    });

    persist_received_messages(&mut store, &[stale_snapshot]).unwrap();

    let mut reloaded = Thread {
        id: "t_vanish".into(),
        ..Default::default()
    };
    store.hydrate_single_thread(&mut reloaded, 50).unwrap();
    assert_eq!(reloaded.vanish.as_ref().map(|v| v.duration_sec), Some(3600));
    assert_eq!(
        reloaded.vanish.as_ref().map(|v| v.started_at_sec),
        Some(1_700_000_000)
    );
    assert_eq!(reloaded.unread.last_seen_id.as_deref(), Some("999999"));
    assert_eq!(reloaded.messages.len(), 1);
}

const BASE_TS: i64 = 1_700_000_000_000;

fn row(i: i64) -> ChatMessage {
    ChatMessage {
        id: format!("{}", 10_000 + i),
        text: format!("{}", 10_000 + i),
        ts: BASE_TS + i * 1000,
        ..Default::default()
    }
}

#[test]
fn history_load_trims_a_stale_block_held_below_the_window() {
    // 1500 stored rows; the GUI holds the newest 50 plus a stale block of the oldest 20.
    let mut store = MessageStore::open(":memory:").unwrap();
    for i in 1..=1500_i64 {
        let id = format!("{}", 10_000 + i);
        store
            .upsert_message(&sample_stored_msg("900001", &id, &id, BASE_TS + i * 1000))
            .unwrap();
    }
    let mut held = Thread {
        id: "900001".into(),
        is_group: true,
        messages: (1..=20).chain(1451..=1500).map(row).collect(),
        ..Default::default()
    };
    // Worker side: the usual newest-window read.
    let load_limit = compute_local_db_window(held.messages.len(), 0);
    let mut loaded = Thread {
        id: "900001".into(),
        is_group: true,
        ..Default::default()
    };
    let raw = store.hydrate_single_thread(&mut loaded, load_limit).unwrap();
    let edge = history_window_edge(true, raw, load_limit, &loaded.messages).unwrap();
    // GUI side: merge, then trim.
    zalo_rust::chat::merge_thread_into(&mut held, loaded, true);
    trim_below_window(&mut held.messages, edge);
    assert_eq!(held.messages.len(), load_limit);
    assert_eq!(held.messages.first().unwrap().id, row(1001).id);
    assert_eq!(held.messages.last().unwrap().id, row(1500).id);
}

#[test]
fn history_window_edge_only_trusts_a_full_successful_read() {
    let delivered = [row(5), row(3), ChatMessage::default()];
    assert_eq!(history_window_edge(true, 500, 500, &delivered), Some(row(3).ts));
    // A failed read or a short one (every stored row delivered) keeps everything held.
    assert_eq!(history_window_edge(false, 500, 500, &delivered), None);
    assert_eq!(history_window_edge(true, 499, 500, &delivered), None);
    assert_eq!(history_window_edge(true, 500, 500, &[]), None);
}

#[test]
fn trim_below_window_keeps_untimed_rows_and_reads_seconds_as_milliseconds() {
    let untimed = ChatMessage {
        id: "pending".into(),
        ..Default::default()
    };
    let legacy_seconds = ChatMessage {
        id: "legacy".into(),
        ts: (BASE_TS + 10_000) / 1000,
        ..Default::default()
    };
    let mut messages = vec![row(1), untimed, legacy_seconds, row(20)];
    trim_below_window(&mut messages, BASE_TS + 10_000);
    let ids: Vec<_> = messages.iter().map(|m| m.id.as_str()).collect();
    assert_eq!(ids, ["pending", "legacy", row(20).id.as_str()]);
}

#[test]
fn finalize_cloud_messages_response_parses_string_data_and_checks_inner_errors() {
    let ok_str = serde_json::json!({
        "error_code": 0,
        "data": r#"{"hasMore":1,"isOld":0,"msgs":[]}"#
    });
    let parsed = zalo_rust::chat::finalize_cloud_messages_response(ok_str).unwrap();
    assert_eq!(parsed["data"]["hasMore"], 1);
    assert_eq!(
        zalo_rust::chat::parse_cloud_page_meta(&parsed),
        (true, false, None)
    );

    let stop_retry = serde_json::json!({
        "error_code": -69,
        "error_message": "stop retry"
    });
    let err_stop = zalo_rust::chat::finalize_cloud_messages_response(stop_retry).unwrap_err();
    assert!(zalo_rust::chat::is_cloud_stop_retry(&err_stop));

    for code in [114_i64, 600_i64] {
        let transient = serde_json::json!({
            "error_code": code,
            "error_message": "temporary error"
        });
        let err = zalo_rust::chat::finalize_cloud_messages_response(transient).unwrap_err();
        assert!(!zalo_rust::chat::is_cloud_stop_retry(&err));
        let se = err
            .downcast_ref::<zalo_rust::session::SessionError>()
            .expect("expected SessionError");
        assert_eq!(se.code, code);
    }
}

#[test]
fn cloud_message_candidates_and_cookie_seeding_cover_failover_host() {
    let mut s = zalo_rust::session::Session::new(false, false, false).unwrap();
    assert_eq!(
        s.domains.cloud_msg,
        zalo_rust::endpoints::GROUP_CLOUD_MESSAGE
    );
    s.domains.cloud_msg = zalo_rust::endpoints::GROUP_CLOUD_MESSAGE_FALLBACK.into();
    let candidates = s.domains.candidates("group_cloud_message");
    assert!(candidates
        .iter()
        .any(|h| h == zalo_rust::endpoints::GROUP_CLOUD_MESSAGE));
    assert!(candidates
        .iter()
        .any(|h| h == zalo_rust::endpoints::GROUP_CLOUD_MESSAGE_FALLBACK));

    s.seed_zpw_sek_cookies("dummy_test_sek");
    let primary_url = reqwest::Url::parse(zalo_rust::endpoints::GROUP_CLOUD_MESSAGE).unwrap();
    let fallback_url =
        reqwest::Url::parse(zalo_rust::endpoints::GROUP_CLOUD_MESSAGE_FALLBACK).unwrap();
    let primary_cookie = reqwest::cookie::CookieStore::cookies(&*s.jar, &primary_url);
    let fallback_cookie = reqwest::cookie::CookieStore::cookies(&*s.jar, &fallback_url);
    assert!(primary_cookie
        .and_then(|v| v.to_str().ok().map(str::to_string))
        .is_some_and(|c| c.contains("zpw_sek=dummy_test_sek")));
    assert!(fallback_cookie
        .and_then(|v| v.to_str().ok().map(str::to_string))
        .is_some_and(|c| c.contains("zpw_sek=dummy_test_sek")));
}

#[test]
fn next_cloud_page_action_switches_to_old_storage_when_cursor_stalls_even_with_new_rows() {
    assert_eq!(
        next_cloud_page_action("500100", false, 20, 45, true, true, Some("500100".into())),
        CloudPageAction::SwitchToOldStorage
    );
    assert_eq!(
        next_cloud_page_action("500100", false, 20, 45, true, true, None),
        CloudPageAction::SwitchToOldStorage
    );
    assert_eq!(
        next_cloud_page_action("500100", true, 20, 45, true, true, Some("500100".into())),
        CloudPageAction::Stalled
    );
}

#[test]
fn oldest_server_msg_id_prefers_timed_messages_over_untimed_stubs() {
    let msgs = vec![
        ChatMessage {
            id: "100".into(),
            ts: 0,
            ..Default::default()
        },
        ChatMessage {
            id: "out_1700000001".into(),
            ts: 1_000,
            ..Default::default()
        },
        ChatMessage {
            id: "500100".into(),
            ts: 2_000,
            ..Default::default()
        },
        ChatMessage {
            id: "500200".into(),
            ts: 3_000,
            ..Default::default()
        },
    ];
    assert_eq!(oldest_server_msg_id(&msgs).as_deref(), Some("500100"));

    let only_untimed = vec![ChatMessage {
        id: "100".into(),
        ts: 0,
        ..Default::default()
    }];
    assert_eq!(oldest_server_msg_id(&only_untimed).as_deref(), Some("100"));
}

#[cfg(target_os = "windows")]
#[test]
fn winui_load_older_windowing_steps_past_400_without_premature_lockout() {
    use zalo_rust::winui::{
        can_load_older_messages, plan_load_older_step, LoadOlderStep, WINUI_MESSAGE_WINDOW_STEP,
    };

    assert_eq!(WINUI_MESSAGE_WINDOW_STEP, 80);
    assert!(!can_load_older_messages(0, 80, false));
    assert!(can_load_older_messages(480, 80, true));
    assert_eq!(
        plan_load_older_step(480, 80, false),
        LoadOlderStep {
            next_window: 160,
            fetch_remote: false,
            already_at_start: false,
        }
    );
    assert_eq!(
        plan_load_older_step(480, 400, true),
        LoadOlderStep {
            next_window: 480,
            fetch_remote: false,
            already_at_start: false,
        }
    );
    assert_eq!(
        plan_load_older_step(480, 480, false),
        LoadOlderStep {
            next_window: 560,
            fetch_remote: true,
            already_at_start: false,
        }
    );
    assert!(!can_load_older_messages(480, 480, true));
    assert_eq!(
        plan_load_older_step(480, 480, true),
        LoadOlderStep {
            next_window: 480,
            fetch_remote: false,
            already_at_start: true,
        }
    );
}
