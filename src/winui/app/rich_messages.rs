use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use windows_reactor::{
    Border, Brush, Button, ButtonStyle, Color, FontWeight, Grid, GridLength, HorizontalAlignment,
    Orientation, ProgressBar, ProgressRing, ScrollBarVisibility, ScrollViewer, StackPanel, Stretch,
    TextBox, TextTrimming, TextWrapping, Thickness, VerticalAlignment, View, ViewContext,
};

use super::assets::{self, ZaloIcon};
use super::views::{
    label, zalo_icon_button, zalo_neutral_button, zalo_primary_button, zalo_subtle_resources,
};
use super::*;

#[derive(Default)]
pub(super) struct PollCardState {
    pub(super) detail: Option<crate::poll::PollDetail>,
    pub(super) loading: bool,
    pub(super) error: Option<String>,
    pub(super) draft: Option<Vec<i64>>,
    pub(super) voting: bool,
}

impl PollCardState {
    fn shown_selection(&self, my_uid: &str) -> Vec<i64> {
        match (&self.draft, &self.detail) {
            (Some(d), _) => d.clone(),
            (None, Some(detail)) => detail.my_choices(my_uid),
            (None, None) => Vec::new(),
        }
    }
}

pub(super) struct EditHistoryModal {
    pub(super) msg_id: String,
    pub(super) current_text: String,
    pub(super) records: Vec<crate::store::MessageEditRecord>,
    pub(super) loading: bool,
}

pub(super) struct EditingDraft {
    pub(super) thread_id: String,
    pub(super) is_group: bool,
    pub(super) msg_id: String,
    pub(super) msg_ts: i64,
    pub(super) draft: String,
}

#[derive(Default)]
pub(super) struct State {
    pub(super) polls: HashMap<String, PollCardState>,
    pub(super) oa_cards: HashMap<String, crate::chat::OaRichCard>,
    pub(super) oa_card_pending: HashSet<String>,
    pub(super) translations: HashMap<String, String>,
    pub(super) translating: HashSet<String>,
    pub(super) translation_gen: u64,
    pub(super) editing: Option<EditingDraft>,
    pub(super) edit_history_modal: Option<EditHistoryModal>,
    pub(super) reactions_dialog: Option<(String, String)>,
    pub(super) highlighted_message: Option<(String, String)>,
    pub(super) album_saving: HashSet<String>,
}

impl State {
    pub(super) fn reset(&mut self) {
        self.polls.clear();
        self.oa_cards.clear();
        self.oa_card_pending.clear();
        self.translations.clear();
        self.translating.clear();
        self.translation_gen = self.translation_gen.wrapping_add(1);
        self.editing = None;
        self.edit_history_modal = None;
        self.reactions_dialog = None;
        self.highlighted_message = None;
        self.album_saving.clear();
    }
}

#[derive(Clone)]
pub(in crate::winui) enum Action {
    FetchPoll(String),
    TogglePollOption(String, i64),
    VotePoll(String),
    CancelPollDraft(String),
    SaveAlbum {
        album_key: String,
        items: Vec<(String, String)>,
    },
    StartEditMessage(String),
    EditDraftChanged(String),
    CommitEditMessage,
    CancelEditMessage,
    OpenEditHistory(String),
    EditHistoryLoaded(String, Vec<crate::store::MessageEditRecord>),
    CloseEditHistory,
    TranslateMessage(String),
    DismissTranslation(String),
    OpenReactionsDialog(String, String),
    CloseReactionsDialog,
    VoiceSeek(f64),
    VoiceCycleSpeed,
    JumpToMessage(String, String),
    CopyCodeBlock(String),
}

