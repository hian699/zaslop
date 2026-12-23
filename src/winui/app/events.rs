use super::*;
use crate::chat::{merge_thread_into, ChatMessage, Thread};
use crate::winui::util::{now_unix, truncate_chars};

impl WinUiApp {
    pub(super) fn handle_worker_event(&mut self, event: WorkerEvent) {
        match event {
            WorkerEvent::ProfileLoaded(uin, epoch, id, result) => {
                if self.is_current_account(&uin, epoch) && !self.account_switch_in_flight {
                    self.finish_profile(&id, result);
                }
            }
            WorkerEvent::SocialAvatarsLoaded(uin, epoch, result) => {
                if self.is_current_account(&uin, epoch) && !self.account_switch_in_flight {
                    self.finish_social_avatars(result);
                }
            }
            WorkerEvent::ChatToolsFinished(uin, epoch, result) => {
                if self.is_current_account(&uin, epoch) && !self.account_switch_in_flight {
                    self.finish_chat_tools(result);
                }
            }
            WorkerEvent::MessageSearchFinished(uin, epoch, request_id, result) => {
                if self.is_current_account(&uin, epoch) && !self.account_switch_in_flight {
                    self.finish_message_search(request_id, result);
                }
            }
            WorkerEvent::ScheduledListUpdated(uin, epoch) => {
                if self.is_current_account(&uin, epoch)
                    && self.social.workspace == social::Workspace::ChatTools
                {
                    self.refresh_chat_tools();
                }
            }
            WorkerEvent::ScheduledMessageSent {
                uin,
                epoch,
                client_message_id,
                thread_id,
                text,
                msg_id,
            } => {
                if self.is_current_account(&uin, epoch) && !self.account_switch_in_flight {
                    self.handle_message_sent(&thread_id, text, client_message_id, msg_id, None);
                }
            }
            WorkerEvent::QrReady { timeout_secs, png } => {
                self.qr_png = png;
                self.qr_state = QrState::Ready;
                self.qr_timeout_secs = timeout_secs;
                self.qr_expires_at = Some(Instant::now() + Duration::from_secs(timeout_secs));
                self.qr_scanned_name.clear();
                self.qr_status = "Mở ứng dụng Zalo trên điện thoại và quét mã".into();
                self.login_in_progress = false;
            }
            WorkerEvent::QrScanned(name) => {
                self.qr_state = QrState::Scanned;
                self.qr_scanned_name = name.clone();
                self.qr_expires_at = None;
                self.qr_status =
                    format!("Đã quét bởi {name} - Vui lòng bấm Đăng nhập trên điện thoại.");
                self.login_in_progress = false;
            }
            WorkerEvent::QrFailed(err) => {
                self.login_in_progress = false;
                self.qr_state = QrState::Failed;
                self.qr_expires_at = None;
                self.qr_status = err;
            }
            WorkerEvent::LoginSuccess { name, uin, avatar } => {
                if self.account_switch_in_flight {
                    return;
                }
                if crate::winui::is_login_refresh(self.is_logged_in, &self.user_uin, &uin) {
                    if !name.trim().is_empty() {
                        self.user_name = name;
                    }
                    if let Some(avatar) = avatar.filter(|value| !value.trim().is_empty()) {
                        self.user_avatar = Some(avatar);
                    }
                    self.login_in_progress = false;
                    self.login_status_msg.clear();
                    self.qr_png = None;
                    self.qr_expires_at = None;
                    self.active_account_epoch = crate::account_manager::account_epoch();
                    self.status_msg = "Trực tuyến · Đồng bộ thời gian thực".into();
                    self.schedule_assets();
                    return;
                }
                self.reset_workspace_state();
                self.is_logged_in = true;
                self.login_in_progress = false;
                self.login_status_msg.clear();
                self.user_name = name.clone();
                self.user_uin = uin.clone();
                self.user_avatar = avatar.filter(|value| !value.trim().is_empty());
                crate::account_manager::set_active_uin(&uin);
                crate::gui::winui_bridge::reset_media_scope(&uin);
                let _ = crate::account_manager::save_current_account_snapshot(&uin);
                self.settings
                    .switch_account_preferences(None, &uin, now_unix());
                self.save_settings();
                self.active_account_epoch = crate::account_manager::account_epoch();
                self.password_input.clear();
                self.phone_input.clear();
                self.qr_png = None;
                self.qr_expires_at = None;
                self.reload_saved_accounts();
                self.status_msg = "Trực tuyến · Đồng bộ thời gian thực".into();
                crate::gui::winui_bridge::publish_known_threads(
                    &self.user_uin,
                    self.active_account_epoch,
                    &self.threads,
                );
                crate::gui::winui_bridge::publish_vanish_threads(
                    &self.user_uin,
                    self.active_account_epoch,
                    &self.threads,
                );
                self.set_banner(
                    BannerKind::Success,
                    format!("Đăng nhập thành công với tư cách {name}."),
                );
                let _ = WinUiApp::send_worker(WorkerCmd::RefreshThreads);
                self.schedule_assets();
            }
            WorkerEvent::LoginFailed(err) => {
                self.login_in_progress = false;
                self.login_status_msg = format!("Lỗi đăng nhập: {err}");
                self.set_banner(BannerKind::Error, format!("Đăng nhập thất bại: {err}"));
            }
            WorkerEvent::FriendsLoaded {
                account,
                epoch,
                ids,
            } => {
                if self.is_current_account(&account, epoch) {
                    self.social.friend_ids = ids;
                }
            }
            WorkerEvent::TimelineLoaded {
                account,
                epoch,
                result,
            } => {
                if self.is_current_account(&account, epoch) {
                    self.finish_timeline(result);
                }
            }
            WorkerEvent::ThreadsUpdated {
                account,
                epoch,
                mut threads,
                live,
            } => {
                if !self.is_logged_in
                    || self.user_uin.is_empty()
                    || account != self.user_uin
                    || epoch != self.active_account_epoch
                    || epoch != crate::account_manager::account_epoch()
                {
                    return;
                }
                for thread in &mut threads {
                    if let Some(deletions) = self.synced_deletions.get(&thread.id) {
                        crate::chat::apply_message_deletions(thread, deletions);
                    }
                }
                if live && self.settings.enable_notifications {
                    self.notify_incoming(&threads);
                }
                let live_unread_batch: Vec<(String, Vec<ChatMessage>, HashSet<String>)> = if live {
                    threads
                        .iter()
                        .filter(|t| !t.id.is_empty() && t.id != "0" && !t.messages.is_empty())
                        .map(|t| {
                            let prev_ids: HashSet<String> = self
                                .threads
                                .iter()
                                .find(|e| e.id == t.id)
                                .into_iter()
                                .flat_map(|e| e.messages.iter())
                                .filter(|m| !m.id.trim().is_empty())
                                .map(|m| m.id.clone())
                                .collect();
                            (t.id.clone(), t.messages.clone(), prev_ids)
                        })
                        .collect()
                } else {
                    Vec::new()
                };
                let live_snapshot = if live {
                    self.selected_thread_id.clone().and_then(|active_tid| {
                        if !threads.iter().any(|t| t.id == active_tid) {
                            return None;
                        }
                        let existing = self.threads.iter().find(|t| t.id == active_tid)?;
                        let before = self.thread_window_message_keys(existing);
                        let prev_max_ts = before.iter().map(|(_, _, ts)| *ts).max().unwrap_or(0);
                        let before_keys: HashSet<String> =
                            before.into_iter().map(|(k, _, _)| k).collect();
                        Some((active_tid, before_keys, prev_max_ts))
                    })
                } else {
                    None
                };
                self.merge_thread_list(threads);
                if live && !live_unread_batch.is_empty() {
                    let fg = self.shell.is_foreground();
                    let active_tid = self.selected_thread_id.clone();
                    let can_read_fg = !self.app_locked
                        && self.social.workspace == social::Workspace::Chat
                        && fg;
                    let own_uin = self.user_uin.clone();
                    let mut seen_to_send = Vec::new();
                    for (tid, incoming_msgs, prev_known_ids) in live_unread_batch {
                        let is_active_fg = can_read_fg && active_tid.as_deref() == Some(tid.as_str());
                        if let Some(thread) = self.threads.iter_mut().find(|t| t.id == tid) {
                            let has_incoming = incoming_msgs.iter().any(|m| !m.is_outgoing);
                            if has_incoming {
                                if !thread.is_group {
                                    self.typing.remove(&tid);
                                } else if let Some((typing_uid, _)) = self.typing.get(&tid) {
                                    if incoming_msgs.iter().any(|m| {
                                        !m.is_outgoing
                                            && crate::chat::sidebar_sender_id(m).as_deref()
                                                == Some(typing_uid.as_str())
                                    }) {
                                        self.typing.remove(&tid);
                                    }
                                }
                            }
                            let _ = crate::winui::record_live_incoming_unread(
                                thread,
                                &incoming_msgs,
                                &prev_known_ids,
                                is_active_fg,
                                &own_uin,
                            );
                            if is_active_fg
                                && incoming_msgs
                                    .iter()
                                    .any(|m| !m.is_outgoing && !prev_known_ids.contains(&m.id))
                            {
                                seen_to_send.push(tid);
                            }
                        }
                    }
                    for tid in seen_to_send {
                        self.send_seen_for(&tid);
                    }
                    self.mark_sidebar_dirty();
                }
                self.check_pending_jump_after_history();
                self.flush_pending_toasts();
                if let Some((active_tid, before_keys, prev_max_ts)) = live_snapshot {
                    let fresh: Vec<(String, bool)> = self
                        .threads
                        .iter()
                        .find(|t| t.id == active_tid)
                        .map(|merged| {
                            self.thread_window_message_keys(merged)
                                .into_iter()
                                .filter(|(key, _, ts)| {
                                    !before_keys.contains(key)
                                        && (before_keys.is_empty() || *ts >= prev_max_ts)
                                })
                                .map(|(key, is_outgoing, _)| (key, is_outgoing))
                                .collect()
                        })
                        .unwrap_or_default();
                    let start = fresh.len().saturating_sub(4);
                    for (key, is_outgoing) in &fresh[start..] {
                        self.register_message_entrance(
                            key.clone(),
                            if *is_outgoing {
                                crate::winui::MessageEntranceKind::Outgoing
                            } else {
                                crate::winui::MessageEntranceKind::Incoming
                            },
                        );
                    }
                    if !fresh.is_empty() && self.transcript_pin_to_latest.get() {
                        self.scroll_to_latest = true;
                        self.scroll_to_latest_animated = true;
                        self.scroll_to_latest_sent_y = None;
                        self.scroll_to_latest_retries = 0;
                    }
                }
            }
            WorkerEvent::HistoryThreadsLoaded {
                account,
                epoch,
                mut threads,
                user_initiated,
                window_edge_ts,
            } => {
                if !self.is_logged_in
                    || self.user_uin.is_empty()
                    || account != self.user_uin
                    || epoch != self.active_account_epoch
                    || epoch != crate::account_manager::account_epoch()
                {
                    return;
                }
                let selected_before_len = self.selected_thread_id.as_deref().and_then(|tid| {
                    self.threads
                        .iter()
                        .find(|t| t.id == tid)
                        .map(|t| t.messages.len())
                });
                crate::chat::deduplicate_threads(&mut threads, None);
                for mut thread in threads {
                    if thread.id.is_empty() || thread.id == "0" {
                        continue;
                    }
                    if let Some(deletions) = self.synced_deletions.get(&thread.id) {
                        crate::chat::apply_message_deletions(&mut thread, deletions);
                    }
                    if let Some(existing) = self.threads.iter_mut().find(|t| t.id == thread.id) {
                        merge_thread_into(existing, thread, false);
                        if let Some(edge) = window_edge_ts {
                            crate::history_sync::trim_below_window(&mut existing.messages, edge);
                        }
                        if let Some(topics) = self.board_pins.get(&existing.id) {
                            crate::chat::apply_board_topics(&mut existing.messages, topics);
                        }
                    } else {
                        if let Some(topics) = self.board_pins.get(&thread.id) {
                            crate::chat::apply_board_topics(&mut thread.messages, topics);
                        }
                        self.threads.push(thread);
                    }
                }
                self.apply_thread_settings();
                crate::gui::winui_bridge::publish_known_threads(
                    &self.user_uin,
                    self.active_account_epoch,
                    &self.threads,
                );
                crate::gui::winui_bridge::publish_vanish_threads(
                    &self.user_uin,
                    self.active_account_epoch,
                    &self.threads,
                );
                self.ensure_selection();
                if user_initiated {
                    if let (Some(before_len), Some(tid)) =
                        (selected_before_len, self.selected_thread_id.as_deref())
                    {
                        let after_len = self
                            .threads
                            .iter()
                            .find(|t| t.id == tid)
                            .map_or(before_len, |t| t.messages.len());
                        if after_len > before_len {
                            self.message_window = self.message_window.max(
                                before_len
                                    .saturating_add(crate::winui::WINUI_MESSAGE_WINDOW_STEP),
                            );
                        }
                    }
                }
                self.check_pending_jump_after_history();
                self.schedule_assets();
                self.mark_sidebar_dirty();
            }
            WorkerEvent::LocalHistoryLoaded { request, thread } => {
                let tid = self.selected_thread_id.clone().unwrap_or_default();
                let current = request.is_current(
                    self.local_history_request.as_ref(),
                    &self.user_uin,
                    &tid,
                    self.active_account_epoch,
                );
                if !current {
                    return;
                }
                self.local_history_request = None;
                if let Some(mut history_thread) = thread {
                    if history_thread.id.is_empty() {
                        history_thread.id = tid.clone();
                    }
                    if let Some(deletions) = self.synced_deletions.get(&tid) {
                        crate::chat::apply_message_deletions(&mut history_thread, deletions);
                    }
                    if let Some(existing) = self.threads.iter_mut().find(|t| t.id == tid) {
                        merge_thread_into(existing, history_thread, false);
                        if let Some(topics) = self.board_pins.get(&tid) {
                            crate::chat::apply_board_topics(&mut existing.messages, topics);
                        }
                    } else {
                        if let Some(topics) = self.board_pins.get(&tid) {
                            crate::chat::apply_board_topics(&mut history_thread.messages, topics);
                        }
                        self.threads.push(history_thread);
                    }
                    if self.transcript_pin_to_latest.get() {
                        self.scroll_to_latest = true;
                        self.scroll_to_latest_animated = false;
                        self.scroll_to_latest_sent_y = None;
                        self.scroll_to_latest_retries = 0;
                    }
                    self.check_pending_jump_after_history();
                    self.schedule_assets();
                }
            }
            WorkerEvent::MessageSent {
                client_message_id,
                thread_id,
                text,
                msg_id,
            } => {
                self.handle_message_sent(&thread_id, text, client_message_id, msg_id, None);
                self.drafts.remove(&thread_id);
            }
            WorkerEvent::QuoteSent {
                client_message_id,
                thread_id,
                text,
                msg_id,
                quoted,
            } => {
                self.handle_message_sent(&thread_id, text, client_message_id, msg_id, Some(quoted));
                self.drafts.remove(&thread_id);
            }
            WorkerEvent::SendFailed {
                thread_id,
                text,
                error,
            } => {
                if !text.is_empty() {
                    if self.selected_thread_id.as_deref() == Some(thread_id.as_str()) {
                        if self.composer_text.trim().is_empty() {
                            self.composer_text = text;
                        }
                    } else {
                        self.drafts.entry(thread_id).or_insert(text);
                    }
                }
                self.status_msg = format!("Gửi tin nhắn thất bại: {error}");
                self.set_banner(
                    BannerKind::Error,
                    format!("Không thể gửi tin nhắn: {error}"),
                );
            }
            WorkerEvent::AttachmentUpload { batch_id, progress } => {
                if let Some(progress) = progress {
                    if let Some(upload) = self.attachment_uploads.get_mut(&batch_id) {
                        upload.progress = progress;
                    }
                } else {
                    self.attachment_uploads.remove(&batch_id);
                }
            }
            WorkerEvent::AttachmentSent { thread_id, message } => {
                let is_active = self.selected_thread_id.as_deref() == Some(thread_id.as_str());
                let before_keys = is_active.then(|| {
                    self.threads
                        .iter()
                        .find(|t| t.id == thread_id)
                        .map(|t| {
                            self.thread_window_message_keys(t)
                                .into_iter()
                                .map(|(k, _, _)| k)
                                .collect::<HashSet<String>>()
                        })
                        .unwrap_or_default()
                });
                if let Some(thread) = self.threads.iter_mut().find(|t| t.id == thread_id) {
                    crate::gui::winui_bridge::merge_sent(thread, message);
                    refresh_preview_from_last(thread);
                }
                if let Some(before) = before_keys {
                    self.register_new_outgoing_entrances(&thread_id, &before);
                    self.transcript_pin_to_latest.set(true);
                    self.scroll_to_latest = true;
                    self.scroll_to_latest_animated = true;
                    self.scroll_to_latest_sent_y = None;
                    self.scroll_to_latest_retries = 0;
                }
                self.status_msg = format!("Đã gửi đính kèm lúc {}", crate::ui::clock());
                self.schedule_assets();
            }
            WorkerEvent::StickerStoreLoaded(packs) => self.finish_sticker_store_loaded(packs),
            WorkerEvent::StickerPackItemsLoaded { cate_id, items } => {
                self.finish_sticker_pack_loaded(cate_id, items);
            }
            WorkerEvent::StickerSearchResults { keyword, items } => {
                self.finish_sticker_search(keyword, items);
            }
            WorkerEvent::ComposerStickerSuggestions {
                account,
                epoch,
                keyword,
                items,
            } => {
                if self.is_current_account(&account, epoch) && !self.account_switch_in_flight {
                    self.finish_sticker_suggestions(keyword, items);
                }
            }
            WorkerEvent::GifTrendingLoaded(items) => {
                self.finish_gif_trending_loaded(items);
            }
            WorkerEvent::GifSearchResults { keyword, items } => {
                self.finish_gif_search(keyword, items);
            }
            WorkerEvent::StickerSent {
                client_message_id,
                thread_id,
                msg_id,
                sticker_id,
                cate_id,
                sticker_type,
            } => {
                let is_active = self.selected_thread_id.as_deref() == Some(thread_id.as_str());
                let before_keys = is_active.then(|| {
                    self.threads
                        .iter()
                        .find(|t| t.id == thread_id)
                        .map(|t| {
                            self.thread_window_message_keys(t)
                                .into_iter()
                                .map(|(k, _, _)| k)
                                .collect::<HashSet<String>>()
                        })
                        .unwrap_or_default()
                });
                if let Some(thread) = self.threads.iter_mut().find(|t| t.id == thread_id) {
                    let final_id = if msg_id.is_empty() {
                        format!("out_{client_message_id}")
                    } else {
                        msg_id
                    };
                    let msg = ChatMessage {
                        id: final_id,
                        client_message_id,
                        sender: "Tôi".into(),
                        text: "[Nhãn dán]".into(),
                        time: crate::ui::clock(),
                        is_outgoing: true,
                        ts: (crate::login::unix_now() * 1000) as i64,
                        sticker_id: Some(sticker_id),
                        sticker_cate_id: Some(cate_id),
                        sticker_type: Some(sticker_type),
                        ..Default::default()
                    };
                    crate::gui::winui_bridge::merge_sent(thread, msg);
                    refresh_preview_from_last(thread);
                }
                if let Some(before) = before_keys {
                    self.register_new_outgoing_entrances(&thread_id, &before);
                    self.transcript_pin_to_latest.set(true);
                    self.scroll_to_latest = true;
                    self.scroll_to_latest_animated = true;
                    self.scroll_to_latest_sent_y = None;
                    self.scroll_to_latest_retries = 0;
                }
                self.status_msg = format!("Đã gửi nhãn dán lúc {}", crate::ui::clock());
                self.schedule_assets();
            }
            WorkerEvent::QuickMessagesLoaded(items) => self.finish_quick_messages_loaded(items),
            WorkerEvent::BankAccountsLoaded { accounts, banks } => {
                self.finish_bank_accounts_loaded(accounts, banks);
            }
            WorkerEvent::ComposerToolResult { kind, ok, message } => {
                self.finish_composer_tool_result(kind, ok, message);
            }
            WorkerEvent::ForwardFinished(name, error) => match error {
                Some(error) => {
                    self.set_banner(BannerKind::Error, format!("Không thể chuyển tiếp: {error}"))
                }
                None => self.set_banner(BannerKind::Success, format!("Đã chuyển tiếp đến {name}.")),
            },
            WorkerEvent::ImageReady { key, png } => {
                self.pending_images.remove(&key);
                if let Some(encoded) = png {
                    self.images.insert(key, encoded);
                } else {
                    self.failed_images.insert(key);
                }
                self.flush_pending_toasts();
            }
            WorkerEvent::CallVideoFrame { .. } => {}
            WorkerEvent::Disconnected => {
                if !self.worker_disconnected {
                    self.worker_disconnected = true;
                    self.status_msg = "Mất kết nối với tiến trình nền.".into();
                }
            }
            WorkerEvent::ImageFailed { key } => {
                self.pending_images.remove(&key);
                self.failed_images.insert(key);
                self.retry_media_window_photo_fallback();
                self.flush_pending_toasts();
            }
            WorkerEvent::BackupImageFetched { scope, key, png } => {
                if std::sync::Arc::ptr_eq(&scope, &crate::gui::winui_bridge::media_scope()) {
                    self.pending_images.remove(&key);
                    if let Some(encoded) = png {
                        self.images.insert(key, encoded);
                    } else {
                        self.failed_images.insert(key);
                    }
                }
            }
            WorkerEvent::VoiceStarted(handle) => {
                if !self.app_locked && self.media.voice_pending.as_deref() == Some(handle.msg_id())
                {
                    self.media.voice_pending = None;
                    self.media.voice = Some(handle);
                }
            }
            WorkerEvent::VoiceFailed(id, error) => {
                if self.media.voice_pending.as_deref() == Some(id.as_str()) {
                    self.media.voice_pending = None;
                    self.set_banner(BannerKind::Error, error);
                }
            }
            WorkerEvent::MediaSaved(url, result) => {
                if self.media.saving.remove(&url) && !self.app_locked {
                    match result {
                        Ok((name, dest_path)) => {
                            self.media.saved_files.insert(url, PathBuf::from(dest_path));
                            self.set_banner(BannerKind::Success, format!("Đã lưu {name}."))
                        }
                        Err(error) => self.set_banner(
                            BannerKind::Error,
                            format!("Không thể lưu tập tin: {error}"),
                        ),
                    }
                }
            }
            WorkerEvent::SessionExpired(reason) => {
                if self.account_switch_in_flight || !self.is_logged_in {
                    return;
                }
                self.reset_for_login();
                self.set_banner(BannerKind::Warning, reason);
            }
            WorkerEvent::SessionUnreachable(reason) => {
                self.connection_warning = Some(reason);
            }
            WorkerEvent::LoggedOut => {
                self.reset_after_logout();
                self.set_banner(BannerKind::Info, "Bạn đã đăng xuất.");
            }
            WorkerEvent::StatusUpdate(text) => {
                self.status_msg = text;
            }
            WorkerEvent::Typing(events) => {
                let now = Instant::now();
                let until = now + Duration::from_secs(6);
                for ev in events {
                    if ev.uid == self.user_uin {
                        continue;
                    }
                    if ev.is_typing {
                        self.typing.insert(ev.thread_id, (ev.uid, until));
                    } else if self
                        .typing
                        .get(&ev.thread_id)
                        .is_some_and(|(uid, _)| uid == &ev.uid)
                    {
                        self.typing.remove(&ev.thread_id);
                    }
                }
            }
            WorkerEvent::RefreshFinished {
                threads,
                messages,
                errors,
                manual,
            } => {
                if threads > 0 || manual {
                    self.hydrated_threads.clear();
                }
                self.status_msg = format!("Đã làm mới: {threads} hội thoại, {messages} tin nhắn");
                if errors.is_empty() {
                    self.connection_warning = None;
                }
                if manual {
                    if let Some(first) = errors.first() {
                        self.set_banner(BannerKind::Warning, first.clone());
                    } else {
                        self.set_banner(BannerKind::Success, "Đã làm mới hội thoại.");
                    }
                }
            }
            WorkerEvent::UpdateCheckFinished { result, silent } => {
                self.update_checking = false;
                match result {
                    Ok(info) => {
                        if info.has_update {
                            self.update_status = format!(
                                "Có bản cập nhật mới: {} (hiện tại {})",
                                info.latest_version, info.current_version
                            );
                            if !silent {
                                self.set_banner(
                                    BannerKind::Info,
                                    format!("Có bản cập nhật {}", info.latest_version),
                                );
                            }
                            if !silent
                                || self.settings.skipped_update_version != info.latest_version
                            {
                                self.viewers.update_modal = Some(info.clone());
                            }
                            self.update_info = Some(info);
                        } else {
                            self.update_status = format!(
                                "Bạn đang dùng phiên bản mới nhất ({}).",
                                info.current_version
                            );
                            self.update_info = None;
                            if !silent {
                                self.set_banner(BannerKind::Success, "Không có bản cập nhật mới.");
                            }
                        }
                    }
                    Err(err) => {
                        self.update_status = format!("Không thể kiểm tra cập nhật: {err}");
                        if !silent {
                            self.set_banner(BannerKind::Error, self.update_status.clone());
                        }
                    }
                }
            }
            WorkerEvent::UpdateDownloadStatus {
                downloading,
                message,
            } => {
                self.update_downloading = downloading;
                self.update_status = message.clone();
                if !message.is_empty() {
                    self.set_banner(BannerKind::Info, message);
                }
            }
            WorkerEvent::UpdateDownloadProgress { downloaded, total } => {
                self.update_progress = if total > 0 {
                    downloaded.min(total) as f64 / total as f64
                } else {
                    0.0
                };
            }
            WorkerEvent::UpdateAppliedAndRestarting(message) => {
                self.update_status = message.clone();
                self.set_banner(BannerKind::Success, message);
            }
            WorkerEvent::ReactionFinished {
                uin,
                epoch,
                thread_id,
                msg_id,
                ts,
                result,
            } => {
                if !self.app_locked
                    && !self.account_switch_in_flight
                    && self.is_current_account(&uin, epoch)
                {
                    let is_selected = self.selected_thread_id.as_deref() == Some(&thread_id);
                    match result {
                        Ok(reaction) if crate::chat::is_clear_reaction(&reaction) => {
                            let mut target_client_id = String::new();
                            let mut latest_ts_ms = 0_i64;
                            if let Some(t) = self.threads.iter().find(|t| t.id == thread_id) {
                                if let Some(m) = t.messages.iter().find(|m| {
                                    (!msg_id.is_empty() && m.id == msg_id)
                                        || (ts > 0 && m.ts == ts)
                                }) {
                                    target_client_id = m.client_message_id.clone();
                                    latest_ts_ms = self.reaction_inbox.latest_event_ts_ms(m);
                                }
                            }
                            let now_ms = std::time::SystemTime::now()
                                .duration_since(std::time::UNIX_EPOCH)
                                .map(|d| d.as_millis() as i64)
                                .unwrap_or(0);
                            let clear_ts = now_ms.max(latest_ts_ms.saturating_add(1));
                            let mut clear_evs = vec![crate::reactions::ReactionEvent {
                                message_id: msg_id.clone(),
                                client_message_id: target_client_id.clone(),
                                thread_id: thread_id.clone(),
                                sender_id: "0".into(),
                                r_type: -1,
                                ts: clear_ts,
                                ..Default::default()
                            }];
                            if !self.user_uin.is_empty() && self.user_uin != "0" {
                                clear_evs.push(crate::reactions::ReactionEvent {
                                    message_id: msg_id.clone(),
                                    client_message_id: target_client_id,
                                    thread_id: thread_id.clone(),
                                    sender_id: self.user_uin.clone(),
                                    r_type: -1,
                                    ts: clear_ts,
                                    ..Default::default()
                                });
                            }
                            self.reaction_inbox.record_new(&clear_evs);
                            let mut changed = false;
                            if let Some(t) = self.threads.iter_mut().find(|t| t.id == thread_id) {
                                changed |= self.reaction_inbox.apply_to(&mut t.messages);
                                for m in t.messages.iter_mut() {
                                    if (!msg_id.is_empty() && m.id == msg_id)
                                        || (ts > 0 && m.ts == ts)
                                    {
                                        for ev in &clear_evs {
                                            changed |= m.apply_reaction(ev);
                                        }
                                    }
                                }
                            }
                            self.own_reaction_overrides.remove(&(thread_id, msg_id));
                            if changed
                                && !self.account_switch_in_flight
                                && crate::account_manager::is_safe_uin(&self.user_uin)
                            {
                                let _ = Self::send_worker(WorkerCmd::PersistThreads {
                                    uin: self.user_uin.clone(),
                                    epoch: self.active_account_epoch,
                                    threads: self.threads.clone(),
                                });
                            }
                            if is_selected {
                                self.status_msg = "Đã bỏ cảm xúc".into();
                            }
                        }
                        Ok(_) => {
                            if is_selected {
                                self.status_msg = "Đã thả cảm xúc".into();
                            }
                        }
                        Err(error) => {
                            self.own_reaction_overrides.remove(&(thread_id, msg_id));
                            if is_selected {
                                self.set_banner(
                                    BannerKind::Error,
                                    format!("Thả cảm xúc thất bại: {error}"),
                                );
                            }
                        }
                    }
                }
            }
            WorkerEvent::ReactionEvents(events) => {
                let accepted = self.reaction_inbox.record_new(&events);
                if accepted.is_empty() {
                    return;
                }
                for thread in &mut self.threads {
                    self.reaction_inbox.apply_to(&mut thread.messages);
                }
                let user_uin = &self.user_uin;
                let inbox = &self.reaction_inbox;
                let threads = &self.threads;
                self.own_reaction_overrides
                    .retain(|(thread_id, msg_id), &mut (_, saved_count)| {
                        let Some(msg) = threads
                            .iter()
                            .find(|t| t.id == *thread_id)
                            .and_then(|t| t.messages.iter().find(|m| m.id == *msg_id))
                        else {
                            return false;
                        };
                        inbox.own_event_count(msg, user_uin) <= saved_count
                    });
                self.schedule_assets();
            }
            WorkerEvent::MessageDeleted {
                thread_id,
                msg_id,
                ts,
            } => {
                self.apply_message_removal(&thread_id, &msg_id, ts);
            }
            WorkerEvent::MessageDeletionsSynced { account, epoch, deletions } => {
                if !self.is_current_account(&account, epoch) || self.account_switch_in_flight {
                    return;
                }
                for deletion in deletions {
                    let known = self.synced_deletions.entry(deletion.thread_id.clone()).or_default();
                    if !known.contains(&deletion) {
                        known.push(deletion);
                    }
                }
                for thread in &mut self.threads {
                    if let Some(deletions) = self.synced_deletions.get(&thread.id) {
                        crate::chat::apply_message_deletions(thread, deletions);
                    }
                }
            }
            WorkerEvent::MessageRecalled {
                thread_id,
                msg_id,
                ts,
            } => {
                if let Some(thread) = self.threads.iter_mut().find(|t| t.id == thread_id) {
                    if let Some(msg) = thread
                        .messages
                        .iter_mut()
                        .find(|m| (!msg_id.is_empty() && m.id == msg_id) || (ts != 0 && m.ts == ts))
                    {
                        crate::chat::apply_recall_merge(msg, "[Tin nhắn đã thu hồi]");
                        msg.reactions.clear();
                        msg.reaction_summaries.clear();
                        refresh_preview_from_last(thread);
                    }
                }
            }
            WorkerEvent::ThreadRenamed {
                uin,
                epoch,
                thread_id,
                new_name,
                removed,
                error,
            } => {
                if !self.is_current_account(&uin, epoch) || self.account_switch_in_flight {
                    return;
                }
                if let Some(err) = error {
                    self.set_banner(BannerKind::Error, err);
                } else if removed {
                    let _ = WinUiApp::send_worker(WorkerCmd::RefreshThreads);
                    self.set_banner(
                        BannerKind::Success,
                        "Đã xóa tên gợi nhớ và đồng bộ với Zalo.",
                    );
                } else {
                    if let Some(thread) = self.threads.iter_mut().find(|t| t.id == thread_id) {
                        thread.name = new_name;
                        thread.presentation.contact_name = true;
                    }
                    self.mark_sidebar_dirty();
                    self.set_banner(BannerKind::Success, "Đã đồng bộ tên lên Zalo.");
                }
            }
            WorkerEvent::MessagePinResult {
                account,
                epoch,
                thread_id,
                msg_id,
                pin,
                topic_id,
                error,
            } => {
                if !self.is_current_account(&account, epoch) || self.account_switch_in_flight {
                    return;
                }
                self.pending_message_pins
                    .remove(&(thread_id.clone(), msg_id.clone()));
                if let Some(err) = error {
                    let action = if pin { "ghim" } else { "bỏ ghim" };
                    self.set_banner(
                        BannerKind::Error,
                        format!("Không {action} được tin nhắn: {err}"),
                    );
                } else {
                    if let Some(message) = self
                        .threads
                        .iter_mut()
                        .find(|thread| thread.id == thread_id)
                        .and_then(|thread| {
                            thread
                                .messages
                                .iter_mut()
                                .find(|message| message.id == msg_id)
                        })
                    {
                        if let Some(topics) = self.board_pins.get_mut(&thread_id) {
                            topics.retain(|topic| {
                                topic.id != message.board_topic_id && topic.id != topic_id
                            });
                            if pin && !topic_id.is_empty() {
                                topics.push(crate::chat::BoardTopic {
                                    id: topic_id.clone(),
                                    server_message_id: Some(message.id.clone()),
                                    title: message.text.clone(),
                                    ..Default::default()
                                });
                            }
                        }
                        message.is_pinned = pin;
                        message.board_topic_id = if pin { topic_id } else { String::new() };
                    }
                    let status = if pin {
                        "Đã ghim tin nhắn."
                    } else {
                        "Đã bỏ ghim tin nhắn."
                    };
                    self.set_banner(BannerKind::Success, status);
                }
            }
            WorkerEvent::MessageEdited {
                thread_id,
                old_msg_id,
                new_text,
                new_msg_id,
                new_ts,
            } => {
                let mut saved_old: Option<(String, String)> = None;
                if let Some(thread) = self.threads.iter_mut().find(|t| t.id == thread_id) {
                    if let Some(msg) = thread
                        .messages
                        .iter_mut()
                        .find(|m| m.id == old_msg_id || (new_ts != 0 && m.ts == new_ts))
                    {
                        if !msg.text.is_empty() && msg.text != new_text {
                            saved_old = Some((
                                if new_msg_id.is_empty() {
                                    old_msg_id.clone()
                                } else {
                                    new_msg_id.clone()
                                },
                                msg.text.clone(),
                            ));
                        }
                        if !new_msg_id.is_empty() {
                            msg.id = new_msg_id;
                        }
                        msg.text = new_text;
                        if new_ts != 0 {
                            msg.ts = new_ts;
                        }
                        msg.edited = true;
                    }
                    refresh_preview_from_last(thread);
                }
                if let Some((record_msg_id, old_text)) = saved_old {
                    let uin = self.user_uin.clone();
                    let tid = thread_id.clone();
                    let ts_ms = if new_ts > 0 {
                        new_ts
                    } else {
                        now_unix().saturating_mul(1000)
                    };
                    let _ = std::thread::Builder::new()
                        .name("winui-edit-history".into())
                        .spawn(move || {
                            crate::gui::winui_bridge::save_message_edit_record(
                                &uin,
                                &record_msg_id,
                                &tid,
                                &old_text,
                                ts_ms,
                            );
                        });
                }
            }
            WorkerEvent::VanishExpired {
                thread_id,
                expired_ids,
            } => {
                if expired_ids.is_empty() {
                    return;
                }
                if let Some(thread) = self.threads.iter_mut().find(|t| t.id == thread_id) {
                    thread.messages.retain(|msg| !expired_ids.contains(&msg.id));
                }
            }
            WorkerEvent::MuteSnapshot {
                account,
                epoch,
                mute_map,
            } => {
                if self.is_logged_in
                    && (account == self.user_uin || account.is_empty())
                    && (epoch == self.active_account_epoch || epoch == 0)
                {
                    self.settings.muted_threads = mute_map;
                    let now = now_unix();
                    for thread in &mut self.threads {
                        crate::unread::apply_muted_settings_to_thread(
                            &self.settings.muted_threads,
                            thread,
                            now,
                        );
                    }
                    self.save_settings();
                }
            }
            WorkerEvent::PinnedSnapshot {
                account,
                epoch,
                pinned_ids,
            } => {
                if self.is_logged_in
                    && (account == self.user_uin || account.is_empty())
                    && (epoch == self.active_account_epoch || epoch == 0)
                {
                    self.settings.pinned_threads = pinned_ids;
                    let pinned = self.settings.pinned_threads.clone();
                    crate::chat::apply_pinned_threads(&mut self.threads, &pinned);
                    self.save_settings();
                }
            }
            WorkerEvent::ConversationLabelsSynced {
                account,
                epoch,
                snapshot,
            } => {
                if self.is_logged_in
                    && (account == self.user_uin || account.is_empty())
                    && (epoch == self.active_account_epoch || epoch == 0)
                {
                    let valid_ids: HashSet<i64> =
                        snapshot.labels.iter().map(|lbl| lbl.id).collect();
                    self.selected_label_ids.retain(|id| valid_ids.contains(id));
                    self.conversation_labels = snapshot.labels;
                    self.mark_sidebar_dirty();
                }
            }
            WorkerEvent::ConversationLabelUpdateFailed {
                account,
                epoch,
                error,
            } => {
                if self.is_logged_in
                    && (account == self.user_uin || account.is_empty())
                    && (epoch == self.active_account_epoch || epoch == 0)
                {
                    self.set_banner(
                        BannerKind::Error,
                        format!("Không thể đồng bộ phân loại: {error}"),
                    );
                }
            }
            WorkerEvent::AttachmentsPrepared { files, truncated } => {
                if self.is_logged_in && !self.app_locked && self.selected_thread().is_some() {
                    self.queue_attachments(files, truncated);
                }
            }
            WorkerEvent::HistoryLoadFinished {
                thread_id,
                account_uin,
                completed,
            } => {
                if !account_uin.is_empty() && account_uin != self.user_uin {
                    return;
                }
                self.hydrating.remove(&thread_id);
                self.loading_older.remove(&thread_id);
                if completed {
                    self.hydrated_threads.insert(thread_id);
                    self.schedule_assets();
                }
            }
            WorkerEvent::HistoryReachedStart {
                thread_id,
                account_uin,
            } => {
                if !account_uin.is_empty() && account_uin != self.user_uin {
                    return;
                }
                self.history_start_reached.insert(thread_id);
            }
            WorkerEvent::ProxyUpdated(result) => match result {
                Ok(Some(url)) => {
                    self.status_msg = format!("Đang sử dụng proxy: {url}");
                    self.set_banner(BannerKind::Success, "Đã cập nhật cấu hình proxy.");
                }
                Ok(None) => {
                    self.status_msg = "Đã tắt proxy.".into();
                    self.set_banner(BannerKind::Success, "Đã tắt proxy.");
                }
                Err(err) => {
                    self.set_banner(BannerKind::Error, format!("Lỗi proxy: {err}"));
                }
            },
            WorkerEvent::AccountSwitched {
                uin,
                epoch,
                name,
                avatar,
                threads,
            } => {
                self.account_switch_in_flight = false;
                if epoch != crate::account_manager::account_epoch() || uin.is_empty() {
                    return;
                }
                let previous_uin = self.user_uin.clone();
                self.reset_workspace_state();
                self.is_logged_in = true;
                self.settings_open = false;
                self.login_in_progress = false;
                self.password_input.clear();
                self.phone_input.clear();
                self.qr_png = None;
                self.qr_expires_at = None;
                self.user_uin = uin.clone();
                self.user_name = name;
                self.user_avatar = avatar.filter(|value| !value.trim().is_empty());
                self.active_account_epoch = epoch;
                crate::gui::winui_bridge::reset_media_scope(&uin);
                self.settings
                    .switch_account_preferences(Some(&previous_uin), &uin, now_unix());
                self.save_settings();
                self.reload_saved_accounts();
                self.merge_thread_list(threads);
                crate::gui::winui_bridge::publish_known_threads(
                    &self.user_uin,
                    self.active_account_epoch,
                    &self.threads,
                );
                crate::gui::winui_bridge::publish_vanish_threads(
                    &self.user_uin,
                    self.active_account_epoch,
                    &self.threads,
                );
                let _ = WinUiApp::send_worker(WorkerCmd::RefreshThreads);
                self.set_banner(
                    BannerKind::Success,
                    format!("Đã chuyển sang tài khoản {}.", self.user_name),
                );
            }
            WorkerEvent::AccountSwitchFailed(err) => {
                self.account_switch_in_flight = false;
                self.set_banner(BannerKind::Error, err);
                if !self.is_logged_in {
                    self.qr_state = QrState::Failed;
                    self.qr_status = "Tạo mã QR mới hoặc chọn cách đăng nhập khác.".into();
                }
            }
            WorkerEvent::ScriptToast(message) => {
                self.set_banner(BannerKind::Info, message);
            }
            WorkerEvent::SettingsSaveFailed => {
                self.status_msg = "Không thể lưu cài đặt.".into();
            }
            WorkerEvent::SettingsFlushed => self.mark_settings_flushed(),
            WorkerEvent::SystemWakeDetected => {
                if self.app_lock_config.lock_on_sleep {
                    self.lock_now();
                }
            }
            WorkerEvent::ForgotLockSignedOut => {
                self.reset_workspace_state();
                self.finish_lock_reset();
            }
            WorkerEvent::LocalDataWiped => {
                self.reset_workspace_state();
                self.set_banner(BannerKind::Success, "Đã xóa dữ liệu cục bộ.");
                let _ = Self::send_worker(WorkerCmd::RefreshThreads);
            }
            WorkerEvent::CallStateChanged(state) => self.set_call_state(&state),
            WorkerEvent::PhoneLookupFinished(uin, epoch, result) => {
                if self.is_current_account(&uin, epoch) && !self.account_switch_in_flight {
                    self.finish_phone_lookup(result);
                }
            }
            WorkerEvent::FriendRequestFinished {
                uin,
                epoch,
                user_id,
                result,
                feedback,
            } => {
                if self.is_current_account(&uin, epoch) && !self.account_switch_in_flight {
                    self.finish_contact_action(&user_id, result, feedback);
                }
            }
            WorkerEvent::GroupMembersLoaded(uin, epoch, group_id, members) => {
                if self.is_current_account(&uin, epoch) && !self.account_switch_in_flight {
                    self.fetching_group_members.remove(&group_id);
                    let avatar_requests: Vec<(String, String)> = members
                        .iter()
                        .filter_map(|m| {
                            let url = m.avatar.as_deref()?;
                            let key = crate::gui::avatar_cache_key(url)?;
                            Some((key, url.to_string()))
                        })
                        .collect();
                    for (key, url) in avatar_requests {
                        self.request_image(key, url);
                    }
                    if let Some(t) = self.threads.iter_mut().find(|th| th.id == group_id) {
                        let name_by_id: HashMap<&str, &str> = members
                            .iter()
                            .filter(|m| crate::gui::winui_bridge::is_displayable_sender(&m.name))
                            .map(|m| (m.id.as_str(), m.name.trim()))
                            .collect();
                        if !name_by_id.is_empty() {
                            for msg in &mut t.messages {
                                if crate::gui::winui_bridge::is_displayable_sender(&msg.sender) {
                                    continue;
                                }
                                let uid_opt = crate::chat::sidebar_sender_id(msg).or_else(|| {
                                    let s = msg.sender.trim();
                                    (!s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
                                        .then(|| s.to_string())
                                });
                                if let Some(uid) = uid_opt {
                                    if let Some(&real_name) = name_by_id.get(uid.as_str()) {
                                        msg.sender = real_name.to_string();
                                    }
                                }
                            }
                        }
                        t.presentation.members = members.clone();
                        t.presentation.member_count = Some(members.len() as u64);
                    }
                    self.set_call_group_members(&group_id, members);
                    self.mark_sidebar_dirty();
                }
            }
            WorkerEvent::BoardPinsUpdated {
                account,
                epoch,
                thread_id,
                result,
                user_initiated,
            } => {
                if !self.is_current_account(&account, epoch) || self.account_switch_in_flight {
                    return;
                }
                let show_feedback = user_initiated
                    && self.selected_thread_id.as_deref() == Some(thread_id.as_str());
                match result {
                    Ok(topics) => {
                        if let Some(thread) = self.threads.iter_mut().find(|t| t.id == thread_id) {
                            crate::chat::apply_board_topics(&mut thread.messages, &topics);
                        }
                        self.board_pins.insert(thread_id, topics);
                        if show_feedback {
                            self.set_banner(BannerKind::Success, "Đã đồng bộ tin nhắn ghim.");
                        }
                    }
                    Err(err) if show_feedback => self.set_banner(
                        BannerKind::Error,
                        format!("Không đồng bộ được tin nhắn ghim: {err}"),
                    ),
                    Err(_) => {}
                }
            }
            WorkerEvent::IncomingCall(incoming) => self.incoming_call(incoming),
            WorkerEvent::CallRejected(code, reason) => self.call_rejected(code, reason),
            WorkerEvent::PhoneSyncProgress {
                uin,
                progress,
                status,
            } => self.handle_phone_sync_progress(uin, progress, status),
            WorkerEvent::PhoneSyncFinished(finished) => self.handle_phone_sync_finished(finished),
            WorkerEvent::SyncFinished {
                added,
                errors,
                cancelled,
            } => self.handle_group_sync_finished(added, errors, cancelled),
            WorkerEvent::BackupFileSelected { operation, path } => {
                self.handle_backup_file_selected(operation, path)
            }
            WorkerEvent::BackupKeyRecovered { operation, result } => {
                self.handle_backup_key_recovered(operation, result)
            }
            WorkerEvent::BackupProgress { operation, phase } => {
                self.handle_backup_progress(operation, phase)
            }
            WorkerEvent::BackupImportFinished { operation, result } => {
                self.handle_backup_import_finished(operation, result)
            }
            WorkerEvent::SeenEventsReceived(events) => {
                for ev in events {
                    if let Some(t) = self.threads.iter_mut().find(|t| {
                        t.id == ev.thread_id
                            || (t.is_group
                                && crate::chat::canonical_group_id(&t.id) == ev.thread_id)
                    }) {
                        let seen_ms = if ev.seen_ts >= 1_000_000_000_000 {
                            ev.seen_ts
                        } else {
                            ev.seen_ts.saturating_mul(1000)
                        };
                        for m in t.messages.iter_mut().filter(|m| m.is_outgoing) {
                            if ev.seen_ts == 0 || m.ts <= seen_ms.saturating_add(5000) {
                                m.delivery = crate::message_model::DeliveryState::Read;
                            }
                        }
                    }
                }
            }
            WorkerEvent::ReadPointsSynced {
                account,
                epoch,
                points,
            } => {
                if self.is_current_account(&account, epoch) {
                    for pt in points {
                        if let Some(t) = self.threads.iter_mut().find(|t| t.id == pt.thread_id) {
                            t.unread.unread_ids.clear();
                            t.unread.mention_ids.clear();
                            t.unread.marked_unread = false;
                        }
                    }
                }
            }
            WorkerEvent::MuteEventsReceived {
                account,
                epoch,
                events,
            } => {
                if self.is_current_account(&account, epoch) {
                    let now = now_unix();
                    for ev in events {
                        if ev.muted {
                            crate::unread::set_muted_thread(
                                &mut self.settings.muted_threads,
                                &ev.thread_id,
                                ev.is_group,
                                ev.settings_until.unwrap_or(-1),
                            );
                        } else {
                            crate::unread::clear_muted_thread(
                                &mut self.settings.muted_threads,
                                &ev.thread_id,
                                ev.is_group,
                            );
                        }
                        if let Some(t) = self.threads.iter_mut().find(|t| t.id == ev.thread_id) {
                            crate::unread::apply_muted_settings_to_thread(
                                &self.settings.muted_threads,
                                t,
                                now,
                            );
                        }
                    }
                    self.save_settings();
                }
            }
            WorkerEvent::BackgroundAccountActivity(activity) => {
                if activity.incoming > 0 && activity.uin != self.user_uin {
                    let entry = self
                        .background_unread
                        .entry(activity.uin.clone())
                        .or_insert(0);
                    *entry = entry.saturating_add(activity.incoming);
                    if self.settings.enable_notifications {
                        let _ = self.shell.notify(
                            &format!("Zaslop ({})", activity.account_name),
                            &format!("Có {} tin nhắn mới.", activity.incoming),
                        );
                    }
                }
            }
            WorkerEvent::HistoryStatusUpdate { text, account_uin } => {
                if account_uin.is_empty() || account_uin == self.user_uin {
                    self.status_msg = text.clone();
                    if self.is_logged_in && !self.app_locked {
                        if text.starts_with("⚠️") {
                            self.set_banner(BannerKind::Warning, text);
                        } else if text.starts_with("ℹ️")
                            || text.starts_with("⏳ Vẫn còn tin nhắn cũ hơn")
                        {
                            self.set_banner(BannerKind::Info, text);
                        }
                    }
                }
            }
            WorkerEvent::VoicePlaybackFallback { msg_id: _, notice } => {
                self.set_banner(BannerKind::Warning, notice);
            }
            WorkerEvent::StickerSuggestKeywordsLoaded(_) => {}
            WorkerEvent::FriendStatusChecked {
                uin,
                epoch,
                user_id,
                status,
                online,
                is_oa,
            } => {
                if self.is_current_account(&uin, epoch) {
                    let is_friend = matches!(status, crate::chat::FriendshipStatus::Friend);
                    if let Some(t) = self.threads.iter_mut().find(|t| t.id == user_id) {
                        t.presentation.is_friend = Some(is_friend);
                        if is_oa {
                            t.presentation.is_oa = Some(true);
                        }
                    }
                    self.sidebar_org
                        .friend_status_cache
                        .insert(user_id, (status, online, is_oa));
                }
            }
            WorkerEvent::ArchivedChatStatusSynced {
                uin,
                activation_gen,
                enabled,
            } => {
                if self.is_current_account(&uin, activation_gen) {
                    if let crate::chat::SplitPriorityUpdateEffect::Apply(next) =
                        self.sidebar_org.split_priority_state.on_synced(enabled)
                    {
                        self.settings.split_priority_inbox = next;
                        self.save_settings();
                    }
                }
            }
            WorkerEvent::ArchivedChatStatusUpdated {
                uin,
                activation_gen,
                enabled,
                previous,
                op_seq,
                error,
            } => {
                if self.is_current_account(&uin, activation_gen) {
                    if let crate::chat::SplitPriorityUpdateEffect::Apply(next) = self
                        .sidebar_org
                        .split_priority_state
                        .on_update_result(op_seq, enabled, previous, error.is_none())
                    {
                        self.settings.split_priority_inbox = next;
                        if !next && self.thread_filter == ThreadFilter::Other {
                            self.thread_filter = ThreadFilter::All;
                        }
                        self.save_settings();
                    }
                    if let Some(err) = error {
                        self.set_banner(
                            BannerKind::Error,
                            format!("Không thể đổi phân mục Ưu tiên / Khác: {err}"),
                        );
                    }
                }
            }
            WorkerEvent::ArchivedChatListSynced {
                uin,
                activation_gen,
                items,
                version,
            } => {
                if self.is_current_account(&uin, activation_gen) {
                    self.sidebar_org
                        .archived_state
                        .apply_synced_list(items, version);
                }
            }
            WorkerEvent::ArchivedThreadUpdated {
                uin,
                activation_gen,
                thread_id,
                is_group,
                archived,
                previous_archived,
                op_seq,
                version,
                synced_snapshot,
                error,
            } => {
                if self.is_current_account(&uin, activation_gen) {
                    self.sidebar_org.archived_state.apply_thread_updated(
                        &thread_id,
                        is_group,
                        archived,
                        previous_archived,
                        op_seq,
                        version,
                        synced_snapshot,
                        error.is_none(),
                    );
                    if let Some(err) = error {
                        self.set_banner(
                            BannerKind::Error,
                            format!("Không thể chuyển mục hội thoại: {err}"),
                        );
                    }
                }
            }
            WorkerEvent::VanishSettingChanged {
                thread_id,
                duration_sec,
                started_at_sec,
            } => {
                if let Some(t) = self.threads.iter_mut().find(|t| t.id == thread_id) {
                    t.vanish = if duration_sec > 0 {
                        Some(crate::chat::VanishSetting {
                            duration_sec,
                            started_at_sec,
                        })
                    } else {
                        None
                    };
                }
                crate::gui::winui_bridge::publish_vanish_threads(
                    &self.user_uin,
                    self.active_account_epoch,
                    &self.threads,
                );
                if duration_sec > 0 {
                    self.set_banner(BannerKind::Success, "Đã bật tin nhắn tự xóa.");
                } else {
                    self.set_banner(BannerKind::Info, "Đã tắt tin nhắn tự xóa.");
                }
            }
            WorkerEvent::GroupLeft {
                uin,
                activation_gen,
                group_id,
                success,
                error,
            } => {
                if self.is_current_account(&uin, activation_gen) {
                    if success {
                        self.threads.retain(|t| t.id != group_id);
                        if self.selected_thread_id.as_deref() == Some(group_id.as_str()) {
                            self.selected_thread_id = None;
                            self.composer_text.clear();
                        }
                        self.ensure_selection();
                        self.set_banner(BannerKind::Success, "Đã rời nhóm.");
                    } else {
                        let msg = error.unwrap_or_else(|| "Không thể rời nhóm.".into());
                        self.set_banner(BannerKind::Error, msg);
                    }
                }
            }
            WorkerEvent::ReminderDue(items) => {
                if let Some(first) = items.first() {
                    let preview = truncate_chars(&first.text_preview, 80);
                    self.set_banner(
                        BannerKind::Info,
                        format!("Nhắc hẹn: {preview}"),
                    );
                    if self.settings.enable_notifications {
                        let _ = self.shell.notify("Nhắc hẹn Zaslop", &preview);
                    }
                }
                self.viewers.due_reminders.extend(items);
            }
            WorkerEvent::ReminderListUpdated => {
                if self.social.workspace == social::Workspace::ChatTools {
                    self.refresh_chat_tools();
                }
                let uin = self.user_uin.clone();
                if crate::account_manager::is_safe_uin(&uin) {
                    self.viewers.reminders_list =
                        crate::gui::winui_bridge::load_account_reminders(&uin);
                }
            }
            WorkerEvent::PollDetailLoaded { poll_id, result } => {
                let st = self.rich.polls.entry(poll_id).or_default();
                st.loading = false;
                match result {
                    Ok(detail) => {
                        st.detail = Some(detail);
                        st.error = None;
                    }
                    Err(err) => {
                        st.error = Some(err);
                    }
                }
            }
            WorkerEvent::PollVoted { poll_id, result } => {
                let st = self.rich.polls.entry(poll_id).or_default();
                st.voting = false;
                match result {
                    Ok(options) => {
                        if let Some(detail) = st.detail.as_mut() {
                            detail.apply_vote_reply(options);
                        }
                        st.draft = None;
                        st.error = None;
                        self.set_banner(BannerKind::Success, "Đã ghi nhận bình chọn.");
                    }
                    Err(err) => {
                        st.error = Some(err.clone());
                        self.set_banner(BannerKind::Error, format!("Lỗi bình chọn: {err}"));
                    }
                }
            }
            WorkerEvent::ZInstantCardLoaded { msg_id, card } => {
                self.rich.oa_card_pending.remove(&msg_id);
                self.rich.oa_cards.insert(msg_id, card);
            }
            WorkerEvent::MapImageReady { key, png } => {
                self.viewers.map_pending.remove(&key);
                if let Some(img) = png {
                    self.viewers.map_images.insert(key, img);
                } else {
                    self.viewers.map_failed.insert(key);
                }
            }
            WorkerEvent::MapImageFailed { key, .. } => {
                self.viewers.map_pending.remove(&key);
                self.viewers.map_failed.insert(key);
            }
            WorkerEvent::MessageTranslated {
                msg_id,
                text,
                generation,
                ..
            } => {
                if generation == self.rich.translation_gen {
                    self.rich.translating.remove(&msg_id);
                    self.rich.translations.insert(msg_id, text);
                }
            }
            WorkerEvent::PrintImageReady {
                request_id,
                printers,
                image_bytes,
                image_dims,
                preview_png,
            } => {
                if let Some(st) = self.viewers.print_modal.as_mut() {
                    if st.request_id == request_id {
                        st.loading = false;
                        st.printers = printers;
                        st.image_bytes = Some(image_bytes);
                        st.image_dims = image_dims;
                        st.preview_png = preview_png;
                        st.error = None;
                    }
                }
            }
            WorkerEvent::PrintImageFailed {
                request_id,
                printers,
                error,
            } => {
                if let Some(st) = self.viewers.print_modal.as_mut() {
                    if st.request_id == request_id {
                        st.loading = false;
                        st.printers = printers;
                        st.error = Some(error);
                    }
                }
            }
            WorkerEvent::ImagePrintFinished { request_id, result } => {
                if let Some(st) = self.viewers.print_modal.as_mut() {
                    if st.request_id == request_id {
                        st.printing = false;
                    }
                }
                match result {
                    Ok(msg) => {
                        self.viewers.print_modal = None;
                        self.set_banner(BannerKind::Success, msg);
                    }
                    Err(err) => {
                        self.set_banner(BannerKind::Error, format!("In ảnh thất bại: {err}"));
                    }
                }
            }
            WorkerEvent::PrintPageExported { result, .. } => match result {
                Ok((file_name, _)) => {
                    self.set_banner(
                        BannerKind::Success,
                        format!("Đã xuất trang in: {file_name}"),
                    );
                }
                Err(err) => {
                    self.set_banner(BannerKind::Error, format!("Xuất PNG thất bại: {err}"));
                }
            },
            WorkerEvent::AlbumSaved { album_key, result } => {
                self.rich.album_saving.remove(&album_key);
                match result {
                    Ok((saved, failed, _)) => {
                        self.set_banner(
                            if failed == 0 {
                                BannerKind::Success
                            } else {
                                BannerKind::Warning
                            },
                            format!("Đã lưu {saved} ảnh vào album (lỗi: {failed})."),
                        );
                    }
                    Err(err) => {
                        self.set_banner(BannerKind::Error, format!("Lưu album thất bại: {err}"));
                    }
                }
            }
            WorkerEvent::FileDownloaded(result) => match result {
                Ok((name, _)) => {
                    self.set_banner(BannerKind::Success, format!("Đã tải xuống: {name}"));
                }
                Err(err) => {
                    self.set_banner(BannerKind::Error, format!("Tải xuống thất bại: {err}"));
                }
            },
            WorkerEvent::DocPreviewReady {
                msg_id,
                text,
                thumb_png,
                pages_png,
            } => {
                if let Some(st) = self.viewers.doc_preview.as_mut() {
                    if st.msg_id == msg_id {
                        st.loading = false;
                        st.text = text;
                        st.thumb_png = thumb_png;
                        st.pages_png = pages_png
                            .into_iter()
                            .map(|bytes| EncodedImage::new(bytes.into_vec()))
                            .collect();
                        st.error = None;
                    }
                }
            }
            WorkerEvent::DocPreviewFailed { msg_id, err } => {
                if let Some(st) = self.viewers.doc_preview.as_mut() {
                    if st.msg_id == msg_id {
                        st.loading = false;
                        st.error = Some(err);
                    }
                }
            }
            WorkerEvent::LinkPreviewReady(meta) => {
                if !meta.url.trim().is_empty()
                    && self.composer_text.contains(meta.url.trim())
                {
                    self.composer_tools.link_preview = Some(meta);
                }
            }
            WorkerEvent::ScreenshotCaptured {
                path,
                width,
                height,
                png,
            } => {
                if self.is_logged_in && !self.app_locked && self.selected_thread().is_some() {
                    self.queue_attachments(
                        vec![attachments::PendingFile {
                            path,
                            preview: png,
                        }],
                        0,
                    );
                    self.set_banner(
                        BannerKind::Success,
                        format!("Đã chụp màn hình ({width}×{height}). Nhấn Gửi để đính kèm."),
                    );
                }
            }
            WorkerEvent::GroupNoteLoaded {
                thread_id,
                uin,
                note,
                watch,
                error,
            } => {
                self.apply_group_note_loaded(thread_id, uin, note, watch, error);
            }
            WorkerEvent::GroupNoteSaved {
                thread_id,
                saved_at_label,
                error,
            } => {
                self.apply_group_note_saved(thread_id, saved_at_label, error);
            }
            WorkerEvent::GroupStatsReady {
                thread_id,
                uin,
                stats,
            } => {
                self.apply_group_stats_ready(thread_id, uin, stats);
            }
            WorkerEvent::GroupSummaryReady { message } => {
                self.apply_group_summary_ready(message);
            }
            WorkerEvent::ScriptLogsUpdated { thread_id } => {
                self.group_ws.scripts_loading.remove(&thread_id);
            }
            WorkerEvent::ThreadScriptsLoaded {
                thread_id,
                scripts,
                logs,
            } => {
                self.apply_thread_scripts_loaded(thread_id, scripts, logs);
            }
            WorkerEvent::ThreadScriptSaved {
                thread_id,
                close_editor,
                ok,
                toast,
                logs,
            } => {
                if let Some(logs) = logs {
                    self.group_ws.script_logs.insert(thread_id.clone(), logs);
                }
                self.apply_thread_script_saved(thread_id, close_editor, ok, toast);
            }
            WorkerEvent::ThreadScriptRunResult {
                thread_id,
                output,
                outbox,
                toasts,
                is_group,
                logs,
            } => {
                self.apply_script_run_result(thread_id, output, outbox, toasts, is_group, logs);
            }
        }
    }

    fn notify_incoming(&mut self, threads: &[Thread]) {
        let hide_content = self.app_locked
            && (self.lock_corrupted || self.app_lock_config.hide_notifications_when_locked);
        struct IncomingItem {
            thread_id: String,
            is_group: bool,
            title: Option<String>,
            subtitle: Option<String>,
            body: String,
            avatar_target: Option<(String, String)>,
            photo_target: Option<(String, String)>,
            allow_reply: bool,
        }
        let mut items: Vec<IncomingItem> = Vec::new();
        let now = now_unix();
        for incoming in threads {
            let existing = self.threads.iter().find(|thread| thread.id == incoming.id);
            let mute_state = existing.filter(|_| !incoming.unread.settings_fresh);
            if incoming.presentation.hidden
                || existing.is_some_and(|thread| thread.presentation.hidden)
                || self.settings.hidden_threads.contains(&incoming.id)
                || crate::unread::is_thread_muted(
                    &self.settings.muted_threads,
                    mute_state.unwrap_or(incoming),
                    now,
                )
                || (!self.app_locked
                    && self.shell.is_foreground()
                    && self.selected_thread_id.as_deref() == Some(incoming.id.as_str()))
            {
                continue;
            }
            let Some(message) = crate::winui::live_toast_message(incoming, existing) else {
                continue;
            };
            if hide_content {
                items.push(IncomingItem {
                    thread_id: incoming.id.clone(),
                    is_group: incoming.is_group,
                    title: Some("Zaslop".into()),
                    subtitle: None,
                    body: "Bạn có tin nhắn mới.".into(),
                    avatar_target: None,
                    photo_target: None,
                    allow_reply: false,
                });
                continue;
            }
            let title =
                crate::winui::live_toast_title(incoming, existing, message).map(str::to_owned);
            let is_group = incoming.is_group || existing.is_some_and(|thread| thread.is_group);
            let (sender_name, sender_avatar) = if is_group {
                let (name, av) = self.resolve_member_display_name(incoming, message);
                let (cached_name, cached_avatar) = existing
                    .map(|thread| self.resolve_member_display_name(thread, message))
                    .unwrap_or_default();
                let name = [name, cached_name]
                    .into_iter()
                    .find(|name| crate::gui::winui_bridge::is_displayable_sender(name));
                (name, av.or(cached_avatar))
            } else {
                (None, None)
            };
            let has_photo = crate::gui::winui_bridge::photo_url(message);
            let body = if has_photo.is_some() {
                match crate::gui::winui_bridge::photo_caption(message) {
                    Some(caption) if !caption.trim().is_empty() => {
                        format!("[Hình ảnh] {}", truncate_chars(caption.trim(), 160))
                    }
                    _ => "Đã gửi một hình ảnh".to_owned(),
                }
            } else {
                let clean = crate::gui::winui_bridge::sanitize_preview_text(&message.text);
                let trimmed = clean.trim();
                if trimmed.is_empty() {
                    "Tin nhắn mới".to_owned()
                } else {
                    truncate_chars(trimmed, 180)
                }
            };
            let avatar_url = sender_avatar
                .or_else(|| incoming.avatar.clone())
                .or_else(|| existing.and_then(|t| t.avatar.clone()));
            let avatar_target = avatar_url.and_then(|url| {
                let key = crate::gui::avatar_cache_key(&url)?;
                Some((key, url))
            });
            let photo_target = has_photo
                .map(|url| (crate::gui::thumb_cache_key(&url), url))
                .or_else(|| crate::gui::winui_bridge::sticker_target(message));
            let allow_reply = !crate::chat::is_oa_or_system_thread(incoming);
            items.push(IncomingItem {
                thread_id: incoming.id.clone(),
                is_group,
                title,
                subtitle: sender_name,
                body,
                avatar_target,
                photo_target,
                allow_reply,
            });
        }
        if items.is_empty() {
            return;
        }
        let extra = items.len().saturating_sub(3);
        let skip = extra;
        for item in items.into_iter().skip(skip) {
            let mut wait_image = false;
            let avatar_key = if let Some((key, url)) = item.avatar_target {
                if cached_toast_image_path(&key).is_none() && !self.failed_images.contains(&key) {
                    self.request_image(key.clone(), url);
                    wait_image = true;
                }
                Some(key)
            } else {
                None
            };
            let photo_key = if let Some((key, url)) = item.photo_target {
                if cached_toast_image_path(&key).is_none() && !self.failed_images.contains(&key) {
                    self.request_image(key.clone(), url);
                    wait_image = true;
                }
                Some(key)
            } else {
                None
            };
            let pending = PendingToast {
                thread_id: item.thread_id,
                is_group: item.is_group,
                title: item.title,
                subtitle: item.subtitle,
                body: item.body,
                avatar_key,
                photo_key,
                allow_reply: item.allow_reply,
                deadline: Instant::now() + Duration::from_millis(1800),
            };
            self.pending_toasts
                .retain(|existing| existing.thread_id != pending.thread_id);
            if wait_image || pending.title.is_none() {
                if self.pending_toasts.len() >= 6 {
                    let oldest = self.pending_toasts.remove(0);
                    self.dispatch_chat_toast(oldest);
                }
                self.pending_toasts.push(pending);
            } else {
                self.dispatch_chat_toast(pending);
            }
        }
        if extra > 0 {
            let summary = format!("… và {extra} hội thoại khác có tin nhắn mới.");
            let _ = self.shell.notify("Zaslop", &summary);
            self.play_toast_chime();
        }
    }

    pub(super) fn flush_pending_toasts(&mut self) {
        if self.pending_toasts.is_empty() {
            return;
        }
        let now = Instant::now();
        let mut ready = Vec::new();
        let mut waiting = Vec::new();
        for mut toast in std::mem::take(&mut self.pending_toasts) {
            if toast.title.is_none() {
                toast.title = self
                    .threads
                    .iter()
                    .find(|thread| thread.id == toast.thread_id)
                    .and_then(crate::winui::toast_thread_name)
                    .map(str::to_owned);
            }
            let avatar_done = toast.avatar_key.as_deref().is_none_or(|key| {
                cached_toast_image_path(key).is_some() || self.failed_images.contains(key)
            });
            let photo_done = toast.photo_key.as_deref().is_none_or(|key| {
                cached_toast_image_path(key).is_some() || self.failed_images.contains(key)
            });
            if (toast.title.is_some() && avatar_done && photo_done) || now >= toast.deadline {
                ready.push(toast);
            } else {
                waiting.push(toast);
            }
        }
        self.pending_toasts = waiting;
        for toast in ready {
            self.dispatch_chat_toast(toast);
        }
    }

    fn dispatch_chat_toast(&mut self, mut toast: PendingToast) {
        if self.app_locked
            && (self.lock_corrupted || self.app_lock_config.hide_notifications_when_locked)
        {
            toast.title = Some("Zaslop".into());
            toast.subtitle = None;
            toast.body = "Bạn có tin nhắn mới.".into();
            toast.avatar_key = None;
            toast.photo_key = None;
            toast.allow_reply = false;
        }
        match self.settings.tray_bubble_mode {
            crate::gui::TrayBubbleMode::Off => return,
            crate::gui::TrayBubbleMode::Simple => {
                toast.title = Some("Zaslop".into());
                toast.subtitle = None;
                toast.body = "Bạn có tin nhắn mới.".into();
                toast.avatar_key = None;
                toast.photo_key = None;
                toast.allow_reply = false;
            }
            crate::gui::TrayBubbleMode::Full => {}
        }
        let title = toast.title.as_deref().unwrap_or(if toast.is_group {
            "Tin nhắn nhóm"
        } else {
            "Người gửi chưa rõ"
        });
        let avatar_path = toast
            .avatar_key
            .as_deref()
            .and_then(cached_toast_image_path);
        let hero_image_path = toast.photo_key.as_deref().and_then(cached_toast_image_path);
        let shown = self.shell.notify_toast(toast::ToastRequest {
            thread_id: Some(&toast.thread_id),
            is_group: toast.is_group,
            title,
            subtitle: toast.subtitle.as_deref(),
            body: &toast.body,
            avatar_path: avatar_path.as_deref(),
            hero_image_path: hero_image_path.as_deref(),
            allow_reply: toast.allow_reply,
        });
        if !shown && !self.app_locked {
            self.set_banner(BannerKind::Info, format!("{title}: {}", toast.body));
        }
        self.play_toast_chime();
    }

    fn play_toast_chime(&mut self) {
        if !self.settings.play_notification_sound {
            return;
        }
        let now = Instant::now();
        if self
            .last_chime_at
            .is_none_or(|prev| now.saturating_duration_since(prev) >= Duration::from_millis(800))
        {
            self.last_chime_at = Some(now);
            crate::media::play_notification_chime();
        }
    }

    pub(super) fn reset_workspace_state(&mut self) {
        self.pending_toasts.clear();
        self.last_chime_at = None;
        self.reset_call();
        self.reset_sync_state();
        self.connection_warning = None;
        self.media = media::Media::default();
        crate::gui::winui_bridge::reset_media_scope(&self.user_uin);
        self.social = social::Social::default();
        self.chat_tools = chat_tools_ui::State::default();
        self.info_sidebar = info_sidebar::State::default();
        self.group_ws.reset();
        self.composer_tools = composer_tools::State::default();
        self.sidebar_org.reset();
        self.rich.reset();
        self.viewers.reset();
        self.clear_message_search();
        self.threads.clear();
        crate::gui::winui_bridge::publish_known_threads("", 0, &[]);
        crate::gui::winui_bridge::publish_vanish_threads("", 0, &[]);
        self.synced_deletions.clear();
        self.board_pins.clear();
        self.pending_message_pins.clear();
        self.selected_thread_id = None;
        self.stay_on_welcome = false;
        self.composer_text.clear();
        self.replying_to = None;
        self.focus_reply_composer = false;
        self.hovered_message_actions = None;
        self.focused_message_actions = None;
        self.close_reaction_picker();
        self.elevated_transcript_row = None;
        self.clear_reaction_burst();
        self.active_message_popup_host = None;
        self.message_entrances.clear();
        self.scroll_to_latest_animated = false;
        self.scroll_to_latest_sent_y = None;
        self.cancel_pending_jump_scroll();
        self.mark_sidebar_dirty();
        self.pinned_expanded = false;
        self.reset_attachment_input();
        self.attachment_uploads.clear();
        self.drafts.clear();
        self.hydrating.clear();
        self.hydrated_threads.clear();
        self.loading_older.clear();
        self.fetching_group_members.clear();
        self.history_start_reached.clear();
        self.typing.clear();
        self.images.clear();
        self.pending_images.clear();
        self.failed_images.clear();
        self.last_sent_seen.clear();
        self.local_history_request = None;
        self.reaction_inbox = crate::reactions::ReactionInbox::default();
        self.own_reaction_overrides.clear();
        self.message_window = 80;
        self.search_query.clear();
        self.thread_filter = ThreadFilter::All;
        self.conversation_labels.clear();
        self.selected_label_ids.clear();
        self.label_filter_popup_revision = self.label_filter_popup_revision.wrapping_add(1);
    }

    pub(super) fn apply_thread_settings(&mut self) {
        let now = now_unix();
        crate::unread::reconcile_muted_threads_with_threads(
            &mut self.settings.muted_threads,
            &self.threads,
            now,
        );
        for thread in &mut self.threads {
            crate::unread::apply_muted_settings_to_thread(
                &self.settings.muted_threads,
                thread,
                now,
            );
        }
        let mut pinned = self.settings.pinned_threads.clone();
        for thread in &self.threads {
            if thread.presentation.pinned && !pinned.contains(&thread.id) {
                pinned.push(thread.id.clone());
            }
        }
        crate::chat::apply_pinned_threads(&mut self.threads, &pinned);
    }

    fn merge_thread_list(&mut self, mut incoming: Vec<Thread>) {
        crate::chat::deduplicate_threads(&mut incoming, None);
        for mut thread in incoming {
            if thread.id.is_empty() || thread.id == "0" {
                continue;
            }
            if let Some(existing) = self.threads.iter_mut().find(|t| t.id == thread.id) {
                merge_thread_into(existing, thread, false);
                if let Some(topics) = self.board_pins.get(&existing.id) {
                    crate::chat::apply_board_topics(&mut existing.messages, topics);
                }
            } else {
                if let Some(topics) = self.board_pins.get(&thread.id) {
                    crate::chat::apply_board_topics(&mut thread.messages, topics);
                }
                self.threads.push(thread);
            }
        }
        self.apply_thread_settings();
        crate::gui::winui_bridge::publish_known_threads(
            &self.user_uin,
            self.active_account_epoch,
            &self.threads,
        );
        crate::gui::winui_bridge::publish_vanish_threads(
            &self.user_uin,
            self.active_account_epoch,
            &self.threads,
        );
        self.ensure_selection();
        self.schedule_assets();
    }

    fn register_new_outgoing_entrances(&mut self, thread_id: &str, before_keys: &HashSet<String>) {
        let added: Vec<String> = self
            .threads
            .iter()
            .find(|t| t.id == thread_id)
            .map(|t| {
                self.thread_window_message_keys(t)
                    .into_iter()
                    .filter(|(key, is_outgoing, _)| *is_outgoing && !before_keys.contains(key))
                    .map(|(key, _, _)| key)
                    .collect()
            })
            .unwrap_or_default();
        let start = added.len().saturating_sub(2);
        for key in &added[start..] {
            self.register_message_entrance(
                key.clone(),
                crate::winui::MessageEntranceKind::Outgoing,
            );
        }
    }

    fn handle_message_sent(
        &mut self,
        thread_id: &str,
        text: String,
        client_message_id: String,
        msg_id: String,
        quoted: Option<ChatMessage>,
    ) {
        let is_active = self.selected_thread_id.as_deref() == Some(thread_id);
        let before_keys = is_active.then(|| {
            self.threads
                .iter()
                .find(|t| t.id == thread_id)
                .map(|t| {
                    self.thread_window_message_keys(t)
                        .into_iter()
                        .map(|(k, _, _)| k)
                        .collect::<HashSet<String>>()
                })
                .unwrap_or_default()
        });
        let now = crate::ui::clock();
        if let Some(thread) = self.threads.iter_mut().find(|t| t.id == thread_id) {
            thread.preview = truncate_chars(&text, 120);
            thread.time = now.clone();
            let final_id = if msg_id.is_empty() {
                format!("out_{client_message_id}")
            } else {
                msg_id
            };
            let mut message = ChatMessage {
                id: final_id,
                client_message_id,
                sender: "Tôi".into(),
                text: text.clone(),
                time: now,
                is_outgoing: true,
                ts: now_unix().saturating_mul(1000),
                ..Default::default()
            };
            if let Some(quoted) = quoted {
                message.reply_to_id = Some(quoted.id);
                message.reply_to_sender = Some(quoted.sender);
                message.reply_to_text = Some(truncate_chars(&quoted.text, 160));
            }
            crate::gui::winui_bridge::merge_sent(thread, message);
        }
        if let Some(before) = before_keys {
            self.register_new_outgoing_entrances(thread_id, &before);
            self.transcript_pin_to_latest.set(true);
            self.scroll_to_latest = true;
            self.scroll_to_latest_animated = true;
            self.scroll_to_latest_sent_y = None;
            self.scroll_to_latest_retries = 0;
        }
        self.status_msg = format!("Đã gửi tin nhắn lúc {}", crate::ui::clock());
        self.schedule_assets();
    }

    fn apply_message_removal(&mut self, thread_id: &str, msg_id: &str, ts: i64) {
        if let Some(thread) = self.threads.iter_mut().find(|t| t.id == thread_id) {
            let before = thread.messages.len();
            thread.messages.retain(|msg| {
                if msg_id.is_empty() {
                    ts == 0 || msg.ts != ts
                } else {
                    msg.id != msg_id && msg.storage_message_id() != msg_id
                }
            });
            if thread.messages.len() != before {
                thread.clear_sidebar_message();
                refresh_preview_from_last(thread);
                thread.refresh_sidebar_presentation();
            }
        }
    }
}

fn cached_toast_image_path(key: &str) -> Option<PathBuf> {
    let path = crate::account_manager::ensure_media_cache_dir().join(format!("{key}.png"));
    path.is_file().then_some(path)
}

fn refresh_preview_from_last(thread: &mut Thread) {
    if let Some(last) = thread.messages.last() {
        thread.preview = truncate_chars(&last.text, 120);
        thread.time = last.time.clone();
    }
}
