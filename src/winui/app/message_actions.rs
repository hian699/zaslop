use super::popup_menu::{native_menu, native_menu_items, PopupEntry};
use super::*;

const REACTION_BUTTON_SIZE: f64 = 28.0;
const TRIGGER_CHIP_SIZE: f64 = 24.0;
const TRIGGER_BUTTON_SIZE: f64 = TRIGGER_CHIP_SIZE - 2.0;
const PICKER_PADDING_X: f64 = 6.0;
const PICKER_PADDING_Y: f64 = 2.0;
const PICKER_GAP: f64 = 2.0;
const REACTION_BAR_INSET: f64 = 8.0;
const REACTION_FOOTER_HEIGHT: f64 = TRIGGER_CHIP_SIZE + 4.0;
const QUICK_ACTION_SIZE: f64 = 30.0;
const DEFAULT_REACTION: (&str, &str) = ("👍", "like");
const MAX_FORWARD_DESTINATIONS: usize = 80;

fn reaction_icon_sized(code: &str, key: &str, size: f64) -> View {
    if let Some(view) = assets::reaction_emoji_by_key(key, size) {
        return view;
    }
    TextBlock::new()
        .text(code)
        .font_size((size - 2.0).max(12.0))
        .into()
}

fn reaction_icon(code: &str, key: &str) -> View {
    reaction_icon_sized(code, key, 20.0)
}

#[derive(Clone, Copy)]
pub(in crate::winui) enum ReactionOrigin {
    Trigger,
    Picker(usize),
}

#[derive(Clone, Copy)]
enum BurstPhase {
    Mount,
    Launch,
    Fade,
}

pub(super) struct ReactionBurst {
    target: Target,
    emoji_key: &'static str,
    origin: ReactionOrigin,
    phase: BurstPhase,
    speed: f64,
    has_clear: bool,
}

impl ReactionBurst {
    fn duration(&self, ms: u64) -> Duration {
        Duration::from_secs_f64(ms as f64 / (1_000.0 * self.speed))
    }

    fn render(&self, outgoing: bool, align_left: bool) -> Canvas {
        let (x, y) = match self.origin {
            ReactionOrigin::Trigger => (-TRIGGER_CHIP_SIZE / 2.0, TRIGGER_CHIP_SIZE / 2.0),
            ReactionOrigin::Picker(index) => {
                let (left, top) = crate::winui::reaction_picker_canvas_offset_with_clear(
                    outgoing,
                    align_left,
                    self.has_clear,
                );
                (
                    left + 1.0
                        + PICKER_PADDING_X
                        + REACTION_BUTTON_SIZE / 2.0
                        + index as f64 * (REACTION_BUTTON_SIZE + PICKER_GAP),
                    top + 1.0 + PICKER_PADDING_Y + REACTION_BUTTON_SIZE / 2.0,
                )
            }
        };
        // Keep particles inside the transcript near the outgoing edge.
        let spread = if outgoing && x > -44.0 { -1.0 } else { 1.0 };
        let particles = [
            (26.0, 3.0, -32.0, 0.0, -15.0),
            (12.0, -20.0, -23.0, -6.0, -9.0),
            (13.0, 24.0, -20.0, 8.0, -8.0),
            (9.0, -34.0, -9.0, -8.0, 1.0),
            (8.0, 38.0, -6.0, 8.0, 2.0),
            (8.0, 16.0, -46.0, 5.0, -9.0),
            (7.0, -11.0, -43.0, -3.0, -11.0),
        ];
        let children: Vec<View> = particles
            .into_iter()
            .filter_map(|(size, dx, dy, drift_x, drift_y)| {
                let icon = assets::reaction_emoji_by_key(self.emoji_key, size)?;
                let (translation_x, translation_y, scale, opacity) = match self.phase {
                    BurstPhase::Mount => (0.0, 0.0, 0.55, 0.9),
                    BurstPhase::Launch => (dx * spread, dy, 1.0, 1.0),
                    BurstPhase::Fade => ((dx + drift_x) * spread, dy + drift_y, 0.66, 0.0),
                };
                let mut view = Border::new()
                    .canvas_left(x - size / 2.0)
                    .canvas_top(y - size / 2.0)
                    .width(size)
                    .height(size)
                    .translation(translation_x, translation_y)
                    .scale(scale, scale)
                    .opacity(opacity)
                    .content(icon);
                if !matches!(self.phase, BurstPhase::Mount) {
                    let duration = match self.phase {
                        BurstPhase::Fade => self.duration(210),
                        _ => self.duration(150),
                    };
                    view = view
                        .translation_transition(duration)
                        .scale_transition(duration)
                        .opacity_transition(duration);
                }
                Some(view.into())
            })
            .collect();
        Canvas::new()
            .width(0.0)
            .height(0.0)
            .horizontal_alignment(HorizontalAlignment::Right)
            .vertical_alignment(VerticalAlignment::Top)
            .is_hit_test_visible(false)
            .children(children)
    }
}

#[derive(Clone, PartialEq, Eq)]
pub(in crate::winui) struct Target {
    thread_id: String,
    message_id: String,
    epoch: u64,
}

impl Target {
    pub(super) fn new(thread_id: &str, message_id: &str, epoch: u64) -> Self {
        Self {
            thread_id: thread_id.into(),
            message_id: message_id.into(),
            epoch,
        }
    }

    pub(super) fn matches(&self, thread_id: &str, message_id: &str, epoch: u64) -> bool {
        self.epoch == epoch && self.thread_id == thread_id && self.message_id == message_id
    }
}

pub(super) fn can_react(msg: &ChatMessage) -> bool {
    crate::winui::winui_message_can_react(msg)
}

fn can_recall(msg: &ChatMessage) -> bool {
    msg.is_outgoing
        && !msg.id.is_empty()
        && !msg.id.starts_with("out_")
        && !msg.id.starts_with("local_")
        && msg.action_message_id().is_ok()
        && !crate::chat::is_location_tombstone_text(msg.text.trim())
        && !msg.text.trim().starts_with("[Đã thu hồi]")
}