impl WinUiApp {
    pub(super) fn update_rich_messages(
        &mut self,
        action: Action,
        context: &ComponentContext<Self>,
    ) {
        if self.app_locked {
            return;
        }
        match action {
            Action::FetchPoll(poll_id) => {
                let st = self.rich.polls.entry(poll_id.clone()).or_default();
                if st.loading {
                    return;
                }
                st.loading = true;
                st.error = None;
                let _ = Self::send_worker(WorkerCmd::FetchPoll { poll_id });
            }
            Action::TogglePollOption(poll_id, opt_id) => {
                let my_uid = self.user_uin.clone();
                if let Some(st) = self.rich.polls.get_mut(&poll_id) {
                    if let Some(detail) = &st.detail {
                        let mut sel = st.shown_selection(&my_uid);
                        crate::poll::toggle_choice(&mut sel, opt_id, detail.allow_multi_choices);
                        st.draft = Some(sel);
                    }
                }
            }
            Action::VotePoll(poll_id) => {
                let my_uid = self.user_uin.clone();
                let Some(st) = self.rich.polls.get_mut(&poll_id) else {
                    return;
                };
                if st.voting {
                    return;
                }
                let option_ids = st.shown_selection(&my_uid);
                st.voting = true;
                st.error = None;
                if !Self::send_worker(WorkerCmd::VotePoll {
                    poll_id,
                    option_ids,
                }) {
                    st.voting = false;
                    self.set_banner(BannerKind::Error, "Không thể gửi bình chọn lúc này.");
                }
            }
            Action::CancelPollDraft(poll_id) => {
                if let Some(st) = self.rich.polls.get_mut(&poll_id) {
                    st.draft = None;
                }
            }
            Action::SaveAlbum { album_key, items } => {
                if self.rich.album_saving.contains(&album_key) || items.is_empty() {
                    return;
                }
                let chat_name = self
                    .selected_thread()
                    .map(|t| self.thread_display_name(t).to_owned())
                    .unwrap_or_else(|| "Zaslop".into());
                let download_dir = self.settings.winui_download_dir().to_owned();
                let backup_scope = crate::gui::winui_bridge::media_scope();
                if Self::send_worker(WorkerCmd::SaveAlbum {
                    album_key: album_key.clone(),
                    chat_name,
                    download_dir,
                    items,
                    backup_scope,
                }) {
                    self.rich.album_saving.insert(album_key);
                    self.set_banner(BannerKind::Info, "Đang lưu album ảnh...");
                } else {
                    self.set_banner(BannerKind::Error, "Không thể lưu album ảnh lúc này.");
                }
            }
            Action::StartEditMessage(msg_id) => {
                let Some(thread) = self.selected_thread() else {
                    return;
                };
                let Some(msg) = thread.messages.iter().find(|m| m.id == msg_id && m.is_outgoing)
                else {
                    return;
                };
                self.rich.editing = Some(EditingDraft {
                    thread_id: thread.id.clone(),
                    is_group: thread.is_group,
                    msg_id: msg.id.clone(),
                    msg_ts: msg.ts,
                    draft: msg.text.clone(),
                });
            }
            Action::EditDraftChanged(value) => {
                if let Some(ed) = self.rich.editing.as_mut() {
                    ed.draft = value;
                }
            }
            Action::CommitEditMessage => {
                let Some(ed) = self.rich.editing.take() else {
                    return;
                };
                let trimmed = ed.draft.trim().to_owned();
                if trimmed.is_empty() {
                    self.set_banner(BannerKind::Warning, "Nội dung sửa không được để trống.");
                    return;
                }
                let Some(msg) = self
                    .threads
                    .iter()
                    .find(|t| t.id == ed.thread_id)
                    .and_then(|t| t.messages.iter().find(|m| m.id == ed.msg_id))
                    .cloned()
                else {
                    return;
                };
                if Self::send_worker(WorkerCmd::EditMessageCommit {
                    to_id: ed.thread_id,
                    is_group: ed.is_group,
                    old_msg: msg,
                    new_text: trimmed,
                }) {
                    self.set_banner(BannerKind::Info, "Đang chỉnh sửa tin nhắn...");
                } else {
                    self.set_banner(BannerKind::Error, "Không thể chỉnh sửa tin nhắn lúc này.");
                }
            }
            Action::CancelEditMessage => {
                self.rich.editing = None;
            }
            Action::OpenEditHistory(msg_id) => {
                let current_text = self
                    .selected_thread()
                    .and_then(|t| t.messages.iter().find(|m| m.id == msg_id))
                    .map(|m| m.text.clone())
                    .unwrap_or_default();
                self.rich.edit_history_modal = Some(EditHistoryModal {
                    msg_id: msg_id.clone(),
                    current_text,
                    records: Vec::new(),
                    loading: true,
                });
                let uin = self.user_uin.clone();
                let completion = context.completion();
                let _ = std::thread::Builder::new()
                    .name("winui-edit-history-load".into())
                    .spawn(move || {
                        let records = crate::gui::winui_bridge::list_message_edits(&uin, &msg_id);
                        let _ = completion.complete(Message::RichMessage(
                            Action::EditHistoryLoaded(msg_id, records),
                        ));
                    });
            }
            Action::EditHistoryLoaded(msg_id, records) => {
                if let Some(modal) = self.rich.edit_history_modal.as_mut() {
                    if modal.msg_id == msg_id {
                        modal.records = records;
                        modal.loading = false;
                    }
                }
            }
            Action::CloseEditHistory => {
                self.rich.edit_history_modal = None;
            }
            Action::TranslateMessage(msg_id) => {
                let (thread_id, text) = {
                    let Some(thread) = self.selected_thread() else {
                        return;
                    };
                    let Some(msg) = thread.messages.iter().find(|m| m.id == msg_id) else {
                        return;
                    };
                    (thread.id.clone(), msg.text.trim().to_owned())
                };
                if text.is_empty() {
                    return;
                }
                self.rich.translating.insert(msg_id.clone());
                let target_lang = self.settings.translate_target.trim().to_owned();
                let generation = self.rich.translation_gen;
                if !Self::send_worker(WorkerCmd::TranslateMessage {
                    thread_id,
                    msg_id: msg_id.clone(),
                    text,
                    target_lang: if target_lang.is_empty() {
                        "vi".into()
                    } else {
                        target_lang
                    },
                    source_lang: "auto".into(),
                    generation,
                }) {
                    self.rich.translating.remove(&msg_id);
                    self.set_banner(BannerKind::Error, "Không thể dịch tin nhắn lúc này.");
                }
            }
            Action::DismissTranslation(msg_id) => {
                self.rich.translations.remove(&msg_id);
                self.rich.translating.remove(&msg_id);
            }
            Action::OpenReactionsDialog(tid, msg_id) => {
                self.rich.reactions_dialog = Some((tid, msg_id));
            }
            Action::CloseReactionsDialog => {
                self.rich.reactions_dialog = None;
            }
            Action::VoiceSeek(fraction) => {
                if let Some(voice) = self.media.voice.as_ref() {
                    let frac = fraction.clamp(0.0, 1.0) as f32;
                    voice.seek_fraction(frac);
                }
            }
            Action::VoiceCycleSpeed => {
                if let Some(voice) = self.media.voice.as_ref() {
                    let speed = voice.cycle_speed();
                    self.status_msg = format!("Tốc độ phát thoại: {:.2}x", f64::from(speed) / 100.0);
                }
            }
            Action::JumpToMessage(tid, msg_id) => {
                if self.selected_thread_id.as_deref() != Some(tid.as_str()) {
                    self.open_thread(tid.clone());
                }
                self.select_workspace(social::Workspace::Chat);
                if let Some(thread) = self.threads.iter().find(|t| t.id == tid) {
                    if let Some(pos) = thread.messages.iter().position(|m| m.id == msg_id) {
                        let from_end = thread.messages.len().saturating_sub(pos);
                        if from_end >= self.message_window {
                            self.message_window = from_end.saturating_add(20).min(500);
                        }
                    }
                }
                self.rich.highlighted_message = Some((tid, msg_id));
                self.set_banner(BannerKind::Info, "Đã nhảy tới tin nhắn được tham chiếu.");
            }
            Action::CopyCodeBlock(code) => {
                if super::message_actions::copy_text_to_clipboard(&code) {
                    self.set_banner(BannerKind::Success, "Đã sao chép đoạn mã.");
                }
            }
        }
    }

