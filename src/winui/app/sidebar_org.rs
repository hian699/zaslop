use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use windows_reactor::{
    Border, Brush, Button, ButtonStyle, Color, ContentDialog, ContentDialogButton,
    ContentDialogResult, FontWeight, Grid, GridLength, HorizontalAlignment, InputSystemCursorShape,
    Orientation, PasswordBox, PasswordRevealMode, ScrollBarVisibility, ScrollViewer, StackPanel,
    TextBox, TextTrimming, TextWrapping, Thickness, VerticalAlignment, View, ViewContext,
};

use super::assets::{self, ZaloIcon};
use super::views::{
    label, zalo_danger_button, zalo_icon_button, zalo_neutral_button, zalo_primary_button,
    zalo_subtle_resources,
};
use super::*;
use crate::gui::ChatFolder;

#[derive(Clone, Debug)]
pub(in crate::winui) enum HiddenPinAction {
    Setup,
    Change,
    Disable,
    ResetAll,
    UnlockThread(String),
    UnhideThread(String, bool),
}

#[derive(Clone, Debug)]
pub(super) struct HiddenPinModalState {
    pub(super) action: HiddenPinAction,
    pub(super) current_pin: String,
    pub(super) new_pin: String,
    pub(super) confirm_pin: String,
    pub(super) error: Option<String>,
}

#[derive(Clone, Debug)]
pub(super) struct FolderModalState {
    pub(super) editing_original_name: Option<String>,
    pub(super) name: String,
    pub(super) only_direct: bool,
    pub(super) only_groups: bool,
    pub(super) only_unread: bool,
    pub(super) labels: Vec<String>,
    pub(super) error: Option<String>,
}

#[derive(Default)]
pub(super) struct State {
    pub(super) split_priority_state: crate::chat::SplitPriorityOptimisticState,
    pub(super) archived_state: crate::chat::ArchivedMembershipState,
    pub(super) strangers_expanded: bool,
    pub(super) friend_status_cache:
        HashMap<String, (crate::chat::FriendshipStatus, Option<(bool, String)>, bool)>,
    pub(super) folder_modal: Option<FolderModalState>,
    pub(super) hidden_pin_modal: Option<HiddenPinModalState>,
    pub(super) pending_delete_thread: Option<(String, String, bool, String)>,
    pub(super) pending_leave_group: Option<(String, String)>,
    pub(super) unlocked_hidden_threads: HashSet<String>,
    pub(super) last_friend_status_checked: HashSet<String>,
}

#[derive(Clone)]
pub(in crate::winui) enum Action {
    ToggleSplitPriority(bool),
    ToggleArchiveThread(String, bool),
    ToggleStrangersExpanded,
    SendQuickFriendInvite(String),
    SelectFolder(String),
    OpenNewFolder,
    OpenEditFolder(String),
    FolderNameChanged(String),
    FolderToggleDirect,
    FolderToggleGroups,
    FolderToggleUnread,
    FolderToggleLabel(String),
    SaveFolder,
    DeleteFolder(String),
    CloseFolderModal,
    ToggleThreadInFolder(String, String),
    OpenHiddenPin(HiddenPinAction),
    HiddenPinCurrent(String),
    HiddenPinNew(String),
    HiddenPinConfirm(String),
    SubmitHiddenPin,
    CloseHiddenPin,
    RequestUnlockHidden(String),
    RequestUnhideThread(String, bool),
    ConfirmDeleteThread(String),
    DeleteThreadDialogClosed(ContentDialogResult),
    ConfirmLeaveGroup(String),
    LeaveGroupDialogClosed(ContentDialogResult),
}

/// Evaluates whether `thread` belongs to `folder` using its rule filters and label map.
pub(crate) fn folder_matches_thread(
    folder: &ChatFolder,
    thread: &Thread,
    labels: &HashMap<String, String>,
) -> bool {
    if folder.is_empty_rule() {
        return true;
    }
    if folder.thread_ids.iter().any(|id| id == &thread.id) {
        return true;
    }
    let has_rule = folder.only_direct
        || folder.only_groups
        || folder.only_unread
        || !folder.labels.is_empty();
    if !has_rule {
        return false;
    }
    if folder.only_direct && thread.is_group {
        return false;
    }
    if folder.only_groups && !thread.is_group {
        return false;
    }
    if folder.only_unread && thread.unread.count() == 0 && !thread.unread.marked_unread {
        return false;
    }
    folder.matches_label(&thread.id, labels)
}

impl State {
    pub(super) fn reset(&mut self) {
        self.split_priority_state.reset();
        self.archived_state = crate::chat::ArchivedMembershipState::default();
        self.strangers_expanded = false;
        self.friend_status_cache.clear();
        self.folder_modal = None;
        self.hidden_pin_modal = None;
        self.pending_delete_thread = None;
        self.pending_leave_group = None;
        self.unlocked_hidden_threads.clear();
        self.last_friend_status_checked.clear();
    }
}

impl WinUiApp {
    pub(super) fn is_thread_hidden(&self, thread: &Thread) -> bool {
        thread.presentation.hidden || self.settings.hidden_threads.contains(&thread.id)
    }

    pub(super) fn is_thread_stranger(&self, thread: &Thread) -> bool {
        if thread.is_group
            || crate::chat::is_cloud_thread(thread, &self.user_uin)
            || crate::chat::is_oa_or_system_thread(thread)
        {
            return false;
        }
        if let Some((status, _, is_oa)) = self.sidebar_org.friend_status_cache.get(&thread.id) {
            if *is_oa {
                return false;
            }
            return !matches!(status, crate::chat::FriendshipStatus::Friend);
        }
        thread.presentation.is_friend == Some(false)
    }

