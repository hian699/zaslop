use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::sync::Arc;

use zeroize::Zeroizing;

use super::{BannerKind, WinUiApp, WorkerCmd};
use crate::chat::{merge_thread_into, Thread};

#[derive(Default)]
pub(super) struct SyncState {
    pub(super) phone_progress: f32,
    pub(super) phone_status: String,
    pub(super) phone_last_report: Option<crate::history_sync::PhoneSyncReport>,
    pub(super) backup_file: Option<PathBuf>,
    pub(super) backup_key: Zeroizing<String>,
    pub(super) backup_status: String,
    pub(super) backup_operation: Option<Arc<crate::gui::BackupOperation>>,
}

#[derive(Clone)]
pub(in crate::winui) enum Action {
    OpenSettings,
    StartPhoneSync,
    ResendPhoneSync,
    CancelPhoneSync,
    StartGroupCloudSync,
    CancelGroupCloudSync,
    PickBackupFile,
    BackupKeyChanged(Zeroizing<String>),
    RecoverBackupKey,
    ImportBackup,
    CancelBackup,
}

pub(super) fn is_phone_sync_running() -> bool {
    crate::history_sync::PHONE_SYNC_RUNNING.load(Ordering::Relaxed)
}

pub(super) fn is_group_sync_running() -> bool {
    crate::history_sync::RUNNING.load(Ordering::Relaxed)
}

impl WinUiApp {
    pub(super) fn is_sync_active(&self) -> bool {
        is_phone_sync_running() || is_group_sync_running() || self.sync.backup_operation.is_some()
    }

    pub(super) fn reset_sync_state(&mut self) {
        if let Some(operation) = self.sync.backup_operation.take() {
            operation.cancel();
        }
        self.sync = SyncState::default();
    }

    fn matches_backup_operation(&self, operation: &Arc<crate::gui::BackupOperation>) -> bool {
        !self.app_locked
            && self.is_logged_in
            && !self.account_switch_in_flight
            && self
                .sync
                .backup_operation
                .as_ref()
                .is_some_and(|current| Arc::ptr_eq(current, operation))
            && operation.matches_account(&self.user_uin)
    }

    fn start_backup_operation(
        &mut self,
        status: &str,
        build: impl FnOnce(Arc<crate::gui::BackupOperation>) -> WorkerCmd,
    ) {
        if self.app_locked
            || !self.is_logged_in
            || self.account_switch_in_flight
            || self.user_uin.is_empty()
            || self.sync.backup_operation.is_some()
        {
            return;
        }
        let operation = Arc::new(crate::gui::BackupOperation::new(self.user_uin.clone()));
        if Self::send_worker(build(Arc::clone(&operation))) {
            self.sync.backup_operation = Some(operation);
            self.sync.backup_status = status.to_string();
        } else {
            self.set_banner(
                BannerKind::Error,
                "Không thể gửi yêu cầu xử lý bản sao lưu.",
            );
        }
    }