    pub(super) fn request_oa_card_if_needed(&mut self, msg: &ChatMessage) {
        if msg.id.is_empty()
            || self.rich.oa_cards.contains_key(&msg.id)
            || self.rich.oa_card_pending.contains(&msg.id)
        {
            return;
        }
        if let Some(card) = crate::gui::winui_bridge::extract_oa_card(msg) {
            if let Some(url) = card.zinstant_html_url.clone() {
                self.rich.oa_card_pending.insert(msg.id.clone());
                let _ = Self::send_worker(WorkerCmd::FetchZInstantCard {
                    msg_id: msg.id.clone(),
                    url,
                    base_card: card.clone(),
                });
            }
            self.rich.oa_cards.insert(msg.id.clone(), card);
        }
    }

    pub(super) fn request_poll_if_needed(&mut self, msg: &ChatMessage) {
        if let Some(pref) = crate::poll::poll_ref(msg) {
            let entry = self.rich.polls.entry(pref.poll_id.clone()).or_default();
            if entry.detail.is_none() && !entry.loading && entry.error.is_none() {
                entry.loading = true;
                if !Self::send_worker(WorkerCmd::FetchPoll {
                    poll_id: pref.poll_id,
                }) {
                    entry.loading = false;
                }
            }
        }
    }

    pub(super) fn render_poll_card(
        &self,
        poll_ref: &crate::poll::PollRef,
        max_w: f64,
        palette: &Palette,
        context: &mut ViewContext<Self>,
    ) -> View {
        let card_w = max_w.min(340.0).max(200.0);
        let st = self.rich.polls.get(&poll_ref.poll_id);
        let mut items: Vec<View> = vec![Grid::new()
            .columns([GridLength::Auto, GridLength::STAR])
            .column_spacing(6.0)
            .children((
                Border::new()
                    .vertical_alignment(VerticalAlignment::Center)
                    .content(assets::zalo_icon(ZaloIcon::BoardNote, palette.link, 16.0)),
                label(
                    "Bình chọn nhóm",
                    11.5,
                    Brush::Solid(palette.link),
                    FontWeight::SEMI_BOLD,
                )
                .grid_column(1)
                .vertical_alignment(VerticalAlignment::Center),
            ))
            .into()];
        if let Some(detail) = st.and_then(|s| s.detail.as_ref()) {
            items.push(
                label(&detail.question, 13.5, palette.primary(), FontWeight::SEMI_BOLD)
                    .text_wrapping(TextWrapping::Wrap)
                    .into(),
            );
            let total = detail.vote_total().max(1) as f64;
            let shown = st
                .map(|s| s.shown_selection(&self.user_uin))
                .unwrap_or_default();
            let my_votes = detail.my_choices(&self.user_uin);
            let block = detail.vote_block(&self.user_uin, now_unix().saturating_mul(1000));
            for opt in &detail.options {
                let selected = shown.contains(&opt.id);
                let pct = (opt.votes as f64 / total * 100.0).clamp(0.0, 100.0);
                let poll_id = detail.poll_id.clone();
                let opt_id = opt.id;
                let row = Border::new()
                    .corner_radius(6.0)
                    .background(if selected {
                        Brush::Solid(palette.accent_tonal_bg)
                    } else {
                        Brush::Solid(palette.quote_bg)
                    })
                    .border_brush(if selected {
                        Brush::Solid(palette.accent)
                    } else {
                        palette.border_subtle_brush()
                    })
                    .border_thickness(1.0)
                    .content(
                        Button::new()
                            .style(ButtonStyle::Subtle)
                            .resource_overrides(zalo_subtle_resources(palette))
                            .horizontal_alignment(HorizontalAlignment::Stretch)
                            .horizontal_content_alignment(HorizontalAlignment::Stretch)
                            .padding(Thickness::new(8.0, 5.0, 8.0, 5.0))
                            .is_enabled(block.is_none() && !st.is_some_and(|s| s.voting))
                            .on_click(context.message(Message::RichMessage(
                                Action::TogglePollOption(poll_id, opt_id),
                            )))
                            .content(
                                StackPanel::new().spacing(3.0).children((
                                    Grid::new()
                                        .columns([GridLength::STAR, GridLength::Auto])
                                        .column_spacing(6.0)
                                        .children((
                                            label(
                                                &format!(
                                                    "{}{}",
                                                    if selected { "✓ " } else { "" },
                                                    opt.content
                                                ),
                                                12.5,
                                                palette.primary(),
                                                if selected {
                                                    FontWeight::SEMI_BOLD
                                                } else {
                                                    FontWeight::NORMAL
                                                },
                                            )
                                            .text_wrapping(TextWrapping::Wrap),
                                            label(
                                                &opt.votes.to_string(),
                                                12.0,
                                                palette.secondary(),
                                                FontWeight::MEDIUM,
                                            )
                                            .grid_column(1)
                                            .vertical_alignment(VerticalAlignment::Center),
                                        )),
                                    ProgressBar::new()
                                        .minimum(0.0)
                                        .maximum(100.0)
                                        .value(pct)
                                        .horizontal_alignment(HorizontalAlignment::Stretch),
                                )),
                            ),
                    );
                items.push(row.into());
            }
            let meta = if detail.is_anonymous {
                format!("{} người bình chọn · Ẩn danh", detail.voter_count())
            } else {
                format!("{} người bình chọn", detail.voter_count())
            };
            items.push(label(&meta, 11.0, palette.secondary(), FontWeight::NORMAL).into());
            if let Some(reason) = block {
                items.push(
                    label(reason.label(), 11.5, palette.secondary(), FontWeight::MEDIUM).into(),
                );
            } else if crate::poll::selection_changed(&shown, &my_votes) {
                items.push(
                    StackPanel::new()
                        .orientation(Orientation::Horizontal)
                        .spacing(6.0)
                        .children((
                            zalo_primary_button(
                                if st.is_some_and(|s| s.voting) {
                                    "Đang gửi..."
                                } else {
                                    "Bình chọn"
                                },
                                palette,
                            )
                            .padding(Thickness::new(10.0, 4.0, 10.0, 4.0))
                            .is_enabled(!st.is_some_and(|s| s.voting))
                            .on_click(context.message(Message::RichMessage(Action::VotePoll(
                                detail.poll_id.clone(),
                            )))),
                            zalo_neutral_button("Hủy", palette)
                                .padding(Thickness::new(10.0, 4.0, 10.0, 4.0))
                                .on_click(context.message(Message::RichMessage(
                                    Action::CancelPollDraft(detail.poll_id.clone()),
                                ))),
                        ))
                        .into(),
                );
            }
        } else if st.is_some_and(|s| s.loading) {
            items.push(
                StackPanel::new()
                    .orientation(Orientation::Horizontal)
                    .spacing(6.0)
                    .children((
                        ProgressRing::new()
                            .width(14.0)
                            .height(14.0)
                            .is_indeterminate(true)
                            .is_active(true),
                        label("Đang tải bình chọn...", 12.0, palette.secondary(), FontWeight::NORMAL),
                    ))
                    .into(),
            );
        } else {
            let err = st
                .and_then(|s| s.error.as_deref())
                .unwrap_or("Chưa có dữ liệu bình chọn.");
            items.push(
                label(err, 12.0, palette.secondary(), FontWeight::NORMAL)
                    .text_wrapping(TextWrapping::Wrap)
                    .into(),
            );
            items.push(
                zalo_neutral_button("Tải lại bình chọn", palette)
                    .padding(Thickness::new(8.0, 4.0, 8.0, 4.0))
                    .on_click(context.message(Message::RichMessage(Action::FetchPoll(
                        poll_ref.poll_id.clone(),
                    ))))
                    .into(),
            );
        }
        Border::new()
            .width(card_w)
            .corner_radius(8.0)
            .background(palette.header())
            .border_brush(palette.border_subtle_brush())
            .border_thickness(1.0)
            .padding(Thickness::uniform(10.0))
            .content(StackPanel::new().spacing(6.0).children(items))
            .into()
    }