    pub(super) fn maybe_check_friend_status(&mut self, tid: &str) {
        let Some(thread) = self.threads.iter().find(|t| t.id == tid) else {
            return;
        };
        if thread.is_group
            || crate::chat::is_cloud_thread(thread, &self.user_uin)
            || crate::chat::is_oa_or_system_thread(thread)
            || !crate::account_manager::is_safe_uin(tid)
        {
            return;
        }
        if self.sidebar_org.last_friend_status_checked.contains(tid) {
            return;
        }
        if thread.presentation.is_friend == Some(true) {
            return;
        }
        if Self::send_worker(WorkerCmd::CheckFriendStatus {
            user_id: tid.to_owned(),
        }) {
            self.sidebar_org
                .last_friend_status_checked
                .insert(tid.to_owned());
        }
    }

    pub(super) fn update_sidebar_org(&mut self, action: Action) {
        if self.app_locked && !matches!(action, Action::CloseHiddenPin) {
            return;
        }
        match action {
            Action::ToggleSplitPriority(enabled) => {
                let previous = self.settings.split_priority_inbox;
                if previous == enabled {
                    return;
                }
                let (rollback, op_seq) = self.sidebar_org.split_priority_state.begin_toggle(previous);
                self.settings.split_priority_inbox = enabled;
                if !enabled && self.thread_filter == ThreadFilter::Other {
                    self.thread_filter = ThreadFilter::All;
                }
                self.save_settings();
                self.mark_sidebar_dirty();
                if !Self::send_worker(WorkerCmd::SetSplitPriorityInbox {
                    uin: self.user_uin.clone(),
                    activation_gen: self.active_account_epoch,
                    enabled,
                    previous: rollback,
                    op_seq,
                }) {
                    self.settings.split_priority_inbox = rollback;
                    self.sidebar_org.split_priority_state.reset();
                    self.set_banner(BannerKind::Error, "Không thể cập nhật phân mục Ưu tiên / Khác.");
                }
            }
            Action::ToggleArchiveThread(tid, archive) => {
                let Some(is_group) = self.threads.iter().find(|t| t.id == tid).map(|t| t.is_group)
                else {
                    return;
                };
                let version = self.sidebar_org.archived_state.version;
                let (previous_archived, op_seq) =
                    self.sidebar_org
                        .archived_state
                        .begin_toggle(&tid, is_group, archive);
                self.mark_sidebar_dirty();
                let sent = Self::send_worker(WorkerCmd::UpdateArchivedThread {
                    uin: self.user_uin.clone(),
                    activation_gen: self.active_account_epoch,
                    thread_id: tid,
                    is_group,
                    archive,
                    previous_archived,
                    version,
                    op_seq,
                });
                if !sent {
                    self.set_banner(BannerKind::Error, "Không thể chuyển mục hội thoại lúc này.");
                }
            }
            Action::ToggleStrangersExpanded => {
                self.sidebar_org.strangers_expanded = !self.sidebar_org.strangers_expanded;
                self.mark_sidebar_dirty();
            }
            Action::SendQuickFriendInvite(uid) => {
                if !crate::account_manager::is_safe_uin(&uid)
                    || self.social.pending_requests.contains(&uid)
                {
                    return;
                }
                let name = self
                    .threads
                    .iter()
                    .find(|t| t.id == uid)
                    .map(|t| t.name.clone())
                    .unwrap_or_default();
                if Self::send_worker(social::ContactRequest::Send.command(uid.clone(), name)) {
                    self.social.pending_requests.insert(uid);
                    self.set_banner(BannerKind::Info, "Đã gửi lời mời kết bạn.");
                } else {
                    self.set_banner(BannerKind::Error, "Không thể gửi lời mời kết bạn.");
                }
            }
            Action::SelectFolder(name) => {
                self.settings.active_chat_folder = name;
                self.save_settings();
                self.mark_sidebar_dirty();
            }
            Action::OpenNewFolder => {
                self.sidebar_org.folder_modal = Some(FolderModalState {
                    editing_original_name: None,
                    name: String::new(),
                    only_direct: false,
                    only_groups: false,
                    only_unread: false,
                    labels: Vec::new(),
                    error: None,
                });
            }
            Action::OpenEditFolder(name) => {
                if let Some(folder) = self.settings.chat_folders.iter().find(|f| f.name == name) {
                    self.sidebar_org.folder_modal = Some(FolderModalState {
                        editing_original_name: Some(folder.name.clone()),
                        name: folder.name.clone(),
                        only_direct: folder.only_direct,
                        only_groups: folder.only_groups,
                        only_unread: folder.only_unread,
                        labels: folder.labels.clone(),
                        error: None,
                    });
                }
            }
            Action::FolderNameChanged(v) => {
                if let Some(m) = self.sidebar_org.folder_modal.as_mut() {
                    m.name = v;
                    m.error = None;
                }
            }
            Action::FolderToggleDirect => {
                if let Some(m) = self.sidebar_org.folder_modal.as_mut() {
                    m.only_direct = !m.only_direct;
                    if m.only_direct {
                        m.only_groups = false;
                    }
                }
            }
            Action::FolderToggleGroups => {
                if let Some(m) = self.sidebar_org.folder_modal.as_mut() {
                    m.only_groups = !m.only_groups;
                    if m.only_groups {
                        m.only_direct = false;
                    }
                }
            }
            Action::FolderToggleUnread => {
                if let Some(m) = self.sidebar_org.folder_modal.as_mut() {
                    m.only_unread = !m.only_unread;
                }
            }
            Action::FolderToggleLabel(lbl) => {
                if let Some(m) = self.sidebar_org.folder_modal.as_mut() {
                    if let Some(pos) = m.labels.iter().position(|x| x == &lbl) {
                        m.labels.remove(pos);
                    } else {
                        m.labels.push(lbl);
                    }
                }
            }
            Action::SaveFolder => self.save_folder_modal(),
            Action::DeleteFolder(name) => {
                self.settings.chat_folders.retain(|f| f.name != name);
                if self.settings.active_chat_folder == name {
                    self.settings.active_chat_folder.clear();
                }
                self.sidebar_org.folder_modal = None;
                self.save_settings();
                self.mark_sidebar_dirty();
                self.set_banner(BannerKind::Success, "Đã xóa thư mục.");
            }
            Action::CloseFolderModal => {
                self.sidebar_org.folder_modal = None;
            }
            Action::ToggleThreadInFolder(folder_name, tid) => {
                if let Some(folder) = self
                    .settings
                    .chat_folders
                    .iter_mut()
                    .find(|f| f.name == folder_name)
                {
                    if let Some(pos) = folder.thread_ids.iter().position(|x| x == &tid) {
                        folder.thread_ids.remove(pos);
                        self.set_banner(
                            BannerKind::Info,
                            format!("Đã gỡ hội thoại khỏi thư mục \"{folder_name}\"."),
                        );
                    } else {
                        folder.thread_ids.push(tid);
                        self.set_banner(
                            BannerKind::Success,
                            format!("Đã thêm hội thoại vào thư mục \"{folder_name}\"."),
                        );
                    }
                    self.save_settings();
                    self.mark_sidebar_dirty();
                }
            }
            Action::OpenHiddenPin(pin_action) => {
                self.sidebar_org.hidden_pin_modal = Some(HiddenPinModalState {
                    action: pin_action,
                    current_pin: String::new(),
                    new_pin: String::new(),
                    confirm_pin: String::new(),
                    error: None,
                });
            }
            Action::HiddenPinCurrent(v) => {
                if let Some(st) = self.sidebar_org.hidden_pin_modal.as_mut() {
                    st.current_pin = v.chars().filter(|c| c.is_ascii_digit()).take(4).collect();
                    st.error = None;
                }
            }
            Action::HiddenPinNew(v) => {
                if let Some(st) = self.sidebar_org.hidden_pin_modal.as_mut() {
                    st.new_pin = v.chars().filter(|c| c.is_ascii_digit()).take(4).collect();
                    st.error = None;
                }
            }
            Action::HiddenPinConfirm(v) => {
                if let Some(st) = self.sidebar_org.hidden_pin_modal.as_mut() {
                    st.confirm_pin = v.chars().filter(|c| c.is_ascii_digit()).take(4).collect();
                    st.error = None;
                }
            }
            Action::SubmitHiddenPin => self.submit_hidden_pin_modal(),
            Action::CloseHiddenPin => {
                self.sidebar_org.hidden_pin_modal = None;
            }
            Action::RequestUnlockHidden(tid) => {
                if self.settings.has_hidden_chat_pin()
                    && !self.sidebar_org.unlocked_hidden_threads.contains(&tid)
                {
                    self.sidebar_org.hidden_pin_modal = Some(HiddenPinModalState {
                        action: HiddenPinAction::UnlockThread(tid),
                        current_pin: String::new(),
                        new_pin: String::new(),
                        confirm_pin: String::new(),
                        error: None,
                    });
                } else {
                    self.sidebar_org.unlocked_hidden_threads.insert(tid.clone());
                    self.open_thread(tid);
                }
            }
            Action::RequestUnhideThread(tid, is_group) => {
                if self.settings.has_hidden_chat_pin() {
                    self.sidebar_org.hidden_pin_modal = Some(HiddenPinModalState {
                        action: HiddenPinAction::UnhideThread(tid, is_group),
                        current_pin: String::new(),
                        new_pin: String::new(),
                        confirm_pin: String::new(),
                        error: None,
                    });
                } else {
                    self.perform_unhide_thread(tid, is_group);
                }
            }
            Action::ConfirmDeleteThread(tid) => {
                if let Some(t) = self.threads.iter().find(|t| t.id == tid) {
                    let last_cli = t
                        .messages
                        .last()
                        .map(|m| m.client_message_id.clone())
                        .unwrap_or_default();
                    self.sidebar_org.pending_delete_thread =
                        Some((t.id.clone(), t.name.clone(), t.is_group, last_cli));
                }
            }
            Action::DeleteThreadDialogClosed(result) => {
                let Some((tid, name, is_group, last_cli_msg_id)) =
                    self.sidebar_org.pending_delete_thread.take()
                else {
                    return;
                };
                if result != ContentDialogResult::Primary || self.app_locked {
                    return;
                }
                self.threads.retain(|t| t.id != tid);
                self.settings.hidden_threads.remove(&tid);
                self.sidebar_org.unlocked_hidden_threads.remove(&tid);
                if self.selected_thread_id.as_deref() == Some(tid.as_str()) {
                    self.selected_thread_id = None;
                    self.composer_text.clear();
                }
                self.ensure_selection();
                self.mark_sidebar_dirty();
                let _ = Self::send_worker(WorkerCmd::DeleteThread {
                    thread_id: tid,
                    is_group,
                    last_cli_msg_id,
                });
                self.set_banner(
                    BannerKind::Success,
                    format!("Đã xóa lịch sử trò chuyện với {name}."),
                );
            }
            Action::ConfirmLeaveGroup(gid) => {
                if let Some(t) = self.threads.iter().find(|t| t.id == gid && t.is_group) {
                    self.sidebar_org.pending_leave_group = Some((t.id.clone(), t.name.clone()));
                }
            }
            Action::LeaveGroupDialogClosed(result) => {
                let Some((group_id, name)) = self.sidebar_org.pending_leave_group.take() else {
                    return;
                };
                if result != ContentDialogResult::Primary || self.app_locked {
                    return;
                }
                if Self::send_worker(WorkerCmd::LeaveGroup {
                    uin: self.user_uin.clone(),
                    activation_gen: self.active_account_epoch,
                    group_id,
                    silent: false,
                }) {
                    self.set_banner(BannerKind::Info, format!("Đang rời nhóm {name}..."));
                } else {
                    self.set_banner(BannerKind::Error, "Không thể gửi yêu cầu rời nhóm.");
                }
            }
        }
    }