    pub(super) fn update_sync(&mut self, action: Action) {
        if self.app_locked || !self.is_logged_in || self.account_switch_in_flight {
            return;
        }
        match action {
            Action::OpenSettings => {
                if self.settings_open && self.settings_category == 3 {
                    self.close_settings();
                } else {
                    self.open_settings(3);
                }
            }
            Action::StartPhoneSync => {
                if is_phone_sync_running() {
                    self.set_banner(BannerKind::Info, "Tiến trình đồng bộ điện thoại đang chạy.");
                    return;
                }
                self.sync.phone_progress = 0.05;
                self.sync.phone_status =
                    "Đang gửi yêu cầu đồng bộ tin nhắn tới điện thoại…".to_string();
                self.sync.phone_last_report = None;
                let threads = self.threads.clone();
                if Self::send_worker(WorkerCmd::SyncPhoneMessages {
                    threads,
                    send_phone_prompt: true,
                }) {
                    self.set_banner(
                        BannerKind::Info,
                        "Đang yêu cầu đồng bộ tin nhắn từ điện thoại…",
                    );
                } else {
                    self.sync.phone_progress = 0.0;
                    self.set_banner(
                        BannerKind::Error,
                        "Không thể gửi yêu cầu đồng bộ tin nhắn tới điện thoại.",
                    );
                }
            }
            Action::ResendPhoneSync => {
                let threads = self.threads.clone();
                if Self::send_worker(WorkerCmd::ResendPhoneSyncRequest { threads }) {
                    self.sync.phone_progress = 0.05;
                    self.sync.phone_status =
                        "Đang gửi lại yêu cầu đồng bộ tin nhắn tới điện thoại…".to_string();
                    self.sync.phone_last_report = None;
                    self.set_banner(
                        BannerKind::Info,
                        "Đang gửi lại yêu cầu đồng bộ tới điện thoại…",
                    );
                } else {
                    self.set_banner(
                        BannerKind::Error,
                        "Tiến trình nền không khả dụng — không thể gửi lại yêu cầu đồng bộ.",
                    );
                }
            }
            Action::CancelPhoneSync => {
                crate::history_sync::PHONE_SYNC_CANCEL.store(true, Ordering::Relaxed);
                self.set_banner(
                    BannerKind::Info,
                    "Đang dừng đồng bộ tin nhắn từ điện thoại…",
                );
            }
            Action::StartGroupCloudSync => {
                if is_group_sync_running() {
                    self.set_banner(
                        BannerKind::Info,
                        "Tiến trình đồng bộ Nhóm & Cloud đang chạy.",
                    );
                    return;
                }
                let threads: Vec<(String, String, bool)> = self
                    .threads
                    .iter()
                    .filter(|t| {
                        t.is_group
                            || crate::chat::is_cloud_thread(t, &self.user_uin)
                            || t.name.contains("Cloud của tôi")
                    })
                    .map(|t| (t.id.clone(), t.name.clone(), t.is_group))
                    .collect();
                let count = threads.len();
                if Self::send_worker(WorkerCmd::SyncHistory { threads }) {
                    self.set_banner(
                        BannerKind::Info,
                        format!("Bắt đầu đồng bộ lịch sử {count} hội thoại nhóm/Cloud…"),
                    );
                } else {
                    self.set_banner(
                        BannerKind::Error,
                        "Không thể bắt đầu đồng bộ lịch sử Nhóm & Cloud.",
                    );
                }
            }
            Action::CancelGroupCloudSync => {
                crate::history_sync::CANCEL.store(true, Ordering::Relaxed);
                self.set_banner(BannerKind::Info, "Đang dừng đồng bộ lịch sử Nhóm & Cloud…");
            }
            Action::PickBackupFile => {
                self.start_backup_operation("Đang chọn bản sao lưu…", |operation| {
                    WorkerCmd::PickDesktopBackup { operation }
                });
            }
            Action::BackupKeyChanged(value) => {
                self.sync.backup_key = value;
            }
            Action::RecoverBackupKey => {
                let Some(path) = self.sync.backup_file.clone() else {
                    return;
                };
                self.start_backup_operation("Đang mở Zalo và tìm khóa…", |operation| {
                    WorkerCmd::RecoverDesktopBackupKey { path, operation }
                });
            }
            Action::ImportBackup => {
                let Some(path) = self.sync.backup_file.clone() else {
                    return;
                };
                if self.sync.backup_key.len() != 32 {
                    return;
                }
                let key = Zeroizing::new(std::mem::take(&mut *self.sync.backup_key));
                self.start_backup_operation("Đang nhập bản sao lưu…", |operation| {
                    WorkerCmd::ImportDesktopBackup {
                        path,
                        key,
                        operation,
                    }
                });
            }
            Action::CancelBackup => {
                if let Some(operation) = &self.sync.backup_operation {
                    operation.cancel();
                    self.sync.backup_status = "Đang dừng tác vụ…".to_string();
                }
            }
        }
    }

    pub(super) fn handle_phone_sync_progress(
        &mut self,
        uin: String,
        progress: f32,
        status: String,
    ) {
        if !uin.is_empty() && self.user_uin != uin {
            return;
        }
        self.sync.phone_progress = progress;
        self.sync.phone_status = status.clone();
        self.status_msg = status;
    }
}