    pub(super) fn render_oa_card(
        &self,
        card: &crate::chat::OaRichCard,
        max_w: f64,
        palette: &Palette,
        context: &mut ViewContext<Self>,
    ) -> View {
        let card_w = max_w.min(340.0).max(200.0);
        let mut items: Vec<View> = Vec::new();
        if let Some(banner_url) = card.banner_thumb.as_deref() {
            let key = crate::gui::thumb_cache_key(banner_url);
            if let Some(img) = self.images.get(&key) {
                items.push(
                    Image::new()
                        .source_data(img.clone())
                        .max_height(150.0)
                        .horizontal_alignment(HorizontalAlignment::Stretch)
                        .stretch(Stretch::UniformToFill)
                        .into(),
                );
            }
        }
        if let Some(title) = card.title.as_deref().filter(|s| !s.trim().is_empty()) {
            items.push(
                label(title.trim(), 13.5, palette.primary(), FontWeight::SEMI_BOLD)
                    .text_wrapping(TextWrapping::Wrap)
                    .into(),
            );
        }
        if let Some(desc) = card.description.as_deref().filter(|s| !s.trim().is_empty()) {
            items.push(
                label(desc.trim(), 12.0, palette.secondary(), FontWeight::NORMAL)
                    .text_wrapping(TextWrapping::Wrap)
                    .max_lines(4)
                    .text_trimming(TextTrimming::CharacterEllipsis)
                    .into(),
            );
        }
        for it in card.items.iter().take(6) {
            if !it.title.trim().is_empty() {
                items.push(
                    label(
                        it.title.trim(),
                        12.0,
                        palette.primary(),
                        if it.is_header {
                            FontWeight::SEMI_BOLD
                        } else {
                            FontWeight::NORMAL
                        },
                    )
                    .text_wrapping(TextWrapping::Wrap)
                    .into(),
                );
            }
        }
        for btn in card.buttons.iter().take(4) {
            if let Some(safe_url) = btn
                .url
                .as_deref()
                .and_then(crate::winui::normalize_clickable_web_url)
            {
                items.push(
                    zalo_neutral_button(&btn.label, palette)
                        .horizontal_alignment(HorizontalAlignment::Stretch)
                        .on_click(context.message(Message::OpenExternalUrl(safe_url)))
                        .into(),
                );
            }
        }
        if let Some(safe_url) = card
            .url
            .as_deref()
            .and_then(crate::winui::normalize_clickable_web_url)
        {
            if card.buttons.is_empty() {
                items.push(
                    zalo_neutral_button("Mở chi tiết", palette)
                        .horizontal_alignment(HorizontalAlignment::Stretch)
                        .on_click(context.message(Message::OpenExternalUrl(safe_url)))
                        .into(),
                );
            }
        }
        Border::new()
            .width(card_w)
            .corner_radius(8.0)
            .background(palette.header())
            .border_brush(palette.border_subtle_brush())
            .border_thickness(1.0)
            .padding(Thickness::uniform(10.0))
            .content(StackPanel::new().spacing(6.0).children(items))
            .into()
    }