    fn save_folder_modal(&mut self) {
        let Some(mut modal) = self.sidebar_org.folder_modal.take() else {
            return;
        };
        let trimmed = modal.name.trim().to_owned();
        if trimmed.is_empty() {
            modal.error = Some("Vui lòng nhập tên thư mục.".into());
            self.sidebar_org.folder_modal = Some(modal);
            return;
        }
        let duplicate = self.settings.chat_folders.iter().any(|f| {
            f.name.eq_ignore_ascii_case(&trimmed)
                && modal.editing_original_name.as_deref() != Some(f.name.as_str())
        });
        if duplicate {
            modal.error = Some("Tên thư mục đã tồn tại.".into());
            self.sidebar_org.folder_modal = Some(modal);
            return;
        }
        if let Some(orig) = modal.editing_original_name {
            if let Some(folder) = self.settings.chat_folders.iter_mut().find(|f| f.name == orig) {
                folder.name = trimmed.clone();
                folder.only_direct = modal.only_direct;
                folder.only_groups = modal.only_groups;
                folder.only_unread = modal.only_unread;
                folder.labels = modal.labels;
            }
            if self.settings.active_chat_folder == orig {
                self.settings.active_chat_folder = trimmed;
            }
        } else {
            self.settings.chat_folders.push(ChatFolder {
                name: trimmed,
                labels: modal.labels,
                only_direct: modal.only_direct,
                only_groups: modal.only_groups,
                only_unread: modal.only_unread,
                thread_ids: Vec::new(),
            });
        }
        self.save_settings();
        self.mark_sidebar_dirty();
        self.set_banner(BannerKind::Success, "Đã lưu thư mục hội thoại.");
    }