#[cfg(windows)]
pub(super) fn copy_text_to_clipboard(text: &str) -> bool {
    use windows_sys::Win32::Foundation::GlobalFree;
    use windows_sys::Win32::System::DataExchange::{
        CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData,
    };
    use windows_sys::Win32::System::Memory::{
        GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE,
    };
    const CF_UNICODETEXT: u32 = 13;

    let wide: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
    let bytes = wide.len().saturating_mul(size_of::<u16>());
    unsafe {
        let handle = GlobalAlloc(GMEM_MOVEABLE, bytes);
        if handle.is_null() {
            return false;
        }
        let target = GlobalLock(handle).cast::<u16>();
        if target.is_null() {
            GlobalFree(handle);
            return false;
        }
        std::ptr::copy_nonoverlapping(wide.as_ptr(), target, wide.len());
        GlobalUnlock(handle);
        if OpenClipboard(std::ptr::null_mut()) == 0 {
            GlobalFree(handle);
            return false;
        }
        let copied = if EmptyClipboard() != 0 {
            if SetClipboardData(CF_UNICODETEXT, handle).is_null() {
                GlobalFree(handle);
                false
            } else {
                true
            }
        } else {
            GlobalFree(handle);
            false
        };
        CloseClipboard();
        copied
    }
}

#[cfg(not(windows))]
pub(super) fn copy_text_to_clipboard(_text: &str) -> bool {
    false
}

impl WinUiApp {
    pub(super) fn set_message_action_visibility(
        &mut self,
        target: Target,
        active: bool,
        focus: bool,
    ) {
        if active && self.dialog_message(&target).is_none() {
            return;
        }
        let current = if focus {
            &mut self.focused_message_actions
        } else {
            &mut self.hovered_message_actions
        };
        if active {
            *current = Some(target.clone());
            self.active_message_popup_host = Some(target);
        } else if current.as_ref() == Some(&target) {
            *current = None;
            if !focus && self.open_message_reactions.as_ref() == Some(&target) {
                self.close_reaction_picker();
            }
        }
        self.sync_elevated_transcript_row();
    }

    pub(super) fn close_reaction_picker(&mut self) {
        self.open_message_reactions = None;
        self.reaction_picker_revealed = 0;
        self.reaction_picker_anim_id = self.reaction_picker_anim_id.wrapping_add(1);
        self.reaction_picker_timer = None;
    }

    pub(super) fn set_reaction_picker(
        &mut self,
        target: Target,
        open: bool,
        context: &ComponentContext<Self>,
    ) {
        if open {
            if self.open_message_reactions.as_ref() == Some(&target) {
                return;
            }
            let Some((thread, msg)) = self.dialog_message(&target) else {
                return;
            };
            if !can_react(msg) {
                return;
            }
            let can_clear = self.can_clear_reaction(&thread.id, msg);
            let total = crate::gui::REACTION_LIST.len() + usize::from(can_clear);
            self.open_message_reactions = Some(target);
            self.reaction_picker_anim_id = self.reaction_picker_anim_id.wrapping_add(1);
            let reduced =
                !self.settings.animations_enabled || crate::winui::prefers_reduced_motion();
            if reduced {
                self.reaction_picker_revealed = total;
                self.reaction_picker_timer = None;
            } else {
                self.reaction_picker_revealed = 0;
                self.schedule_reaction_picker_step(context);
            }
        } else if self.open_message_reactions.as_ref() == Some(&target) {
            self.close_reaction_picker();
        }
        self.sync_elevated_transcript_row();
    }

    fn schedule_reaction_picker_step(&mut self, context: &ComponentContext<Self>) {
        let id = self.reaction_picker_anim_id;
        let delay = crate::winui::reaction_picker_stagger_delay(
            self.reaction_picker_revealed,
            f64::from(self.settings.normalized_animation_speed()),
        );
        self.reaction_picker_timer =
            Some(context.set_local_timeout(delay, move || Message::AdvanceReactionPicker(id)));
    }

    pub(super) fn advance_reaction_picker(&mut self, id: u64, context: &ComponentContext<Self>) {
        if id != self.reaction_picker_anim_id {
            return;
        }
        let Some(target) = self.open_message_reactions.clone() else {
            self.reaction_picker_timer = None;
            return;
        };
        let Some((thread, msg)) = self.dialog_message(&target) else {
            self.close_reaction_picker();
            self.sync_elevated_transcript_row();
            return;
        };
        let can_clear = self.can_clear_reaction(&thread.id, msg);
        let total = crate::gui::REACTION_LIST.len() + usize::from(can_clear);
        self.reaction_picker_revealed = self.reaction_picker_revealed.saturating_add(1).min(total);
        if self.reaction_picker_revealed < total {
            self.schedule_reaction_picker_step(context);
        } else {
            self.reaction_picker_timer = None;
        }
    }

    pub(super) fn sync_elevated_transcript_row(&mut self) {
        if let Some(target) = self.open_message_reactions.clone() {
            self.elevated_transcript_row = Some(target);
            return;
        }
        if let Some(target) = self.reaction_burst.as_ref().map(|b| b.target.clone()) {
            self.elevated_transcript_row = Some(target);
            return;
        }
        if let Some(elevated) = &self.elevated_transcript_row {
            let still_active = self.hovered_message_actions.as_ref() == Some(elevated)
                || self.focused_message_actions.as_ref() == Some(elevated);
            if !still_active {
                self.elevated_transcript_row = None;
            }
        }
    }

    pub(super) fn dialog_message(&self, target: &Target) -> Option<(&Thread, &ChatMessage)> {
        if self.app_locked
            || self.account_switch_in_flight
            || !self.is_current_account(&self.user_uin, target.epoch)
        {
            return None;
        }
        let thread = self
            .selected_thread()
            .filter(|t| t.id == target.thread_id)?;
        let message = thread.messages.iter().find(|m| m.id == target.message_id)?;
        Some((thread, message))
    }

    pub(super) fn forward_destinations(&self) -> Vec<(String, String)> {
        let mut seen = HashSet::new();
        let mut destinations: Vec<(bool, i64, String, String)> = self
            .threads
            .iter()
            .filter(|thread| {
                !thread.id.is_empty()
                    && !thread.presentation.hidden
                    && thread.presentation.is_oa != Some(true)
                    && !self.settings.hidden_threads.contains(&thread.id)
                    && seen.insert(thread.id.as_str())
            })
            .map(|thread| {
                let pinned =
                    thread.presentation.pinned || self.settings.pinned_threads.contains(&thread.id);
                (
                    pinned,
                    super::thread_activity_ts(thread),
                    thread.id.clone(),
                    thread.name.clone(),
                )
            })
            .collect();
        destinations.sort_unstable_by(|a, b| b.0.cmp(&a.0).then_with(|| b.1.cmp(&a.1)));
        destinations.truncate(MAX_FORWARD_DESTINATIONS);
        destinations
            .into_iter()
            .map(|(_, _, id, name)| (id, name))
            .collect()
    }