    pub(super) fn render_markdown_code_or_table(
        &self,
        raw: &str,
        size: f64,
        text_brush: Brush,
        palette: &Palette,
        context: &mut ViewContext<Self>,
    ) -> Option<View> {
        use crate::gui::messages::MdBlock;
        if !self.settings.render_markdown || (!raw.contains("```") && !raw.contains('|')) {
            return None;
        }
        let blocks = crate::gui::winui_bridge::split_md_blocks(raw);
        let has_rich = blocks
            .iter()
            .any(|b| matches!(b, MdBlock::Code { .. } | MdBlock::Table { .. }));
        if !has_rich {
            return None;
        }
        let mut views: Vec<View> = Vec::new();
        for block in blocks {
            match block {
                MdBlock::Code { lang, body } => {
                    let body_copy = body.clone();
                    let header = Grid::new()
                        .columns([GridLength::STAR, GridLength::Auto])
                        .children((
                            label(
                                if lang.is_empty() { "code" } else { &lang },
                                11.0,
                                palette.secondary(),
                                FontWeight::SEMI_BOLD,
                            )
                            .vertical_alignment(VerticalAlignment::Center),
                            zalo_icon_button(ZaloIcon::Copy, 13.0, palette.text_secondary, palette)
                                .grid_column(1)
                                .width(24.0)
                                .height(24.0)
                                .padding(0.0)
                                .on_click(context.message(Message::RichMessage(
                                    Action::CopyCodeBlock(body_copy),
                                )))
                                .tooltip("Sao chép mã"),
                        ));
                    views.push(
                        Border::new()
                            .corner_radius(6.0)
                            .background(palette.quote_bg)
                            .border_brush(palette.border_subtle_brush())
                            .border_thickness(1.0)
                            .padding(Thickness::new(10.0, 6.0, 10.0, 8.0))
                            .content(
                                StackPanel::new().spacing(4.0).children((
                                    header,
                                    ScrollViewer::new()
                                        .horizontal_scroll_bar_visibility(ScrollBarVisibility::Auto)
                                        .vertical_scroll_bar_visibility(
                                            ScrollBarVisibility::Disabled,
                                        )
                                        .content(
                                            windows_reactor::TextBlock::new()
                                                .text(body)
                                                .font_family("Consolas")
                                                .font_size((size - 1.0).max(11.0))
                                                .foreground(text_brush.clone())
                                                .is_text_selection_enabled(true),
                                        ),
                                )),
                            )
                            .into(),
                    );
                }
                MdBlock::Table { headers, rows } => {
                    let col_count = headers.len().max(1);
                    let mut table_rows: Vec<View> = Vec::new();
                    let header_cells: Vec<View> = headers
                        .iter()
                        .enumerate()
                        .map(|(idx, h)| {
                            Border::new()
                                .grid_column(idx as i32)
                                .padding(Thickness::new(6.0, 4.0, 6.0, 4.0))
                                .background(palette.quote_bg)
                                .content(
                                    label(h, 12.0, palette.primary(), FontWeight::SEMI_BOLD)
                                        .text_wrapping(TextWrapping::Wrap),
                                )
                                .into()
                        })
                        .collect();
                    table_rows.push(
                        Grid::new()
                            .columns(vec![GridLength::STAR; col_count])
                            .children(header_cells)
                            .into(),
                    );
                    for row in rows.iter().take(40) {
                        let cells: Vec<View> = row
                            .iter()
                            .enumerate()
                            .map(|(idx, c)| {
                                Border::new()
                                    .grid_column(idx as i32)
                                    .padding(Thickness::new(6.0, 3.0, 6.0, 3.0))
                                    .border_brush(palette.border_subtle_brush())
                                    .border_thickness(Thickness::new(0.0, 1.0, 0.0, 0.0))
                                    .content(
                                        label(c, 12.0, text_brush.clone(), FontWeight::NORMAL)
                                            .text_wrapping(TextWrapping::Wrap),
                                    )
                                    .into()
                            })
                            .collect();
                        table_rows.push(
                            Grid::new()
                                .columns(vec![GridLength::STAR; col_count])
                                .children(cells)
                                .into(),
                        );
                    }
                    views.push(
                        Border::new()
                            .corner_radius(6.0)
                            .border_brush(palette.border_subtle_brush())
                            .border_thickness(1.0)
                            .content(StackPanel::new().children(table_rows))
                            .into(),
                    );
                }
                MdBlock::Lines(lines) => {
                    views.push(
                        label(&lines.join("\n"), size, text_brush.clone(), FontWeight::NORMAL)
                            .text_wrapping(TextWrapping::Wrap)
                            .is_text_selection_enabled(true)
                            .into(),
                    );
                }
            }
        }
        Some(StackPanel::new().spacing(6.0).children(views).into())
    }

    pub(super) fn render_edit_composer_bar(
        &self,
        palette: &Palette,
        context: &mut ViewContext<Self>,
    ) -> Option<View> {
        let ed = self.rich.editing.as_ref()?;
        if self.selected_thread_id.as_deref() != Some(ed.thread_id.as_str()) {
            return None;
        }
        Some(
            Border::new()
                .background(palette.quote_bg)
                .border_brush(Brush::Solid(palette.link))
                .border_thickness(Thickness::new(3.0, 0.0, 0.0, 0.0))
                .padding(Thickness::new(10.0, 6.0, 8.0, 6.0))
                .margin(Thickness::new(10.0, 6.0, 10.0, 2.0))
                .content(
                    Grid::new()
                        .columns([GridLength::STAR, GridLength::Auto, GridLength::Auto])
                        .column_spacing(6.0)
                        .children((
                            StackPanel::new().spacing(4.0).children((
                                label(
                                    "Đang chỉnh sửa tin nhắn",
                                    11.5,
                                    Brush::Solid(palette.link),
                                    FontWeight::SEMI_BOLD,
                                ),
                                TextBox::new()
                                    .text(&ed.draft)
                                    .accepts_return(true)
                                    .text_wrapping(TextWrapping::Wrap)
                                    .on_text_changed(context.callback(|v: Rc<str>| {
                                        Message::RichMessage(Action::EditDraftChanged(
                                            v.to_string(),
                                        ))
                                    })),
                            )),
                            zalo_primary_button("Lưu", palette)
                                .grid_column(1)
                                .vertical_alignment(VerticalAlignment::Bottom)
                                .on_click(context.message(Message::RichMessage(
                                    Action::CommitEditMessage,
                                ))),
                            zalo_neutral_button("Hủy", palette)
                                .grid_column(2)
                                .vertical_alignment(VerticalAlignment::Bottom)
                                .on_click(context.message(Message::RichMessage(
                                    Action::CancelEditMessage,
                                ))),
                        )),
                )
                .into(),
        )
    }