    pub(super) fn perform_unhide_thread(&mut self, tid: String, is_group: bool) {
        self.settings.hidden_threads.remove(&tid);
        self.sidebar_org.unlocked_hidden_threads.remove(&tid);
        if let Some(thread) = self.threads.iter_mut().find(|t| t.id == tid) {
            thread.presentation.hidden = false;
        }
        self.save_settings();
        self.mark_sidebar_dirty();
        let _ = Self::send_worker(WorkerCmd::HideThread {
            thread_id: tid,
            is_group,
            hide: false,
        });
        self.set_banner(BannerKind::Success, "Đã bỏ ẩn hội thoại.");
    }

    fn verify_hidden_pin(&self, pin: &str) -> bool {
        crate::app_lock::verify_hidden_pin_digest(
            pin,
            &self.settings.hidden_chat_pin_salt,
            &self.settings.hidden_chat_pin_hash,
        )
    }

    fn submit_hidden_pin_modal(&mut self) {
        let Some(mut st) = self.sidebar_org.hidden_pin_modal.take() else {
            return;
        };
        let needs_current = !matches!(st.action, HiddenPinAction::Setup);
        if needs_current && !self.verify_hidden_pin(&st.current_pin) {
            st.error = Some("Mã PIN hiện tại không đúng.".into());
            self.sidebar_org.hidden_pin_modal = Some(st);
            return;
        }
        match st.action {
            HiddenPinAction::Setup | HiddenPinAction::Change => {
                if st.new_pin.len() != 4 || !st.new_pin.chars().all(|c| c.is_ascii_digit()) {
                    st.error = Some("Mã PIN phải gồm đúng 4 chữ số.".into());
                    self.sidebar_org.hidden_pin_modal = Some(st);
                    return;
                }
                if st.new_pin != st.confirm_pin {
                    st.error = Some("Mã PIN xác nhận không khớp.".into());
                    self.sidebar_org.hidden_pin_modal = Some(st);
                    return;
                }
                match crate::app_lock::create_hidden_pin_digest(&st.new_pin) {
                    Ok((salt, hash)) => {
                        self.settings.hidden_chat_pin_enabled = true;
                        self.settings.hidden_chat_pin_salt = salt;
                        self.settings.hidden_chat_pin_hash = hash;
                        self.save_settings();
                        self.set_banner(BannerKind::Success, "Đã lưu mã PIN trò chuyện ẩn.");
                    }
                    Err(e) => {
                        st.error = Some(e.to_string());
                        self.sidebar_org.hidden_pin_modal = Some(st);
                    }
                }
            }
            HiddenPinAction::Disable => {
                self.settings.hidden_chat_pin_enabled = false;
                self.settings.hidden_chat_pin_salt.clear();
                self.settings.hidden_chat_pin_hash.clear();
                self.save_settings();
                self.set_banner(BannerKind::Success, "Đã tắt mã PIN trò chuyện ẩn.");
            }
            HiddenPinAction::ResetAll => {
                let ids: Vec<(String, bool)> = self
                    .threads
                    .iter()
                    .filter(|t| self.is_thread_hidden(t))
                    .map(|t| (t.id.clone(), t.is_group))
                    .collect();
                for (tid, is_group) in ids {
                    self.perform_unhide_thread(tid, is_group);
                }
                self.settings.hidden_threads.clear();
                self.settings.hidden_chat_pin_enabled = false;
                self.settings.hidden_chat_pin_salt.clear();
                self.settings.hidden_chat_pin_hash.clear();
                self.save_settings();
                self.mark_sidebar_dirty();
                self.set_banner(
                    BannerKind::Success,
                    "Đã đặt lại PIN và bỏ ẩn tất cả hội thoại.",
                );
            }
            HiddenPinAction::UnlockThread(tid) => {
                self.sidebar_org.unlocked_hidden_threads.insert(tid.clone());
                self.open_thread(tid);
                self.set_banner(BannerKind::Success, "Đã mở hội thoại ẩn.");
            }
            HiddenPinAction::UnhideThread(tid, is_group) => {
                self.perform_unhide_thread(tid, is_group);
            }
        }
    }

