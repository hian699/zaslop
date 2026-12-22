use crate::scheduler::{self, ScheduledMessage};
use crate::store::{MessageStore, SavedItem};

pub struct Snapshot {
    pub(super) saved: Vec<SavedItem>,
    pub(super) scheduled: Vec<ScheduledMessage>,
    pub(super) feedback: Option<&'static str>,
}

pub enum Request {
    Load,
    Save(String, String),
    Unsave(String),
    SaveReminder {
        id: String,
        thread: String,
        note: String,
        due_at: i64,
    },
    Schedule {
        id: Option<i64>,
        thread: String,
        name: String,
        is_group: bool,
        text: String,
        at: i64,
    },
    CancelSchedule(i64),
}

pub(crate) fn perform(uin: &str, request: Request) -> anyhow::Result<Snapshot> {
    anyhow::ensure!(
        crate::account_manager::is_safe_uin(uin),
        "Tài khoản không hợp lệ."
    );
    let path = crate::store::db_path_for_account(uin);
    let mut store = MessageStore::open(&path)?;
    store.ensure_storage_owner(uin)?;
    let now = crate::winui::util::now_unix();
    let feedback = match request {
        Request::Load => None,
        Request::Save(id, thread) => {
            store.save_message_item(&id, &thread, now)?;
            Some("Đã lưu tin nhắn.")
        }
        Request::Unsave(id) => {
            store.unsave_message_item(&id)?;
            Some("Đã bỏ lưu tin nhắn.")
        }
        Request::SaveReminder {
            id,
            thread,
            note,
            due_at,
        } => {
            anyhow::ensure!(store.is_message_saved(&id), "Tin nhắn không còn được lưu.");
            store.set_saved_note_due(&id, &thread, &note, due_at)?;
            Some("Đã lưu ghi chú và nhắc hẹn.")
        }
        Request::Schedule {
            id,
            thread,
            name,
            is_group,
            text,
            at,
        } => {
            scheduler::validate_scheduled_message(&thread, &text, at, now)?;
            if let Some(id) = id {
                anyhow::ensure!(
                    scheduler::update_scheduled_message(&path, id, &text, at)?,
                    "Tin nhắn đang gửi hoặc không còn trong hàng đợi."
                );
            } else {
                scheduler::schedule_message(&path, &thread, &name, is_group, &text, at, now)?;
            }
            Some("Đã lưu lịch gửi tin nhắn.")
        }
        Request::CancelSchedule(id) => {
            let removed = store.conn.execute(
                "DELETE FROM scheduled_messages WHERE id = ?1 AND status IN ('pending', 'failed')",
                [id],
            )?;
            anyhow::ensure!(
                removed != 0,
                "Tin nhắn đang gửi hoặc không còn trong hàng đợi."
            );
            Some("Đã hủy lịch gửi.")
        }
    };
    Ok(Snapshot {
        saved: store.list_saved_items(),
        scheduled: scheduler::list_pending_scheduled_on(&store.conn, None)?,
        feedback,
    })
}