    pub(super) fn render_translation_block(
        &self,
        msg_id: &str,
        palette: &Palette,
        context: &mut ViewContext<Self>,
    ) -> Option<View> {
        if self.rich.translating.contains(msg_id) {
            return Some(
                StackPanel::new()
                    .orientation(Orientation::Horizontal)
                    .spacing(5.0)
                    .margin(Thickness::new(0.0, 4.0, 0.0, 0.0))
                    .children((
                        ProgressRing::new()
                            .width(12.0)
                            .height(12.0)
                            .is_indeterminate(true)
                            .is_active(true),
                        label("Đang dịch...", 11.5, palette.secondary(), FontWeight::NORMAL),
                    ))
                    .into(),
            );
        }
        let translated = self.rich.translations.get(msg_id)?;
        let id_owned = msg_id.to_owned();
        Some(
            Border::new()
                .margin(Thickness::new(0.0, 4.0, 0.0, 0.0))
                .padding(Thickness::new(8.0, 5.0, 6.0, 5.0))
                .corner_radius(6.0)
                .background(palette.quote_bg)
                .content(
                    Grid::new()
                        .columns([GridLength::STAR, GridLength::Auto])
                        .column_spacing(6.0)
                        .children((
                            StackPanel::new().spacing(2.0).children((
                                label(
                                    "Bản dịch",
                                    10.5,
                                    Brush::Solid(palette.link),
                                    FontWeight::SEMI_BOLD,
                                ),
                                label(translated, 12.5, palette.primary(), FontWeight::NORMAL)
                                    .text_wrapping(TextWrapping::Wrap)
                                    .is_text_selection_enabled(true),
                            )),
                            zalo_icon_button(ZaloIcon::Close, 11.0, palette.text_secondary, palette)
                                .grid_column(1)
                                .width(22.0)
                                .height(22.0)
                                .padding(0.0)
                                .on_click(context.message(Message::RichMessage(
                                    Action::DismissTranslation(id_owned),
                                )))
                                .tooltip("Ẩn bản dịch"),
                        )),
                )
                .into(),
        )
    }

    pub(super) fn render_thread_security_badges(
        &self,
        thread: &Thread,
        palette: &Palette,
    ) -> Option<View> {
        let mut pills: Vec<View> = Vec::new();
        if !thread.is_group
            && crate::e2ee_manager::E2eeManager::global().is_peer_e2ee_enabled(&thread.id)
        {
            pills.push(
                Border::new()
                    .corner_radius(4.0)
                    .background(Brush::Solid(palette.accent_tonal_bg))
                    .padding(Thickness::new(6.0, 1.0, 6.0, 1.0))
                    .content(label(
                        "E2EE",
                        10.5,
                        Brush::Solid(palette.accent_tonal_text),
                        FontWeight::SEMI_BOLD,
                    ))
                    .into(),
            );
        }
        if let Some(vanish) = thread.vanish.as_ref().filter(|v| v.enabled()) {
            let label_text = format_vanish_duration(vanish.duration_sec);
            pills.push(
                Border::new()
                    .corner_radius(4.0)
                    .background(Brush::Solid(palette.danger_tonal_bg))
                    .padding(Thickness::new(6.0, 1.0, 6.0, 1.0))
                    .content(label(
                        &label_text,
                        10.5,
                        palette.danger_brush(),
                        FontWeight::SEMI_BOLD,
                    ))
                    .into(),
            );
        }
        if pills.is_empty() {
            None
        } else {
            Some(
                StackPanel::new()
                    .orientation(Orientation::Horizontal)
                    .spacing(4.0)
                    .children(pills)
                    .into(),
            )
        }
    }

    pub(super) fn render_rich_modals(
        &self,
        palette: &Palette,
        context: &mut ViewContext<Self>,
    ) -> Vec<View> {
        let mut out = Vec::new();
        if let Some(modal) = &self.rich.edit_history_modal {
            out.push(self.render_edit_history_modal(modal, palette, context));
        }
        if let Some((tid, msg_id)) = &self.rich.reactions_dialog {
            out.push(self.render_reactions_dialog_modal(tid, msg_id, palette, context));
        }
        out
    }