    pub(super) fn render_folder_chip_bar(
        &self,
        palette: &Palette,
        context: &mut ViewContext<Self>,
    ) -> View {
        let mut chips: Vec<View> = Vec::new();
        let active_name = &self.settings.active_chat_folder;
        let subtle = zalo_subtle_resources(palette);
        let chip = |text: &str, selected: bool, target: String, ctx: &mut ViewContext<Self>| -> View {
            Border::new()
                .corner_radius(12.0)
                .background(if selected {
                    Brush::Solid(palette.accent_tonal_bg)
                } else {
                    Brush::Solid(palette.input_bg)
                })
                .content(
                    Button::new()
                        .style(ButtonStyle::Subtle)
                        .resource_overrides(subtle.clone())
                        .padding(Thickness::new(9.0, 3.0, 9.0, 3.0))
                        .min_height(24.0)
                        .min_width(0.0)
                        .on_click(ctx.message(Message::SidebarOrg(Action::SelectFolder(target))))
                        .content(label(
                            text,
                            11.5,
                            if selected {
                                Brush::Solid(palette.accent_tonal_text)
                            } else {
                                palette.secondary()
                            },
                            if selected {
                                FontWeight::SEMI_BOLD
                            } else {
                                FontWeight::MEDIUM
                            },
                        )),
                )
                .into()
        };
        if self.settings.chat_folders.is_empty() && !self.settings.split_priority_inbox {
            return Border::new().height(0.0).into();
        }
        chips.push(chip("Tất cả", active_name.is_empty(), String::new(), context));
        for folder in &self.settings.chat_folders {
            let selected = active_name == &folder.name;
            chips.push(chip(&folder.name, selected, folder.name.clone(), context));
        }
        chips.push(
            Button::new()
                .style(ButtonStyle::Subtle)
                .resource_overrides(subtle.clone())
                .width(24.0)
                .height(24.0)
                .min_width(0.0)
                .min_height(0.0)
                .padding(0.0)
                .automation_name("Thêm thư mục")
                .on_click(context.message(Message::SidebarOrg(Action::OpenNewFolder)))
                .content(label("+", 14.0, palette.secondary(), FontWeight::SEMI_BOLD))
                .tooltip("Tạo thư mục hội thoại"),
        );
        if !active_name.is_empty() {
            chips.push(
                zalo_icon_button(ZaloIcon::EditName, 12.0, palette.text_secondary, palette)
                    .width(24.0)
                    .height(24.0)
                    .min_width(0.0)
                    .min_height(0.0)
                    .padding(0.0)
                    .automation_name("Sửa thư mục")
                    .on_click(context.message(Message::SidebarOrg(Action::OpenEditFolder(
                        active_name.clone(),
                    ))))
                    .tooltip("Chỉnh sửa thư mục hiện tại"),
            );
        }
        Border::new()
            .border_brush(palette.border_subtle_brush())
            .border_thickness(Thickness::new(0.0, 0.0, 0.0, 1.0))
            .padding(Thickness::new(10.0, 5.0, 10.0, 5.0))
            .content(
                ScrollViewer::new()
                    .horizontal_scroll_bar_visibility(ScrollBarVisibility::Auto)
                    .vertical_scroll_bar_visibility(ScrollBarVisibility::Disabled)
                    .content(
                        StackPanel::new()
                            .orientation(Orientation::Horizontal)
                            .spacing(5.0)
                            .children(chips),
                    ),
            )
            .into()
    }

    pub(super) fn render_hidden_matches_strip(
        &self,
        palette: &Palette,
        context: &mut ViewContext<Self>,
    ) -> Option<View> {
        let query = self.search_query.trim().to_lowercase();
        if query.is_empty() {
            return None;
        }
        let matches: Vec<&Thread> = self
            .threads
            .iter()
            .filter(|t| {
                self.is_thread_hidden(t)
                    && (t.name.to_lowercase().contains(&query)
                        || query == "tin nhắn ẩn"
                        || query == "hidden")
            })
            .take(5)
            .collect();
        if matches.is_empty() {
            return None;
        }
        let mut rows: Vec<View> = vec![label(
            "Hội thoại ẩn (yêu cầu mã PIN nếu đã bật)",
            11.0,
            palette.secondary(),
            FontWeight::SEMI_BOLD,
        )
        .into()];
        let subtle = zalo_subtle_resources(palette);
        for t in matches {
            rows.push(
                Grid::new()
                    .columns([GridLength::STAR, GridLength::Auto])
                    .column_spacing(6.0)
                    .children((
                        Button::new()
                            .style(ButtonStyle::Subtle)
                            .resource_overrides(subtle.clone())
                            .horizontal_alignment(HorizontalAlignment::Stretch)
                            .horizontal_content_alignment(HorizontalAlignment::Left)
                            .padding(Thickness::new(6.0, 4.0, 6.0, 4.0))
                            .on_click(context.message(Message::SidebarOrg(
                                Action::RequestUnlockHidden(t.id.clone()),
                            )))
                            .content(
                                Grid::new()
                                    .columns([GridLength::Auto, GridLength::STAR])
                                    .column_spacing(6.0)
                                    .children((
                                        Border::new()
                                            .vertical_alignment(VerticalAlignment::Center)
                                            .content(assets::zalo_icon(
                                                ZaloIcon::Lock,
                                                palette.link,
                                                14.0,
                                            )),
                                        label(
                                            self.thread_display_name(t),
                                            12.5,
                                            palette.primary(),
                                            FontWeight::MEDIUM,
                                        )
                                        .grid_column(1)
                                        .max_lines(1)
                                        .text_trimming(TextTrimming::CharacterEllipsis),
                                    )),
                            ),
                        zalo_neutral_button("Bỏ ẩn", palette)
                            .grid_column(1)
                            .padding(Thickness::new(8.0, 3.0, 8.0, 3.0))
                            .on_click(context.message(Message::SidebarOrg(
                                Action::RequestUnhideThread(t.id.clone(), t.is_group),
                            ))),
                    ))
                    .into(),
            );
        }
        Some(
            Border::new()
                .background(palette.quote_bg)
                .border_brush(palette.border_subtle_brush())
                .border_thickness(Thickness::new(0.0, 0.0, 0.0, 1.0))
                .padding(Thickness::new(10.0, 6.0, 10.0, 6.0))
                .content(StackPanel::new().spacing(4.0).children(rows))
                .into(),
        )
    }