pub(in crate::winui) struct PhoneSyncFinished {
    pub(super) uin: String,
    pub(super) threads: Vec<Thread>,
    pub(super) protocol: crate::history_sync::PhoneSyncProtocol,
    pub(super) added: usize,
    pub(super) phone_added: usize,
    pub(super) cloud_added: usize,
    pub(super) active_threads: usize,
    pub(super) conversations_discovered: usize,
    pub(super) cancelled: bool,
    pub(super) failure_reason: Option<crate::sync_state::SyncFailureReason>,
    pub(super) error: Option<String>,
    pub(super) phone_error: Option<String>,
    pub(super) warnings: Vec<String>,
}

impl WinUiApp {
    pub(super) fn handle_phone_sync_finished(&mut self, finished: PhoneSyncFinished) {
        let PhoneSyncFinished {
            uin,
            threads,
            protocol,
            added,
            phone_added,
            cloud_added,
            active_threads,
            conversations_discovered,
            cancelled,
            failure_reason,
            error,
            phone_error,
            warnings,
        } = finished;
        if !uin.is_empty() && self.user_uin != uin {
            return;
        }
        self.sync.phone_progress = 0.0;
        if added > 0 || phone_added > 0 || cloud_added > 0 || !threads.is_empty() {
            self.history_start_reached.clear();
            self.hydrating.clear();
            self.hydrated_threads.clear();
            self.loading_older.clear();
        }
        if !threads.is_empty() {
            for mut incoming in threads {
                if incoming.id.is_empty() || incoming.id == "0" {
                    continue;
                }
                let is_pinned = crate::chat::is_valid_pinned_conversation_id(&incoming.id)
                    && (incoming.presentation.pinned
                        || self.settings.pinned_threads.contains(&incoming.id)
                        || crate::chat::is_pinned_in_list(
                            &incoming.id,
                            incoming.is_group,
                            &self.settings.pinned_threads,
                        ));
                incoming.presentation.pinned = is_pinned;
                if let Some(existing) = self.threads.iter_mut().find(|t| t.id == incoming.id) {
                    merge_thread_into(existing, incoming, true);
                    existing.presentation.pinned = crate::chat::is_pinned_in_list(
                        &existing.id,
                        existing.is_group,
                        &self.settings.pinned_threads,
                    );
                } else {
                    self.threads.push(incoming);
                }
            }
            self.apply_thread_settings();
            self.ensure_selection();
            self.save_settings();
            if !self.account_switch_in_flight && crate::account_manager::is_safe_uin(&self.user_uin)
            {
                let _ = Self::send_worker(WorkerCmd::PersistThreads {
                    uin: self.user_uin.clone(),
                    epoch: self.active_account_epoch,
                    threads: self.threads.clone(),
                });
            }
        }
        let report = crate::history_sync::PhoneSyncReport {
            protocol,
            added,
            phone_added,
            cloud_added,
            active_threads,
            conversations_discovered,
            failure_reason,
            error,
            warnings,
        };
        let msg =
            crate::gui::phone_sync_completion_message(&report, cancelled, phone_error.as_deref());
        let kind = if cancelled {
            BannerKind::Info
        } else if report.failure_reason.is_some() || report.error.is_some() {
            BannerKind::Error
        } else if !report.warnings.is_empty() {
            BannerKind::Warning
        } else {
            BannerKind::Success
        };
        self.sync.phone_last_report = Some(report);
        self.sync.phone_status = msg.clone();
        self.status_msg = msg.clone();
        self.set_banner(kind, msg);
        self.mark_sidebar_dirty();
        self.schedule_assets();
    }