    pub(super) fn message_menu_action(
        &mut self,
        target: Target,
        key: &str,
        context: &ComponentContext<Self>,
    ) {
        if let Some(destination) = key.strip_prefix("forward:") {
            let Some((source, msg)) = self.dialog_message(&target) else {
                return;
            };
            let Some(thread) = self.threads.iter().find(|thread| {
                thread.id == destination
                    && !thread.presentation.hidden
                    && thread.presentation.is_oa != Some(true)
                    && !self.settings.hidden_threads.contains(&thread.id)
            }) else {
                return;
            };
            let command = WorkerCmd::Forward {
                target_id: thread.id.clone(),
                target_is_group: thread.is_group,
                target_name: thread.name.clone(),
                msg: msg.clone(),
            };
            let _ = source;
            if !Self::send_worker(command) {
                self.set_banner(
                    BannerKind::Error,
                    "Không thể gửi yêu cầu chuyển tiếp tin nhắn.",
                );
            }
            return;
        }
        let Some((source, msg)) = self.dialog_message(&target) else {
            return;
        };
        let thread_id = source.id.clone();
        let is_group = source.is_group;
        let msg = msg.clone();
        match key {
            "copy" => {
                let text = msg.text.clone();
                if copy_text_to_clipboard(&text) {
                    self.set_banner(BannerKind::Success, "Đã sao chép tin nhắn.");
                } else {
                    self.set_banner(BannerKind::Error, "Không thể sao chép tin nhắn.");
                }
            }
            "copy_image" => {
                if let Some(url) = media::image_copy_target(&msg) {
                    let preview = self.cached_copy_preview(&msg);
                    self.copy_chat_image(url, preview, context);
                }
            }
            "download" => self.save_chat_media(&msg.id),
            "pin" => {
                if msg.is_pinned && msg.board_topic_id.trim().is_empty() {
                    self.set_banner(
                        BannerKind::Warning,
                        "Không tìm thấy mã ghim để bỏ ghim tin nhắn này.",
                    );
                    return;
                }
                let pin = !msg.is_pinned;
                let key = (thread_id.clone(), msg.id.clone());
                if self.pending_message_pins.contains(&key) {
                    return;
                }
                let topic_id = msg.board_topic_id.clone();
                if Self::send_worker(WorkerCmd::PinMessage {
                    thread_id,
                    is_group,
                    msg,
                    pin,
                    topic_id,
                }) {
                    self.pending_message_pins.insert(key);
                    let status = if pin {
                        "Đang ghim tin nhắn..."
                    } else {
                        "Đang bỏ ghim tin nhắn..."
                    };
                    self.set_banner(BannerKind::Info, status);
                } else {
                    self.set_banner(BannerKind::Error, "Không thể gửi yêu cầu ghim tin nhắn.");
                }
            }
            "star" => {
                let starred = !msg.is_starred;
                if let Some(thread) = self
                    .threads
                    .iter_mut()
                    .find(|thread| thread.id == thread_id)
                {
                    if let Some(real) = thread.messages.iter_mut().find(|item| item.id == msg.id) {
                        real.is_starred = starred;
                    }
                }
                let db = crate::store::db_path_for_account(&self.user_uin);
                if let Ok(mut store) = crate::store::MessageStore::open(&db) {
                    if starred {
                        let _ = store.save_message_item(&msg.id, &thread_id, now_unix());
                    } else {
                        let _ = store.unsave_message_item(&msg.id);
                    }
                }
                self.set_banner(
                    BannerKind::Success,
                    if starred {
                        "Đã lưu tin nhắn."
                    } else {
                        "Đã bỏ lưu tin nhắn."
                    },
                );
            }
            "details" => {
                let sender = if msg.sender.trim().is_empty() {
                    if msg.is_outgoing {
                        "Bạn"
                    } else {
                        "Không rõ"
                    }
                } else {
                    msg.sender.trim()
                };
                let time = if msg.time.trim().is_empty() {
                    "không rõ thời gian"
                } else {
                    msg.time.trim()
                };
                self.set_banner(
                    BannerKind::Info,
                    format!(
                        "Tin nhắn từ {sender} lúc {time} · Mã: {}",
                        if msg.id.is_empty() {
                            "(trống)"
                        } else {
                            msg.id.as_str()
                        }
                    ),
                );
            }
            "mention" => {
                let resolved_name = if msg.is_outgoing {
                    self.user_name.trim().to_string()
                } else {
                    self.resolve_member_display_name(source, &msg).0
                };
                let name = if resolved_name.is_empty() && msg.is_outgoing {
                    "Tôi"
                } else {
                    resolved_name.as_str()
                };
                if !name.is_empty() {
                    if self
                        .composer_text
                        .chars()
                        .last()
                        .is_some_and(|ch| !ch.is_whitespace())
                    {
                        self.composer_text.push(' ');
                    }
                    self.composer_text.push('@');
                    self.composer_text.push_str(name);
                    self.composer_text.push(' ');
                    self.focus_reply_composer = true;
                }
            }
            "reply" => {
                self.replying_to = Some(msg);
                self.focus_reply_composer = true;
            }
            "save" => {
                if !self.submit_chat_tools(super::super::chat_tools::Request::Save(
                    msg.id.clone(),
                    thread_id,
                )) {
                    self.set_banner(
                        BannerKind::Info,
                        "Đang cập nhật dữ liệu cục bộ. Vui lòng thử lại.",
                    );
                }
            }
            "edit" => {
                self.update_rich_messages(
                    rich_messages::Action::StartEditMessage(msg.id.clone()),
                    context,
                );
            }
            "edit_history" => {
                self.update_rich_messages(
                    rich_messages::Action::OpenEditHistory(msg.id.clone()),
                    context,
                );
            }
            "translate" => {
                self.update_rich_messages(
                    rich_messages::Action::TranslateMessage(msg.id.clone()),
                    context,
                );
            }
            "forward_multi" => {
                self.update_viewers(viewers::Action::OpenForwardModal(msg.id.clone()), context);
            }
            "remind" => {
                self.update_viewers(viewers::Action::OpenReminderPicker(msg.id.clone()), context);
            }
            "doc_preview" => {
                if let (Some(url), Some((_, file_name))) = (
                    crate::gui::winui_bridge::attachment_url(&msg),
                    crate::gui::winui_bridge::attachment_info(&msg),
                ) {
                    self.update_viewers(
                        viewers::Action::OpenDocPreview {
                            msg_id: msg.id.clone(),
                            url: url.to_owned(),
                            file_name,
                        },
                        context,
                    );
                }
            }
            "print_image" => {
                if let Some(url) = crate::gui::winui_bridge::photo_download_url(&msg)
                    .or_else(|| crate::gui::winui_bridge::photo_url(&msg))
                {
                    let fallback_url = crate::gui::winui_bridge::photo_url(&msg);
                    let doc_name = msg
                        .link_title
                        .clone()
                        .unwrap_or_else(|| "Zaslop_Photo.png".into());
                    self.update_viewers(
                        viewers::Action::OpenPrintModal {
                            url,
                            fallback_url,
                            doc_name,
                        },
                        context,
                    );
                }
            }
            "recall" => {
                if !can_recall(&msg) {
                    return;
                }
                self.pending_recall_message = Some((thread_id, is_group, msg));
            }
            "delete" => {
                self.pending_delete_message = Some((thread_id, is_group, msg));
            }
            _ => {}
        }
    }