    pub(super) fn render_stranger_chat_bar(
        &self,
        thread: &Thread,
        palette: &Palette,
        context: &mut ViewContext<Self>,
    ) -> Option<View> {
        if !self.is_thread_stranger(thread) {
            return None;
        }
        let status_label = match self.sidebar_org.friend_status_cache.get(&thread.id) {
            Some((crate::chat::FriendshipStatus::OutgoingPending, _, _)) => {
                "Đã gửi lời mời kết bạn cho người này."
            }
            Some((crate::chat::FriendshipStatus::IncomingPending, _, _)) => {
                "Người này đã gửi lời mời kết bạn cho bạn."
            }
            _ => "Bạn và người này chưa là bạn bè.",
        };
        let btn_view: View = match self.sidebar_org.friend_status_cache.get(&thread.id) {
            Some((crate::chat::FriendshipStatus::IncomingPending, _, _)) => {
                zalo_primary_button("Đồng ý kết bạn", palette)
                    .padding(Thickness::new(10.0, 4.0, 10.0, 4.0))
                    .on_click(context.message(Message::ContactRequest(
                        social::ContactRequest::Accept,
                        thread.id.clone(),
                    )))
                    .into()
            }
            Some((crate::chat::FriendshipStatus::OutgoingPending, _, _)) => {
                zalo_neutral_button("Đã gửi lời mời", palette)
                    .padding(Thickness::new(10.0, 4.0, 10.0, 4.0))
                    .is_enabled(false)
                    .into()
            }
            _ => zalo_primary_button("Gửi kết bạn", palette)
                .padding(Thickness::new(10.0, 4.0, 10.0, 4.0))
                .on_click(context.message(Message::SidebarOrg(
                    Action::SendQuickFriendInvite(thread.id.clone()),
                )))
                .into(),
        };
        Some(
            Border::new()
                .background(palette.quote_bg)
                .border_brush(palette.border_subtle_brush())
                .border_thickness(Thickness::new(0.0, 0.0, 0.0, 1.0))
                .padding(Thickness::new(14.0, 6.0, 14.0, 6.0))
                .content(
                    Grid::new()
                        .columns([GridLength::STAR, GridLength::Auto])
                        .column_spacing(10.0)
                        .children((
                            label(status_label, 12.5, palette.secondary(), FontWeight::MEDIUM)
                                .vertical_alignment(VerticalAlignment::Center)
                                .max_lines(1)
                                .text_trimming(TextTrimming::CharacterEllipsis),
                            Border::new()
                                .grid_column(1)
                                .vertical_alignment(VerticalAlignment::Center)
                                .content(btn_view),
                        )),
                )
                .into(),
        )
    }

    pub(super) fn render_sidebar_org_modals(
        &self,
        palette: &Palette,
        context: &mut ViewContext<Self>,
    ) -> Vec<View> {
        let mut out = Vec::new();
        if let Some(modal) = &self.sidebar_org.folder_modal {
            out.push(self.render_folder_modal(modal, palette, context));
        }
        if let Some(modal) = &self.sidebar_org.hidden_pin_modal {
            out.push(self.render_hidden_pin_modal(modal, palette, context));
        }
        out
    }

    fn render_folder_modal(
        &self,
        modal: &FolderModalState,
        palette: &Palette,
        context: &mut ViewContext<Self>,
    ) -> View {
        let is_edit = modal.editing_original_name.is_some();
        let title = if is_edit {
            "Chỉnh sửa thư mục"
        } else {
            "Tạo thư mục hội thoại"
        };
        let mut fields: Vec<View> = vec![
            label("Tên thư mục", 12.5, palette.secondary(), FontWeight::SEMI_BOLD).into(),
            TextBox::new()
                .text(&modal.name)
                .placeholder_text("Ví dụ: Công việc, Gia đình...")
                .on_text_changed(context.callback(|v: Rc<str>| {
                    Message::SidebarOrg(Action::FolderNameChanged(v.to_string()))
                }))
                .into(),
            label("Bộ lọc tự động", 12.5, palette.secondary(), FontWeight::SEMI_BOLD).into(),
            folder_toggle_row(
                modal.only_direct,
                "Chỉ hội thoại cá nhân (1-1)",
                Action::FolderToggleDirect,
                palette,
                context,
            ),
            folder_toggle_row(
                modal.only_groups,
                "Chỉ hội thoại nhóm",
                Action::FolderToggleGroups,
                palette,
                context,
            ),
            folder_toggle_row(
                modal.only_unread,
                "Chỉ hội thoại chưa đọc",
                Action::FolderToggleUnread,
                palette,
                context,
            ),
        ];
        if let Some(err) = &modal.error {
            fields.push(
                label(err, 12.0, palette.danger_brush(), FontWeight::MEDIUM)
                    .text_wrapping(TextWrapping::Wrap)
                    .into(),
            );
        }
        let mut footer_items: Vec<View> = Vec::new();
        if let Some(orig) = &modal.editing_original_name {
            footer_items.push(
                zalo_danger_button("Xóa thư mục", palette, true)
                    .on_click(context.message(Message::SidebarOrg(Action::DeleteFolder(
                        orig.clone(),
                    ))))
                    .into(),
            );
        }
        footer_items.push(
            zalo_neutral_button("Hủy", palette)
                .on_click(context.message(Message::SidebarOrg(Action::CloseFolderModal)))
                .into(),
        );
        footer_items.push(
            zalo_primary_button("Lưu thư mục", palette)
                .on_click(context.message(Message::SidebarOrg(Action::SaveFolder)))
                .into(),
        );
        let modal_w = (self.window_width - 32.0).max(280.0).min(420.0);
        let card = Border::new()
            .width(modal_w)
            .max_height((self.window_height - 64.0).clamp(240.0, 520.0))
            .horizontal_alignment(HorizontalAlignment::Center)
            .vertical_alignment(VerticalAlignment::Center)
            .background(palette.header())
            .border_brush(palette.border_brush())
            .border_thickness(1.0)
            .corner_radius(12.0)
            .content(
                Grid::new()
                    .rows([GridLength::Auto, GridLength::STAR, GridLength::Auto])
                    .children((
                        Border::new()
                            .grid_row(0)
                            .border_brush(palette.border_subtle_brush())
                            .border_thickness(Thickness::new(0.0, 0.0, 0.0, 1.0))
                            .padding(Thickness::new(16.0, 12.0, 10.0, 12.0))
                            .content(
                                Grid::new()
                                    .columns([GridLength::STAR, GridLength::Auto])
                                    .children((
                                        label(title, 15.0, palette.primary(), FontWeight::SEMI_BOLD)
                                            .vertical_alignment(VerticalAlignment::Center),
                                        zalo_icon_button(
                                            ZaloIcon::Close,
                                            15.0,
                                            palette.text_secondary,
                                            palette,
                                        )
                                        .grid_column(1)
                                        .width(30.0)
                                        .height(30.0)
                                        .padding(0.0)
                                        .on_click(context.message(Message::SidebarOrg(
                                            Action::CloseFolderModal,
                                        ))),
                                    )),
                            ),
                        ScrollViewer::new()
                            .grid_row(1)
                            .vertical_scroll_bar_visibility(ScrollBarVisibility::Auto)
                            .horizontal_scroll_bar_visibility(ScrollBarVisibility::Disabled)
                            .content(
                                Border::new()
                                    .padding(Thickness::uniform(16.0))
                                    .content(StackPanel::new().spacing(8.0).children(fields)),
                            ),
                        Border::new()
                            .grid_row(2)
                            .border_brush(palette.border_subtle_brush())
                            .border_thickness(Thickness::new(0.0, 1.0, 0.0, 0.0))
                            .padding(Thickness::new(16.0, 10.0, 16.0, 10.0))
                            .content(
                                StackPanel::new()
                                    .orientation(Orientation::Horizontal)
                                    .horizontal_alignment(HorizontalAlignment::Right)
                                    .spacing(8.0)
                                    .children(footer_items),
                            ),
                    )),
            );
        Grid::new()
            .horizontal_alignment(HorizontalAlignment::Stretch)
            .vertical_alignment(VerticalAlignment::Stretch)
            .children((
                Border::new()
                    .background(Brush::Solid(Color::argb(128, 0, 0, 0)))
                    .horizontal_alignment(HorizontalAlignment::Stretch)
                    .vertical_alignment(VerticalAlignment::Stretch)
                    .on_pointer_pressed(
                        context.callback(|_: PointerEventInfo| {
                            Message::SidebarOrg(Action::CloseFolderModal)
                        }),
                    ),
                card,
            ))
            .into()
    }