    pub(super) fn handle_group_sync_finished(
        &mut self,
        added: usize,
        errors: Vec<String>,
        cancelled: bool,
    ) {
        if added > 0 {
            self.history_start_reached.clear();
            self.hydrating.clear();
            self.hydrated_threads.clear();
            self.loading_older.clear();
        }
        let mut msg = if !cancelled && added == 0 && errors.is_empty() {
            let total_have: usize = self
                .threads
                .iter()
                .filter(|t| t.is_group || t.name.contains("Cloud của tôi"))
                .map(|t| t.messages.len())
                .sum();
            format!(
                "Đồng bộ xong: đã có đầy đủ {total_have} tin nhắn Nhóm/Cloud mới nhất (0 tin cũ hơn trên máy chủ)"
            )
        } else {
            let head = if cancelled {
                "Đã dừng đồng bộ"
            } else {
                "Đồng bộ xong"
            };
            format!("{head}: lưu thêm {added} tin cũ")
        };
        if let Some(first) = errors.first() {
            msg.push_str(&format!(" · {} lỗi (vd. {first})", errors.len()));
        }
        let kind = if !errors.is_empty() {
            BannerKind::Warning
        } else if cancelled {
            BannerKind::Info
        } else {
            BannerKind::Success
        };
        self.status_msg = msg.clone();
        self.set_banner(kind, msg);
        self.mark_sidebar_dirty();
        self.schedule_assets();
    }

    pub(super) fn handle_backup_file_selected(
        &mut self,
        operation: Arc<crate::gui::BackupOperation>,
        path: Option<PathBuf>,
    ) {
        if !self.matches_backup_operation(&operation) {
            return;
        }
        self.sync.backup_operation = None;
        self.sync.backup_status.clear();
        if let Some(path) = path.filter(|_| !operation.is_cancelled()) {
            self.sync.backup_key = Zeroizing::new(String::new());
            self.sync.backup_file = Some(path);
        }
    }

    pub(super) fn handle_backup_key_recovered(
        &mut self,
        operation: Arc<crate::gui::BackupOperation>,
        result: Result<Zeroizing<String>, String>,
    ) {
        if !self.matches_backup_operation(&operation) {
            return;
        }
        self.sync.backup_operation = None;
        match result {
            Ok(key) if !operation.is_cancelled() => {
                self.sync.backup_key = key;
                self.sync.backup_status =
                    "Đã xác minh khóa. Hãy chọn Nhập bản sao lưu.".to_string();
            }
            Ok(_) => {
                self.sync.backup_status = "Đã hủy tìm khóa.".to_string();
            }
            Err(error) => {
                self.sync.backup_status = error;
            }
        }
    }

    pub(super) fn handle_backup_progress(
        &mut self,
        operation: Arc<crate::gui::BackupOperation>,
        phase: String,
    ) {
        if self.matches_backup_operation(&operation) && !operation.is_cancelled() {
            self.sync.backup_status = phase;
        }
    }

    pub(super) fn handle_backup_import_finished(
        &mut self,
        operation: Arc<crate::gui::BackupOperation>,
        result: Result<(crate::backup::BackupImportSummary, Vec<Thread>, bool), String>,
    ) {
        if !self.matches_backup_operation(&operation) {
            return;
        }
        self.sync.backup_operation = None;
        let (kind, status) = match result {
            Ok((report, updates, refreshed)) => {
                for incoming in updates {
                    if incoming.id.is_empty() || incoming.id == "0" {
                        continue;
                    }
                    if let Some(existing) = self.threads.iter_mut().find(|t| t.id == incoming.id) {
                        merge_thread_into(existing, incoming, false);
                    } else {
                        self.threads.push(incoming);
                    }
                }
                self.local_history_request = None;
                self.hydrating.clear();
                self.hydrated_threads.clear();
                self.loading_older.clear();
                self.history_start_reached.clear();
                self.apply_thread_settings();
                self.ensure_selection();
                self.mark_sidebar_dirty();
                self.schedule_assets();
                let suffix = if refreshed {
                    ""
                } else {
                    " · Không thể làm mới hội thoại, hãy mở lại ứng dụng"
                };
                (
                    if refreshed {
                        BannerKind::Success
                    } else {
                        BannerKind::Warning
                    },
                    format!(
                        "Đã nhập {} tin nhắn · {} tệp · {} loại chưa hỗ trợ · {} tệp không có trong sao lưu{suffix}",
                        report.messages_added,
                        report.media_added,
                        report.unsupported_records,
                        report.missing_media
                    ),
                )
            }
            Err(error) => (
                BannerKind::Error,
                format!("Không thể nhập bản sao lưu: {error}"),
            ),
        };
        self.sync.backup_status = status.clone();
        self.set_banner(kind, status);
    }
}
