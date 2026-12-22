use serde_json::{json, Value};
use zalo_rust::chat::{apply_message_deletions, merge_previews_and_deletions, ChatMessage, Thread};
use zalo_rust::store::{persist_received_messages, MessageStore};

const ME: &str = "7001";
const CLOUD: &str = "8001";
const SAME_TS: i64 = 1_799_000_000_000;

fn message(id: &str, client: &str, text: &str) -> ChatMessage {
    ChatMessage {
        id: id.into(),
        client_message_id: client.into(),
        text: text.into(),
        ts: SAME_TS,
        time: "12:30".into(),
        ..Default::default()
    }
}

fn cloud(messages: Vec<ChatMessage>) -> Thread {
    let mut thread = Thread {
        id: CLOUD.into(),
        name: "Cloud của tôi (Lưu trữ)".into(),
        preview: messages.last().map(|m| m.text.clone()).unwrap_or_default(),
        messages,
        ..Default::default()
    };
    thread.refresh_sidebar_presentation();
    thread
}

fn cloud_control() -> Value {
    json!({
        "msgType": "chat.delete", "msgId": "9200", "uidFrom": "0", "idTo": CLOUD,
        "content": [{"type": 1, "uidTo": ME, "uidFrom": "0", "globalDelMsgId": 9101, "clientDelMsgId": "1799000000001"}]
    })
}

#[test]
fn live_cloud_delete_removes_exact_target_and_old_control_bubble() {
    let mut threads = vec![cloud(vec![
        message("9102", "1799000000002", "keep at the same timestamp"),
        message("9101", "1799000000001", "remove"),
        message("9200", "", "[Tin nhắn]"),
    ])];
    threads[0].unread.unread_ids.extend(["9101".into(), "9102".into()]);
    let response = json!({"data": {"data": {"msgs": [cloud_control()]}}});
    let deletions = merge_previews_and_deletions(&mut threads, &response, Some(ME), Some(CLOUD));

    assert_eq!(deletions.len(), 2);
    assert_eq!(threads[0].messages.len(), 1);
    assert_eq!(threads[0].messages[0].id, "9102");
    assert_eq!(threads[0].presentation.last_message_id, "9102");
    assert_eq!(threads[0].preview, "keep at the same timestamp");
    assert_eq!(threads[0].unread.unread_ids.iter().collect::<Vec<_>>(), vec!["9102"]);
    let mut delayed_history = cloud(vec![message("9101", "1799000000001", "remove")]);
    assert!(apply_message_deletions(&mut delayed_history, &deletions));
    assert!(delayed_history.messages.is_empty());
    assert!(delayed_history.preview.is_empty());
}

#[test]
fn polling_routes_each_target_and_ignores_non_message_deletes() {
    let mut threads = Vec::new();
    let response = json!({"data": json!({"groupMsgs": [{
        "msgType": "chat.delete", "content": json!([
            {"type": "3", "uidTo": "g9001", "globalDelMsgId": "0", "clientDelMsgId": "1799000000001"},
            {"type": 3, "uidTo": "9002", "globalDelMsgId": "9101"},
            {"type": 4, "uidTo": "9003", "globalDelMsgId": "9101"},
            {"type": 3, "uidTo": "9004", "globalDelMsgId": -1}
        ]).to_string()
    }]}).to_string()});
    let deletions = merge_previews_and_deletions(&mut threads, &response, Some(ME), Some(CLOUD));
    assert!(threads.is_empty());
    assert_eq!(deletions.len(), 2);
    assert_eq!(deletions[0].thread_id, "9001");
    assert!(deletions[0].server_id.is_empty());
    assert_eq!(deletions[1].thread_id, "9002");
}

#[test]
fn persisted_removals_reject_stale_replays_and_repair_cached_sidebar() {
    let mut store = MessageStore::open(":memory:").unwrap();
    let old = cloud(vec![
        message("9102", "1799000000002", "keep"),
        message("9101", "1799000000001", "remove"),
        message("9200", "", "[Tin nhắn]"),
    ]);
    persist_received_messages(&mut store, std::slice::from_ref(&old)).unwrap();
    let mut summaries = vec![cloud(Vec::new())];
    let deletions = merge_previews_and_deletions(
        &mut summaries, &json!({"msgs": [cloud_control()]}), Some(ME), Some(CLOUD),
    );
    store.record_synced_message_deletions(&deletions).unwrap();
    store.record_synced_message_deletions(&deletions).unwrap();

    let replay = cloud(vec![
        message("out_1799000000001", "1799000000001", "pending alias"),
        message("9101", "1799000000001", "remove"),
        message("9200", "", "[Tin nhắn]"),
    ]);
    assert_eq!(persist_received_messages(&mut store, &[replay]).unwrap(), 0);
    let same_client_distinct_server = cloud(vec![message("9103", "1799000000001", "keep too")]);
    assert_eq!(persist_received_messages(&mut store, &[same_client_distinct_server]).unwrap(), 1);

    let rows = store.messages_for(CLOUD, 20).unwrap();
    assert_eq!(rows.len(), 2);
    assert!(rows.iter().all(|row| row.text.starts_with("keep")));
    let mut stale_sidebar = vec![Thread { messages: Vec::new(), ..old }];
    store.hydrate_thread_summaries(&mut stale_sidebar).unwrap();
    assert!(stale_sidebar[0].preview.starts_with("keep"));
    assert_ne!(stale_sidebar[0].presentation.last_message_id, "9200");
}