    fn render_hidden_pin_modal(
        &self,
        modal: &HiddenPinModalState,
        palette: &Palette,
        context: &mut ViewContext<Self>,
    ) -> View {
        let (title, hint, needs_current, needs_new) = match modal.action {
            HiddenPinAction::Setup => (
                "Thiết lập mã PIN trò chuyện ẩn",
                "Đặt mã PIN 4 chữ số để bảo vệ các hội thoại đã ẩn.",
                false,
                true,
            ),
            HiddenPinAction::Change => (
                "Đổi mã PIN trò chuyện ẩn",
                "Nhập mã PIN hiện tại và mã PIN mới gồm 4 chữ số.",
                true,
                true,
            ),
            HiddenPinAction::Disable => (
                "Tắt mã PIN trò chuyện ẩn",
                "Nhập mã PIN hiện tại để tắt bảo vệ trò chuyện ẩn.",
                true,
                false,
            ),
            HiddenPinAction::ResetAll => (
                "Đặt lại trò chuyện ẩn",
                "Nhập mã PIN hiện tại để bỏ ẩn tất cả hội thoại và xóa PIN.",
                true,
                false,
            ),
            HiddenPinAction::UnlockThread(_) => (
                "Mở hội thoại ẩn",
                "Nhập mã PIN 4 chữ số để xem hội thoại.",
                true,
                false,
            ),
            HiddenPinAction::UnhideThread(_, _) => (
                "Bỏ ẩn hội thoại",
                "Nhập mã PIN 4 chữ số để bỏ ẩn hội thoại.",
                true,
                false,
            ),
        };
        let mut fields: Vec<View> = vec![label(hint, 12.5, palette.secondary(), FontWeight::NORMAL)
            .text_wrapping(TextWrapping::Wrap)
            .into()];
        if needs_current {
            fields.push(
                PasswordBox::new()
                    .header("Mã PIN hiện tại (4 chữ số)")
                    .password(&modal.current_pin)
                    .password_reveal_mode(PasswordRevealMode::Hidden)
                    .on_password_changed(context.callback(|v: Rc<str>| {
                        Message::SidebarOrg(Action::HiddenPinCurrent(v.to_string()))
                    }))
                    .into(),
            );
        }
        if needs_new {
            fields.push(
                PasswordBox::new()
                    .header("Mã PIN mới (4 chữ số)")
                    .password(&modal.new_pin)
                    .password_reveal_mode(PasswordRevealMode::Hidden)
                    .on_password_changed(context.callback(|v: Rc<str>| {
                        Message::SidebarOrg(Action::HiddenPinNew(v.to_string()))
                    }))
                    .into(),
            );
            fields.push(
                PasswordBox::new()
                    .header("Xác nhận mã PIN mới")
                    .password(&modal.confirm_pin)
                    .password_reveal_mode(PasswordRevealMode::Hidden)
                    .on_password_changed(context.callback(|v: Rc<str>| {
                        Message::SidebarOrg(Action::HiddenPinConfirm(v.to_string()))
                    }))
                    .into(),
            );
        }
        if let Some(err) = &modal.error {
            fields.push(
                label(err, 12.0, palette.danger_brush(), FontWeight::MEDIUM)
                    .text_wrapping(TextWrapping::Wrap)
                    .into(),
            );
        }
        let modal_w = (self.window_width - 32.0).max(280.0).min(380.0);
        let card = Border::new()
            .width(modal_w)
            .horizontal_alignment(HorizontalAlignment::Center)
            .vertical_alignment(VerticalAlignment::Center)
            .background(palette.header())
            .border_brush(palette.border_brush())
            .border_thickness(1.0)
            .corner_radius(12.0)
            .content(
                Grid::new()
                    .rows([GridLength::Auto, GridLength::Auto, GridLength::Auto])
                    .children((
                        Border::new()
                            .grid_row(0)
                            .border_brush(palette.border_subtle_brush())
                            .border_thickness(Thickness::new(0.0, 0.0, 0.0, 1.0))
                            .padding(Thickness::new(16.0, 12.0, 10.0, 12.0))
                            .content(
                                Grid::new()
                                    .columns([GridLength::STAR, GridLength::Auto])
                                    .children((
                                        label(title, 14.5, palette.primary(), FontWeight::SEMI_BOLD)
                                            .vertical_alignment(VerticalAlignment::Center)
                                            .text_wrapping(TextWrapping::Wrap),
                                        zalo_icon_button(
                                            ZaloIcon::Close,
                                            15.0,
                                            palette.text_secondary,
                                            palette,
                                        )
                                        .grid_column(1)
                                        .width(30.0)
                                        .height(30.0)
                                        .padding(0.0)
                                        .on_click(context.message(Message::SidebarOrg(
                                            Action::CloseHiddenPin,
                                        ))),
                                    )),
                            ),
                        Border::new()
                            .grid_row(1)
                            .padding(Thickness::uniform(16.0))
                            .content(StackPanel::new().spacing(8.0).children(fields)),
                        Border::new()
                            .grid_row(2)
                            .border_brush(palette.border_subtle_brush())
                            .border_thickness(Thickness::new(0.0, 1.0, 0.0, 0.0))
                            .padding(Thickness::new(16.0, 10.0, 16.0, 10.0))
                            .content(
                                StackPanel::new()
                                    .orientation(Orientation::Horizontal)
                                    .horizontal_alignment(HorizontalAlignment::Right)
                                    .spacing(8.0)
                                    .children((
                                        zalo_neutral_button("Hủy", palette).on_click(
                                            context.message(Message::SidebarOrg(
                                                Action::CloseHiddenPin,
                                            )),
                                        ),
                                        zalo_primary_button("Xác nhận", palette).on_click(
                                            context.message(Message::SidebarOrg(
                                                Action::SubmitHiddenPin,
                                            )),
                                        ),
                                    )),
                            ),
                    )),
            );
        Grid::new()
            .horizontal_alignment(HorizontalAlignment::Stretch)
            .vertical_alignment(VerticalAlignment::Stretch)
            .children((
                Border::new()
                    .background(Brush::Solid(Color::argb(128, 0, 0, 0)))
                    .horizontal_alignment(HorizontalAlignment::Stretch)
                    .vertical_alignment(VerticalAlignment::Stretch)
                    .on_pointer_pressed(context.callback(|_: PointerEventInfo| {
                        Message::SidebarOrg(Action::CloseHiddenPin)
                    })),
                card,
            ))
            .into()
    }