    fn optimistic_own_reaction(
        &self,
        thread_id: &str,
        msg: &ChatMessage,
    ) -> Option<Option<&'static str>> {
        let key = (thread_id.to_owned(), msg.id.clone());
        let (override_val, saved_count) = self.own_reaction_overrides.get(&key)?;
        (self.reaction_inbox.own_event_count(msg, &self.user_uin) == *saved_count)
            .then_some(*override_val)
    }

    pub(super) fn selected_own_reaction(
        &self,
        thread_id: &str,
        msg: &ChatMessage,
    ) -> Option<(&'static str, &'static str, &'static str)> {
        crate::winui::resolve_selected_own_reaction(
            msg,
            &self.reaction_inbox,
            &self.user_uin,
            self.optimistic_own_reaction(thread_id, msg),
        )
    }

    pub(super) fn can_clear_reaction(&self, thread_id: &str, msg: &ChatMessage) -> bool {
        crate::winui::can_clear_own_reaction(
            msg,
            &self.reaction_inbox,
            &self.user_uin,
            self.optimistic_own_reaction(thread_id, msg),
        )
    }

    pub(super) fn react_to_message(
        &mut self,
        target: &Target,
        code: &str,
        origin: ReactionOrigin,
        context: &ComponentContext<Self>,
    ) {
        let Some((thread, msg)) = self.dialog_message(target) else {
            return;
        };
        if !can_react(msg) {
            return;
        }
        let thread_id = thread.id.clone();
        let is_group = thread.is_group;
        let msg_clone = msg.clone();
        let is_clear = crate::chat::is_clear_reaction(code);
        let has_clear = self.can_clear_reaction(&thread_id, &msg_clone);
        let own_count = self
            .reaction_inbox
            .own_event_count(&msg_clone, &self.user_uin);
        let override_key = (thread_id.clone(), msg_clone.id.clone());
        let matched_entry = crate::gui::REACTION_LIST
            .iter()
            .find(|&&(emoji, _, _)| emoji == code)
            .copied();
        let command = WorkerCmd::React {
            uin: self.user_uin.clone(),
            epoch: target.epoch,
            to_id: thread_id,
            is_group,
            msg: msg_clone,
            reaction: code.to_owned(),
        };
        if is_clear {
            self.own_reaction_overrides
                .insert(override_key.clone(), (None, own_count));
        } else if let Some((canonical_code, _, _)) = matched_entry {
            self.own_reaction_overrides
                .insert(override_key.clone(), (Some(canonical_code), own_count));
        }
        self.set_reaction_picker(target.clone(), false, context);
        if !Self::send_worker(command) {
            self.own_reaction_overrides.remove(&override_key);
            self.set_banner(
                BannerKind::Error,
                if is_clear {
                    "Không thể bỏ cảm xúc."
                } else {
                    "Không thể gửi cảm xúc."
                },
            );
            return;
        }
        if is_clear {
            return;
        }
        let Some((_, emoji_key, _)) = matched_entry else {
            return;
        };
        if !self.settings.animations_enabled || crate::winui::prefers_reduced_motion() {
            return;
        }
        self.reaction_burst_id = self.reaction_burst_id.wrapping_add(1);
        self.reaction_burst = Some(ReactionBurst {
            target: target.clone(),
            emoji_key,
            origin,
            phase: BurstPhase::Mount,
            speed: f64::from(self.settings.normalized_animation_speed()),
            has_clear,
        });
        self.sync_elevated_transcript_row();
        self.schedule_reaction_burst(context, Duration::from_millis(24));
    }

    fn schedule_reaction_burst(&mut self, context: &ComponentContext<Self>, delay: Duration) {
        let id = self.reaction_burst_id;
        self.reaction_burst_timer =
            Some(context.set_local_timeout(delay, move || Message::AdvanceReactionBurst(id)));
    }

    pub(super) fn advance_reaction_burst(&mut self, id: u64, context: &ComponentContext<Self>) {
        let Some(burst) = self
            .reaction_burst
            .as_mut()
            .filter(|_| id == self.reaction_burst_id)
        else {
            return;
        };
        let (phase, duration) = match burst.phase {
            BurstPhase::Mount => (BurstPhase::Launch, burst.duration(150)),
            BurstPhase::Launch => (BurstPhase::Fade, burst.duration(210)),
            BurstPhase::Fade => {
                self.clear_reaction_burst();
                return;
            }
        };
        burst.phase = phase;
        self.schedule_reaction_burst(context, duration);
    }

    pub(super) fn clear_reaction_burst(&mut self) {
        self.reaction_burst = None;
        self.reaction_burst_timer = None;
        self.sync_elevated_transcript_row();
    }

    fn forward_entries(&self) -> Vec<PopupEntry> {
        let mut entries: Vec<PopupEntry> = self
            .forward_destinations()
            .into_iter()
            .map(|(id, name)| PopupEntry::item(format!("forward:{id}"), name, None))
            .collect();
        if entries.is_empty() {
            entries.push(PopupEntry::disabled(
                "forward_none",
                "Không có hội thoại",
                None,
            ));
        }
        entries
    }

    fn action_entries(
        &self,
        thread_id: &str,
        msg: &ChatMessage,
        is_group: bool,
        forward_entries: &[PopupEntry],
    ) -> Vec<PopupEntry> {
        let has_text = !msg.text.trim().is_empty();
        let copy = if has_text {
            PopupEntry::item("copy", "Sao chép tin nhắn", Some(assets::ZaloIcon::Copy))
        } else {
            PopupEntry::disabled("copy", "Sao chép tin nhắn", Some(assets::ZaloIcon::Copy))
        };
        let pin_icon = if msg.is_pinned {
            assets::ZaloIcon::Unpin
        } else {
            assets::ZaloIcon::Pin
        };
        let pin_label = if msg.is_pinned {
            "Bỏ ghim tin nhắn"
        } else {
            "Ghim tin nhắn"
        };
        let star_icon = if msg.is_starred {
            assets::ZaloIcon::StarFilled
        } else {
            assets::ZaloIcon::Star
        };
        let star_label = if msg.is_starred {
            "Bỏ đánh dấu tin nhắn"
        } else {
            "Đánh dấu tin nhắn"
        };
        let mut items = vec![
            copy,
            PopupEntry::item("reply", "Trả lời", Some(assets::ZaloIcon::Quote)),
            PopupEntry::submenu(
                "forward_menu",
                "Chuyển tiếp",
                Some(assets::ZaloIcon::Forward),
                forward_entries.to_vec(),
            ),
        ];
        if media::image_copy_target(msg).is_some() {
            items.insert(
                0,
                PopupEntry::item("copy_image", "Sao chép hình ảnh", Some(assets::ZaloIcon::Copy)),
            );
        }
        if is_group
            && !msg.is_outgoing
            && (!msg.sender.trim().is_empty() || msg.wire_ref.sender.is_some())
        {
            items.push(PopupEntry::item(
                "mention",
                "Nhắc tên",
                Some(assets::ZaloIcon::User),
            ));
        }
        if media::download_target(msg).is_some() {
            items.push(PopupEntry::item(
                "download",
                "Tải xuống",
                Some(assets::ZaloIcon::Download),
            ));
        }
        items.push(PopupEntry::separator());
        items.push(PopupEntry::item("pin", pin_label, Some(pin_icon)));
        items.push(PopupEntry::item("star", star_label, Some(star_icon)));
        items.push(PopupEntry::item(
            "save",
            "Lưu tin nhắn",
            Some(assets::ZaloIcon::TodoLine),
        ));
        items.push(PopupEntry::item(
            "forward_multi",
            "Chuyển tiếp nhiều người...",
            Some(assets::ZaloIcon::Forward),
        ));
        items.push(PopupEntry::item(
            "remind",
            "Nhắc hẹn tin nhắn",
            Some(assets::ZaloIcon::Reminder),
        ));
        if !msg.text.trim().is_empty() && !msg.text.trim().starts_with("[Đã thu hồi]") {
            items.push(PopupEntry::item(
                "translate",
                "Dịch tin nhắn",
                Some(assets::ZaloIcon::Language),
            ));
        }
        if msg.is_outgoing
            && !msg.id.is_empty()
            && !msg.text.trim().is_empty()
            && !msg.text.trim().starts_with("[Đã thu hồi]")
        {
            items.push(PopupEntry::item(
                "edit",
                "Chỉnh sửa tin nhắn",
                Some(assets::ZaloIcon::EditName),
            ));
        }
        if msg.edited && !msg.id.is_empty() {
            items.push(PopupEntry::item(
                "edit_history",
                "Lịch sử chỉnh sửa",
                Some(assets::ZaloIcon::Clock),
            ));
        }
        if crate::gui::winui_bridge::photo_url(msg).is_some() {
            items.push(PopupEntry::item(
                "print_image",
                "In ảnh...",
                Some(assets::ZaloIcon::Photo),
            ));
        }
        if let Some(kind_id) = crate::gui::winui_bridge::attachment_kind_id(msg) {
            if matches!(kind_id, "pdf" | "word" | "excel" | "ppt" | "txt") {
                items.push(PopupEntry::item(
                    "doc_preview",
                    "Xem trước tài liệu",
                    Some(assets::ZaloIcon::BoardNote),
                ));
            }
        }
        if can_react(msg) {
            let mut reactions: Vec<PopupEntry> = crate::gui::REACTION_LIST
                .iter()
                .map(|&(code, _, title)| PopupEntry::item(format!("react:{code}"), title, None))
                .collect();
            if self.can_clear_reaction(thread_id, msg) {
                reactions.push(PopupEntry::separator());
                reactions.push(PopupEntry::item(
                    format!("react:{}", crate::chat::CLEAR_REACTION_CODE),
                    "Bỏ cảm xúc",
                    Some(assets::ZaloIcon::Close),
                ));
            }
            items.push(PopupEntry::submenu(
                "react_menu",
                "Thả cảm xúc",
                Some(assets::ZaloIcon::ReactionTrigger),
                reactions,
            ));
        }
        items.push(PopupEntry::item(
            "details",
            "Xem chi tiết",
            Some(assets::ZaloIcon::Info),
        ));
        items.push(PopupEntry::separator());
        if can_recall(msg) {
            items.push(PopupEntry::destructive(
                "recall",
                "Thu hồi",
                Some(assets::ZaloIcon::Recall),
            ));
        }
        items.push(PopupEntry::destructive(
            "delete",
            "Xóa chỉ ở phía tôi",
            Some(assets::ZaloIcon::Trash),
        ));
        items
    }

    pub(super) fn native_message_menu(
        &self,
        action_entries: &[PopupEntry],
        target: Target,
        context: &mut ViewContext<Self>,
    ) -> Menu {
        Menu::new(
            native_menu_items(action_entries),
            context.callback(move |key: Key| {
                Message::MessageMenuAction(
                    target.clone(),
                    key.as_str().unwrap_or_default().to_owned(),
                )
            }),
        )
    }

    pub(super) fn message_menu_for_text(
        &self,
        msg: &ChatMessage,
        thread: &Thread,
        context: &mut ViewContext<Self>,
    ) -> Option<Menu> {
        if msg.id.is_empty() {
            return None;
        }
        let target = Target::new(&thread.id, &msg.id, self.active_account_epoch);
        let active = self.hovered_message_actions.as_ref() == Some(&target)
            || self.focused_message_actions.as_ref() == Some(&target)
            || self.active_message_popup_host.as_ref() == Some(&target);
        if !active {
            return None;
        }
        let forward_entries = self.forward_entries();
        let action_entries =
            self.action_entries(&thread.id, msg, thread.is_group, &forward_entries);
        Some(self.native_message_menu(&action_entries, target, context))
    }

    pub(super) fn render_message_with_actions(
        &self,
        mut bubble: Border,
        reaction_pill: Option<View>,
        has_floating_footer: bool,
        is_last_in_group: bool,
        is_standalone_card: bool,
        msg: &ChatMessage,
        thread: &Thread,
        palette: &Palette,
        context: &mut ViewContext<Self>,
    ) -> Border {
        if msg.id.is_empty() && reaction_pill.is_none() {
            return bubble;
        }
        let target = Target::new(&thread.id, &msg.id, self.active_account_epoch);
        let hovered = self.hovered_message_actions.as_ref() == Some(&target);
        let focused = self.focused_message_actions.as_ref() == Some(&target);
        let can_react = can_react(msg);
        let has_reactions = can_react || reaction_pill.is_some();
        // Reserve a separate lane for floating metadata, even before the hover controls mount.
        let reaction_footer = has_floating_footer && has_reactions;
        let overhang = crate::winui::message_bubble_overhang(
            reaction_pill.is_some(),
            can_react,
            is_last_in_group,
            is_standalone_card,
            has_floating_footer,
        );
        if self.settings.double_click_to_reply {
            let reply_target = target.clone();
            bubble = bubble.on_double_tapped(
                context.message(Message::MessageMenuAction(reply_target, "reply".into())),
            );
        }
        let focus = target.clone();
        let blur = target.clone();
        let (bubble_column, button_column) = if msg.is_outgoing { (1, 0) } else { (0, 1) };
        let actions_visible = hovered || focused;
        let mount_actions =
            actions_visible || self.active_message_popup_host.as_ref() == Some(&target);
        let (action_slot, action_menu): (View, Option<Menu>) = if mount_actions {
            let forward_entries = self.forward_entries();
            let action_entries =
                self.action_entries(&thread.id, msg, thread.is_group, &forward_entries);
            let action_menu = self.native_message_menu(&action_entries, target.clone(), context);
            let on_pick: Rc<dyn Fn(String) -> Message> = {
                let target = target.clone();
                Rc::new(move |key| Message::MessageMenuAction(target.clone(), key))
            };
            let forward_menu = native_menu(&forward_entries, context, Rc::clone(&on_pick));
            let action_popup_menu = native_menu(&action_entries, context, on_pick);
            let subtle = super::views::zalo_subtle_resources(palette);
            let quick_reply = Button::new()
                .style(ButtonStyle::Subtle)
                .resource_overrides(subtle.clone())
                .min_width(0.0)
                .min_height(0.0)
                .width(QUICK_ACTION_SIZE)
                .height(QUICK_ACTION_SIZE)
                .padding(0.0)
                .automation_name("Trả lời")
                .is_enabled(actions_visible)
                .content(assets::zalo_icon(
                    assets::ZaloIcon::Quote,
                    palette.text_secondary,
                    16.5,
                ))
                .on_click(
                    context.message(Message::MessageMenuAction(target.clone(), "reply".into())),
                )
                .tooltip("Trả lời");
            let quick_forward = Button::new()
                .style(ButtonStyle::Subtle)
                .resource_overrides(subtle.clone())
                .min_width(0.0)
                .min_height(0.0)
                .width(QUICK_ACTION_SIZE)
                .height(QUICK_ACTION_SIZE)
                .padding(0.0)
                .automation_name("Chuyển tiếp nhanh")
                .is_enabled(actions_visible)
                .content(assets::zalo_icon(
                    assets::ZaloIcon::Forward,
                    palette.text_secondary,
                    16.5,
                ))
                .tooltip("Chuyển tiếp")
                .menu(forward_menu);
            let quick_more = Button::new()
                .style(ButtonStyle::Subtle)
                .resource_overrides(subtle)
                .min_width(0.0)
                .min_height(0.0)
                .width(QUICK_ACTION_SIZE)
                .height(QUICK_ACTION_SIZE)
                .padding(0.0)
                .automation_name("Thao tác tin nhắn")
                .is_enabled(actions_visible)
                .content(assets::zalo_icon(
                    assets::ZaloIcon::More,
                    palette.text_secondary,
                    16.5,
                ))
                .tooltip("Thêm thao tác")
                .menu(action_popup_menu);
            let action_bar = StackPanel::new()
                .orientation(Orientation::Horizontal)
                .spacing(1.0)
                .opacity(if actions_visible { 1.0 } else { 0.0 })
                .is_hit_test_visible(actions_visible)
                .keyed_children([
                    keyed("reply", quick_reply),
                    keyed("forward", quick_forward),
                    keyed("more", quick_more),
                ]);
            (action_bar.into(), Some(action_menu))
        } else {
            (
                Border::new()
                    .width(QUICK_ACTION_SIZE * 3.0 + 2.0)
                    .height(QUICK_ACTION_SIZE)
                    .is_hit_test_visible(false)
                    .into(),
                None,
            )
        };
        let mut children: Vec<View> = vec![
            bubble
                .grid_column(bubble_column)
                .horizontal_alignment(if msg.is_outgoing {
                    HorizontalAlignment::Right
                } else {
                    HorizontalAlignment::Left
                })
                .margin(Thickness::new(0.0, 0.0, 0.0, overhang))
                .into(),
            Border::new()
                .grid_column(button_column)
                .vertical_alignment(VerticalAlignment::Bottom)
                .margin(Thickness::new(0.0, 0.0, 0.0, overhang))
                .pointer_cursor(InputSystemCursorShape::Hand)
                .allow_focus_on_interaction(false)
                .content(action_slot)
                .into(),
        ];
        let expanded = self.open_message_reactions.as_ref() == Some(&target);
        let show_trigger = can_react && (hovered || focused || expanded);
        let burst = self
            .reaction_burst
            .as_ref()
            .filter(|burst| can_react && burst.target == target);
        if show_trigger || burst.is_some() || reaction_pill.is_some() {
            let align_left = reaction_footer && !msg.is_outgoing;
            let mut reaction_stack = Vec::new();
            let mut trigger_children = Vec::new();
            if let Some(pill) = reaction_pill {
                reaction_stack.push(keyed("count", pill));
            }
            if show_trigger {
                let enter_heart = target.clone();
                let react_subtle = super::views::zalo_subtle_resources(palette);
                let own_reaction = self.selected_own_reaction(&thread.id, msg);
                let can_clear = self.can_clear_reaction(&thread.id, msg);
                let (trigger_code, trigger_key, trigger_title) =
                    own_reaction.unwrap_or((DEFAULT_REACTION.0, DEFAULT_REACTION.1, "Thích"));
                let trigger_icon = if own_reaction.is_some() {
                    reaction_icon_sized(trigger_code, trigger_key, 16.0)
                } else {
                    assets::reaction_trigger_thumb(15.0)
                };
                let trigger_help = if own_reaction.is_some() {
                    "Chọn để thả thêm. Rê chuột để đổi hoặc bỏ cảm xúc."
                } else {
                    "Chọn để thích. Rê chuột để xem các cảm xúc khác."
                };
                let heart = Button::new()
                    .style(ButtonStyle::Subtle)
                    .resource_overrides(react_subtle.clone())
                    .min_width(0.0)
                    .min_height(0.0)
                    .width(TRIGGER_BUTTON_SIZE)
                    .height(TRIGGER_BUTTON_SIZE)
                    .padding(0.0)
                    .automation_name(trigger_title)
                    .automation_help_text(trigger_help)
                    .content(trigger_icon)
                    .on_click(context.message(Message::QuickReact(
                        target.clone(),
                        trigger_code,
                        ReactionOrigin::Trigger,
                    )));
                let heart = Border::new()
                    .background(Color::transparent())
                    .content(heart)
                    .on_pointer_entered(context.callback(move |_: PointerEventInfo| {
                        Message::ShowReactionPicker(enter_heart.clone(), true)
                    }));
                let trigger_chip = Border::new()
                    .background(palette.reaction_bg)
                    .border_brush(palette.reaction_border_brush())
                    .border_thickness(1.0)
                    .width(TRIGGER_CHIP_SIZE)
                    .height(TRIGGER_CHIP_SIZE)
                    .corner_radius(TRIGGER_CHIP_SIZE / 2.0)
                    .vertical_alignment(VerticalAlignment::Bottom)
                    .content(heart);
                trigger_children.push(keyed("trigger", trigger_chip));
                if expanded {
                    let reduced = !self.settings.animations_enabled
                        || crate::winui::prefers_reduced_motion();
                    let speed = f64::from(self.settings.normalized_animation_speed());
                    let mut reactions: Vec<KeyedView> = crate::gui::REACTION_LIST
                        .iter()
                        .enumerate()
                        .map(|(index, &(code, key, title))| {
                            let is_selected = own_reaction
                                .is_some_and(|(own_code, _, _)| own_code == code);
                            let pose = crate::winui::reaction_picker_icon_pose(
                                index,
                                self.reaction_picker_revealed,
                                speed,
                                reduced,
                            );
                            let btn = Button::new()
                                .style(ButtonStyle::Subtle)
                                .resource_overrides(react_subtle.clone())
                                .min_width(0.0)
                                .min_height(0.0)
                                .width(REACTION_BUTTON_SIZE)
                                .height(REACTION_BUTTON_SIZE)
                                .padding(0.0)
                                .automation_name(title)
                                .content(reaction_icon(code, key))
                                .on_click(context.message(Message::QuickReact(
                                    target.clone(),
                                    code,
                                    ReactionOrigin::Picker(index),
                                )))
                                .tooltip(title);
                            let mut item = Border::new()
                                .corner_radius(REACTION_BUTTON_SIZE / 2.0)
                                .background(if is_selected {
                                    palette.selected
                                } else {
                                    Color::transparent()
                                })
                                .opacity(pose.opacity)
                                .translation(0.0, pose.translate_y)
                                .scale(pose.scale, pose.scale)
                                .content(btn);
                            if let Some(ms) = pose.opacity_ms {
                                item = item.opacity_transition(Duration::from_millis(ms));
                            }
                            if let Some(ms) = pose.transform_ms {
                                item = item
                                    .translation_transition(Duration::from_millis(ms))
                                    .scale_transition(Duration::from_millis(ms));
                            }
                            keyed(format!("rx-{index}"), item)
                        })
                        .collect();
                    if can_clear {
                        let clear_pose = crate::winui::reaction_picker_icon_pose(
                            crate::gui::REACTION_LIST.len(),
                            self.reaction_picker_revealed,
                            speed,
                            reduced,
                        );
                        let mut clear_sep = Border::new()
                            .width(1.0)
                            .height(16.0)
                            .background(palette.border_brush())
                            .vertical_alignment(VerticalAlignment::Center)
                            .margin(Thickness::new(2.0, 0.0, 2.0, 0.0))
                            .opacity(clear_pose.opacity)
                            .translation(0.0, clear_pose.translate_y)
                            .scale(clear_pose.scale, clear_pose.scale);
                        if let Some(ms) = clear_pose.opacity_ms {
                            clear_sep = clear_sep.opacity_transition(Duration::from_millis(ms));
                        }
                        if let Some(ms) = clear_pose.transform_ms {
                            clear_sep = clear_sep
                                .translation_transition(Duration::from_millis(ms))
                                .scale_transition(Duration::from_millis(ms));
                        }
                        reactions.push(keyed("rx-sep", clear_sep));
                        let clear_btn = Button::new()
                            .style(ButtonStyle::Subtle)
                            .resource_overrides(react_subtle.clone())
                            .min_width(0.0)
                            .min_height(0.0)
                            .width(REACTION_BUTTON_SIZE)
                            .height(REACTION_BUTTON_SIZE)
                            .padding(0.0)
                            .automation_name("Bỏ cảm xúc")
                            .content(assets::zalo_icon(
                                assets::ZaloIcon::Close,
                                palette.text_secondary,
                                13.5,
                            ))
                            .on_click(context.message(Message::QuickReact(
                                target.clone(),
                                crate::chat::CLEAR_REACTION_CODE,
                                ReactionOrigin::Trigger,
                            )))
                            .tooltip("Bỏ cảm xúc");
                        let mut clear_wrap = Border::new()
                            .opacity(clear_pose.opacity)
                            .translation(0.0, clear_pose.translate_y)
                            .scale(clear_pose.scale, clear_pose.scale)
                            .content(clear_btn);
                        if let Some(ms) = clear_pose.opacity_ms {
                            clear_wrap = clear_wrap.opacity_transition(Duration::from_millis(ms));
                        }
                        if let Some(ms) = clear_pose.transform_ms {
                            clear_wrap = clear_wrap
                                .translation_transition(Duration::from_millis(ms))
                                .scale_transition(Duration::from_millis(ms));
                        }
                        reactions.push(keyed("rx-clear", clear_wrap));
                    }
                    let (left, top) = crate::winui::reaction_picker_canvas_offset_with_clear(
                        msg.is_outgoing,
                        align_left,
                        can_clear,
                    );
                    let pill_pose = crate::winui::reaction_picker_pill_pose(
                        self.reaction_picker_revealed,
                        speed,
                        reduced,
                    );
                    let mut picker_pill = Border::new()
                        .background(palette.reaction_bg)
                        .border_brush(palette.reaction_border_brush())
                        .border_thickness(1.0)
                        .corner_radius(18.0)
                        .padding(Thickness::new(
                            PICKER_PADDING_X,
                            PICKER_PADDING_Y,
                            PICKER_PADDING_X,
                            PICKER_PADDING_Y,
                        ))
                        .opacity(pill_pose.opacity)
                        .translation(0.0, pill_pose.translate_y)
                        .scale(pill_pose.scale, pill_pose.scale)
                        .content(
                            StackPanel::new()
                                .orientation(Orientation::Horizontal)
                                .spacing(PICKER_GAP)
                                .keyed_children(reactions),
                        );
                    if let Some(ms) = pill_pose.opacity_ms {
                        picker_pill = picker_pill.opacity_transition(Duration::from_millis(ms));
                    }
                    if let Some(ms) = pill_pose.transform_ms {
                        picker_pill = picker_pill
                            .translation_transition(Duration::from_millis(ms))
                            .scale_transition(Duration::from_millis(ms));
                    }
                    let picker_bridge = Border::new()
                        .background(Color::transparent())
                        .padding(Thickness::new(0.0, 0.0, 0.0, 8.0))
                        .canvas_left(left)
                        .canvas_top(top)
                        .content(picker_pill);
                    let picker_canvas = Canvas::new()
                        .width(0.0)
                        .height(0.0)
                        .horizontal_alignment(HorizontalAlignment::Right)
                        .vertical_alignment(VerticalAlignment::Top)
                        .children((picker_bridge,));
                    trigger_children.push(keyed("picker", picker_canvas));
                }
            }
            if let Some(burst) = burst {
                trigger_children.push(keyed(
                    format!("burst-{}", self.reaction_burst_id),
                    burst.render(msg.is_outgoing, align_left),
                ));
            }
            if !trigger_children.is_empty() {
                let chip = keyed(
                    "trigger-slot",
                    Grid::new()
                        .width(TRIGGER_CHIP_SIZE)
                        .height(TRIGGER_CHIP_SIZE)
                        .vertical_alignment(VerticalAlignment::Bottom)
                        .is_hit_test_visible(show_trigger)
                        .keyed_children(trigger_children),
                );
                if align_left {
                    reaction_stack.insert(0, chip);
                } else {
                    reaction_stack.push(chip);
                }
            }
            let bar_bottom_margin =
                crate::winui::reaction_bar_bottom_margin(overhang, reaction_footer);
            let mut reaction_bar = Border::new()
                .background(Color::transparent())
                .grid_row(i32::from(reaction_footer))
                .grid_column(if reaction_footer { 0 } else { bubble_column })
                .grid_column_span(if reaction_footer { 2 } else { 1 })
                .horizontal_alignment(if align_left {
                    HorizontalAlignment::Left
                } else {
                    HorizontalAlignment::Right
                })
                .vertical_alignment(VerticalAlignment::Bottom)
                .margin(if align_left {
                    Thickness::new(REACTION_BAR_INSET, 0.0, 0.0, bar_bottom_margin)
                } else {
                    Thickness::new(0.0, 0.0, REACTION_BAR_INSET, bar_bottom_margin)
                })
                .pointer_cursor(InputSystemCursorShape::Hand)
                .allow_focus_on_interaction(false)
                .content(
                    StackPanel::new()
                        .orientation(Orientation::Horizontal)
                        .spacing(4.0)
                        .horizontal_alignment(HorizontalAlignment::Right)
                        .vertical_alignment(VerticalAlignment::Bottom)
                        .keyed_children(reaction_stack),
                );
            if show_trigger {
                let exit_picker = target.clone();
                reaction_bar =
                    reaction_bar.on_pointer_exited(context.callback(move |_: PointerEventInfo| {
                        Message::ShowReactionPicker(exit_picker.clone(), false)
                    }));
            }
            children.push(reaction_bar.into());
        }
        let enter = target.clone();
        let leave = target.clone();
        let last_scroll = Rc::clone(&self.last_transcript_scroll_at);
        let hover_mounted = Rc::clone(&self.hover_actions_mounted);
        let enter_sender = context.sender();
        let leave_sender = context.sender();
        let menu_host = Border::new()
            .background(Color::transparent())
            .is_tab_stop(true)
            .allow_focus_on_interaction(false)
            .automation_name("Thao tác với tin nhắn")
            .on_got_focus(context.callback(move |event: FocusEventInfo| {
                Message::FocusMessageActions(
                    focus.clone(),
                    event.state == ElementFocusState::Keyboard || !event.is_direct,
                )
            }))
            .on_lost_focus(context.callback(move |_: FocusEventInfo| {
                Message::FocusMessageActions(blur.clone(), false)
            }))
            .on_pointer_entered(RoutedCallback::new(move |_: PointerEventInfo| {
                if last_scroll
                    .get()
                    .is_some_and(|t| t.elapsed() < Duration::from_millis(300))
                {
                    return false;
                }
                let _ = enter_sender.send(Message::HoverMessageActions(enter.clone(), true));
                false
            }))
            .on_pointer_exited(RoutedCallback::new(move |_: PointerEventInfo| {
                if !hover_mounted.get() {
                    return false;
                }
                let _ = leave_sender.send(Message::HoverMessageActions(leave.clone(), false));
                false
            }))
            .content(
                Grid::new()
                    .rows([
                        GridLength::Auto,
                        GridLength::Pixel(if reaction_footer {
                            REACTION_FOOTER_HEIGHT
                        } else {
                            0.0
                        }),
                    ])
                    .columns([GridLength::Auto, GridLength::Auto])
                    .column_spacing(4.0)
                    .children(children),
            );
        let menu_host: View = if let Some(action_menu) = action_menu {
            menu_host.menu(action_menu)
        } else {
            menu_host.into()
        };
        Border::new().content(menu_host)
    }
}