    fn render_edit_history_modal(
        &self,
        modal: &EditHistoryModal,
        palette: &Palette,
        context: &mut ViewContext<Self>,
    ) -> View {
        let mut rows: Vec<View> = vec![
            label(
                "Phiên bản hiện tại",
                12.0,
                Brush::Solid(palette.link),
                FontWeight::SEMI_BOLD,
            )
            .into(),
            Border::new()
                .corner_radius(6.0)
                .background(palette.quote_bg)
                .padding(Thickness::uniform(10.0))
                .content(
                    label(&modal.current_text, 13.0, palette.primary(), FontWeight::NORMAL)
                        .text_wrapping(TextWrapping::Wrap),
                )
                .into(),
        ];
        if modal.loading {
            rows.push(ProgressBar::new().is_indeterminate(true).into());
        } else if modal.records.is_empty() {
            rows.push(
                label(
                    "Chưa có phiên bản cũ nào được lưu trên thiết bị.",
                    12.5,
                    palette.secondary(),
                    FontWeight::NORMAL,
                )
                .into(),
            );
        } else {
            rows.push(
                label(
                    "Các phiên bản trước",
                    12.0,
                    palette.secondary(),
                    FontWeight::SEMI_BOLD,
                )
                .into(),
            );
            for rec in modal.records.iter().rev() {
                rows.push(
                    Border::new()
                        .corner_radius(6.0)
                        .border_brush(palette.border_subtle_brush())
                        .border_thickness(1.0)
                        .padding(Thickness::uniform(10.0))
                        .content(StackPanel::new().spacing(3.0).children((
                            label(
                                &crate::clock::message_time(rec.edited_at),
                                11.0,
                                palette.secondary(),
                                FontWeight::MEDIUM,
                            ),
                            label(&rec.old_text, 13.0, palette.primary(), FontWeight::NORMAL)
                                .text_wrapping(TextWrapping::Wrap),
                        )))
                        .into(),
                );
            }
        }
        let modal_w = (self.window_width - 32.0).max(280.0).min(460.0);
        let card = Border::new()
            .width(modal_w)
            .max_height((self.window_height - 80.0).clamp(220.0, 540.0))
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
                                        label(
                                            "Lịch sử chỉnh sửa",
                                            15.0,
                                            palette.primary(),
                                            FontWeight::SEMI_BOLD,
                                        )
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
                                        .on_click(context.message(Message::RichMessage(
                                            Action::CloseEditHistory,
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
                                    .content(StackPanel::new().spacing(8.0).children(rows)),
                            ),
                        Border::new()
                            .grid_row(2)
                            .border_brush(palette.border_subtle_brush())
                            .border_thickness(Thickness::new(0.0, 1.0, 0.0, 0.0))
                            .padding(Thickness::new(16.0, 10.0, 16.0, 10.0))
                            .content(
                                zalo_neutral_button("Đóng", palette)
                                    .horizontal_alignment(HorizontalAlignment::Right)
                                    .on_click(context.message(Message::RichMessage(
                                        Action::CloseEditHistory,
                                    ))),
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
                        Message::RichMessage(Action::CloseEditHistory)
                    })),
                card,
            ))
            .into()
    }

    fn render_reactions_dialog_modal(
        &self,
        tid: &str,
        msg_id: &str,
        palette: &Palette,
        context: &mut ViewContext<Self>,
    ) -> View {
        let mut rows: Vec<View> = Vec::new();
        if let Some(msg) = self
            .threads
            .iter()
            .find(|t| t.id == tid)
            .and_then(|t| t.messages.iter().find(|m| m.id == msg_id))
        {
            let mut entries: Vec<(String, u64)> = msg
                .reaction_summaries
                .iter()
                .map(|s| {
                    let emoji = if s.emoji.trim().is_empty() {
                        "•".to_owned()
                    } else {
                        s.emoji.trim().to_owned()
                    };
                    (emoji, s.count.max(1))
                })
                .collect();
            if entries.is_empty() {
                for r in &msg.reactions {
                    let key = r.trim();
                    if key.is_empty() {
                        continue;
                    }
                    if let Some(pos) = entries.iter().position(|(k, _)| k == key) {
                        entries[pos].1 = entries[pos].1.saturating_add(1);
                    } else {
                        entries.push((key.to_owned(), 1));
                    }
                }
            }
            if entries.is_empty() {
                rows.push(
                    label(
                        "Chưa có biểu tượng cảm xúc nào.",
                        12.5,
                        palette.secondary(),
                        FontWeight::NORMAL,
                    )
                    .into(),
                );
            } else {
                let mut by_reactor: HashMap<String, Vec<String>> = HashMap::new();
                for (icon, count) in entries {
                    rows.push(
                        Grid::new()
                            .columns([GridLength::Auto, GridLength::STAR, GridLength::Auto])
                            .column_spacing(8.0)
                            .children((
                                label(&icon, 16.0, palette.primary(), FontWeight::NORMAL),
                                label(
                                    &format!("Biểu cảm {icon}"),
                                    13.0,
                                    palette.primary(),
                                    FontWeight::MEDIUM,
                                )
                                .grid_column(1)
                                .vertical_alignment(VerticalAlignment::Center),
                                label(
                                    &count.to_string(),
                                    13.0,
                                    palette.secondary(),
                                    FontWeight::SEMI_BOLD,
                                )
                                .grid_column(2)
                                .vertical_alignment(VerticalAlignment::Center),
                            ))
                            .into(),
                    );
                }
                for summary in &msg.reaction_summaries {
                    let icon = if summary.emoji.trim().is_empty() {
                        "•"
                    } else {
                        summary.emoji.trim()
                    };
                    if summary.reactor_counts.is_empty() {
                        for uid in &summary.reactor_ids {
                            by_reactor
                                .entry(uid.clone())
                                .or_default()
                                .push(icon.to_owned());
                        }
                    } else {
                        for uid in summary.reactor_counts.keys() {
                            by_reactor
                                .entry(uid.clone())
                                .or_default()
                                .push(icon.to_owned());
                        }
                    }
                }
                if !by_reactor.is_empty() {
                    rows.push(
                        Border::new()
                            .height(1.0)
                            .background(palette.border_subtle_brush())
                            .margin(Thickness::new(0.0, 4.0, 0.0, 4.0))
                            .into(),
                    );
                    let thread = self.threads.iter().find(|t| t.id == tid);
                    for (uid, icons) in by_reactor {
                        let name = if uid == "0" || uid == self.user_uin {
                            if self.user_name.is_empty() {
                                "Bạn".to_owned()
                            } else {
                                self.user_name.clone()
                            }
                        } else if let Some(m) = thread
                            .and_then(|t| t.presentation.members.iter().find(|m| m.id == uid))
                        {
                            m.name.clone()
                        } else {
                            self.threads
                                .iter()
                                .find(|t| !t.is_group && t.id == uid)
                                .map(|t| t.name.clone())
                                .unwrap_or_else(|| "Người dùng Zalo".into())
                        };
                        let icon_str = icons.join(" ");
                        rows.push(
                            Grid::new()
                                .columns([GridLength::STAR, GridLength::Auto])
                                .column_spacing(8.0)
                                .children((
                                    label(&name, 13.0, palette.primary(), FontWeight::NORMAL)
                                        .max_lines(1)
                                        .text_trimming(TextTrimming::CharacterEllipsis),
                                    label(&icon_str, 14.0, palette.primary(), FontWeight::NORMAL)
                                        .grid_column(1),
                                ))
                                .into(),
                        );
                    }
                }
            }
        }
        let modal_w = (self.window_width - 32.0).max(280.0).min(380.0);
        let card = Border::new()
            .width(modal_w)
            .max_height((self.window_height - 80.0).clamp(220.0, 480.0))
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
                                        label(
                                            "Ai đã thả cảm xúc",
                                            15.0,
                                            palette.primary(),
                                            FontWeight::SEMI_BOLD,
                                        )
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
                                        .on_click(context.message(Message::RichMessage(
                                            Action::CloseReactionsDialog,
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
                                    .content(StackPanel::new().spacing(6.0).children(rows)),
                            ),
                        Border::new()
                            .grid_row(2)
                            .border_brush(palette.border_subtle_brush())
                            .border_thickness(Thickness::new(0.0, 1.0, 0.0, 0.0))
                            .padding(Thickness::new(16.0, 10.0, 16.0, 10.0))
                            .content(
                                zalo_neutral_button("Đóng", palette)
                                    .horizontal_alignment(HorizontalAlignment::Right)
                                    .on_click(context.message(Message::RichMessage(
                                        Action::CloseReactionsDialog,
                                    ))),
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
                        Message::RichMessage(Action::CloseReactionsDialog)
                    })),
                card,
            ))
            .into()
    }
    pub(super) fn render_photo_album_grid(
        &self,
        photos: &[&ChatMessage],
        max_w: f64,
        palette: &Palette,
        context: &mut ViewContext<Self>,
    ) -> View {
        let count = photos.len();
        let cols = crate::photo_album_layout::album_columns(count).max(1);
        let plan = crate::photo_album_layout::album_row_plan(count, cols);
        let grid_w = f64::from(crate::photo_album_layout::album_grid_width(
            count,
            max_w.max(180.0) as f32,
        ))
        .min(max_w.max(180.0));
        let mut cursor = 0usize;
        let mut rows: Vec<View> = Vec::new();
        let mut album_items: Vec<(String, String)> = Vec::new();
        for row_cols in plan {
            let mut cells: Vec<View> = Vec::new();
            let col_count = row_cols.max(1);
            let h = f64::from(crate::photo_album_layout::row_height(
                col_count,
                grid_w as f32,
            ))
            .clamp(72.0, 220.0);
            for col_idx in 0..col_count {
                let Some(msg) = photos.get(cursor) else {
                    break;
                };
                cursor += 1;
                if let Some(url) = crate::gui::winui_bridge::photo_download_url(msg) {
                    let fname = msg
                        .link_title
                        .clone()
                        .unwrap_or_else(|| format!("photo_{cursor}.jpg"));
                    album_items.push((url, fname));
                }
                let thumb: View = if let Some(url) = crate::gui::winui_bridge::photo_url(msg) {
                    let key = crate::gui::thumb_cache_key(&url);
                    if let Some(img) = self.images.get(&key) {
                        Image::new()
                            .source_data(img.clone())
                            .height(h)
                            .horizontal_alignment(HorizontalAlignment::Stretch)
                            .stretch(Stretch::UniformToFill)
                            .is_hit_test_visible(false)
                            .into()
                    } else {
                        Border::new()
                            .height(h)
                            .background(palette.quote_bg)
                            .into()
                    }
                } else {
                    Border::new()
                        .height(h)
                        .background(palette.quote_bg)
                        .into()
                };
                cells.push(
                    Button::new()
                        .grid_column(col_idx as i32)
                        .style(ButtonStyle::Subtle)
                        .resource_overrides(zalo_subtle_resources(palette))
                        .padding(0.0)
                        .min_width(0.0)
                        .min_height(0.0)
                        .horizontal_alignment(HorizontalAlignment::Stretch)
                        .horizontal_content_alignment(HorizontalAlignment::Stretch)
                        .on_click(context.message(Message::OpenPhoto(msg.id.clone())))
                        .content(Border::new().corner_radius(4.0).content(thumb))
                        .into(),
                );
            }
            rows.push(
                Grid::new()
                    .columns(vec![GridLength::STAR; col_count])
                    .column_spacing(3.0)
                    .children(cells)
                    .into(),
            );
        }
        let album_key = photos
            .first()
            .map(|m| format!("album_{}", m.id))
            .unwrap_or_else(|| "album".into());
        let saving = self.rich.album_saving.contains(&album_key);
        let save_btn = zalo_neutral_button(
            if saving {
                "Đang lưu..."
            } else {
                "Lưu album"
            },
            palette,
        )
        .padding(Thickness::new(8.0, 3.0, 8.0, 3.0))
        .horizontal_alignment(HorizontalAlignment::Right)
        .is_enabled(!saving && !album_items.is_empty())
        .on_click(context.message(Message::RichMessage(Action::SaveAlbum {
            album_key,
            items: album_items,
        })));
        StackPanel::new()
            .width(grid_w)
            .spacing(4.0)
            .children((
                StackPanel::new().spacing(3.0).children(rows),
                Grid::new()
                    .columns([GridLength::STAR, GridLength::Auto])
                    .children((
                        label(
                            &format!("Album {count} ảnh"),
                            11.5,
                            palette.secondary(),
                            FontWeight::MEDIUM,
                        )
                        .vertical_alignment(VerticalAlignment::Center),
                        save_btn.grid_column(1),
                    )),
            ))
            .into()
    }
}

pub(super) fn format_vanish_duration(secs: i64) -> String {
    if secs >= 86400 {
        format!("Tự xóa {}n", secs / 86400)
    } else if secs >= 3600 {
        format!("Tự xóa {}g", secs / 3600)
    } else if secs >= 60 {
        format!("Tự xóa {}p", secs / 60)
    } else {
        format!("Tự xóa {secs}s")
    }
}