    pub(super) fn render_delete_thread_dialog(
        &self,
        context: &mut ViewContext<Self>,
    ) -> ContentDialog {
        let name = self
            .sidebar_org
            .pending_delete_thread
            .as_ref()
            .map_or("", |(_, n, _, _)| n.as_str());
        ContentDialog::new()
            .title("Xóa lịch sử trò chuyện")
            .content(format!(
                "Bạn có chắc muốn xóa hội thoại với \"{name}\"? Thao tác này xóa bản lưu trên máy và đồng bộ xóa hội thoại."
            ))
            .primary_button_text("Xóa hội thoại")
            .close_button_text("Hủy")
            .default_button(ContentDialogButton::Close)
            .is_open(self.sidebar_org.pending_delete_thread.is_some())
            .on_closed(context.callback(|r| Message::SidebarOrg(Action::DeleteThreadDialogClosed(r))))
    }

    pub(super) fn render_leave_group_dialog(
        &self,
        context: &mut ViewContext<Self>,
    ) -> ContentDialog {
        let name = self
            .sidebar_org
            .pending_leave_group
            .as_ref()
            .map_or("", |(_, n)| n.as_str());
        ContentDialog::new()
            .title("Rời nhóm")
            .content(format!("Bạn có chắc muốn rời khỏi nhóm \"{name}\"?"))
            .primary_button_text("Rời nhóm")
            .close_button_text("Hủy")
            .default_button(ContentDialogButton::Close)
            .is_open(self.sidebar_org.pending_leave_group.is_some())
            .on_closed(context.callback(|r| Message::SidebarOrg(Action::LeaveGroupDialogClosed(r))))
    }
}

fn folder_toggle_row(
    checked: bool,
    text: &str,
    action: Action,
    palette: &Palette,
    context: &mut ViewContext<WinUiApp>,
) -> View {
    let box_view = Border::new()
        .width(18.0)
        .height(18.0)
        .corner_radius(4.0)
        .background(if checked {
            palette.accent
        } else {
            Color::transparent()
        })
        .border_brush(if checked {
            Brush::Solid(palette.accent)
        } else {
            palette.border_brush()
        })
        .border_thickness(1.5)
        .vertical_alignment(VerticalAlignment::Center)
        .content(if checked {
            assets::zalo_icon(ZaloIcon::Check, Color::rgb(255, 255, 255), 12.0)
        } else {
            Border::new().into()
        });
    Border::new()
        .pointer_cursor(InputSystemCursorShape::Hand)
        .allow_focus_on_interaction(false)
        .content(
            Button::new()
                .style(ButtonStyle::Subtle)
                .resource_overrides(zalo_subtle_resources(palette))
                .horizontal_alignment(HorizontalAlignment::Stretch)
                .horizontal_content_alignment(HorizontalAlignment::Left)
                .padding(Thickness::new(4.0, 5.0, 4.0, 5.0))
                .on_click(context.message(Message::SidebarOrg(action)))
                .content(
                    StackPanel::new()
                        .orientation(Orientation::Horizontal)
                        .spacing(8.0)
                        .children((
                            box_view,
                            label(text, 13.0, palette.primary(), FontWeight::NORMAL)
                                .vertical_alignment(VerticalAlignment::Center),
                        )),
                ),
        )
        .into()
}
