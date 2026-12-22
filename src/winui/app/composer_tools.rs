use std::cell::Cell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::time::Duration;

use windows_reactor::*;

use crate::chat::{
    BankAccountItem, BankInfo, CreatePollRequest, GifItem, QuickMessageItem, StickerItem,
    StickerPackInfo, Thread,
};
use crate::gui::WorkerCmd;
use crate::scheduler::{parse_custom_schedule_input, SchedulePreset};
use crate::winui::{
    apply_composer_format, filter_quick_messages, format_bank_card_message, validate_poll_inputs,
    ComposerFormatKind,
};

use super::super::util::{now_unix, Palette};
use super::assets::{self, ZaloIcon};
use super::chat_tools_ui;
use super::views::{
    label, zalo_icon_button, zalo_neutral_button, zalo_primary_button, zalo_subtle_resources,
};
use super::{BannerKind, Message, WinUiApp};

const MAX_STICKER_SUGGESTIONS: usize = 16;
const STICKER_SUGGESTION_DEBOUNCE: Duration = Duration::from_millis(160);

#[derive(Default)]
struct StickerSuggestions {
    query: String,
    presets: Vec<StickerItem>,
    cache: HashMap<String, Vec<StickerItem>>,
    pending: HashSet<String>,
    timer: Option<ComponentTimer>,
}

fn suggestion_query(text: &str) -> Option<String> {
    let trimmed = text.trim();
    if trimmed.is_empty()
        || trimmed.starts_with(['#', '@', '/'])
        || trimmed.chars().take(33).count() > 32
        || text.contains(['\n', '\r'])
        || trimmed.split_whitespace().count() > 5
        || trimmed.contains("://")
    {
        return None;
    }
    if trimmed.chars().any(char::is_alphabetic) {
        let keyword = crate::chat::normalize_sticker_keyword(trimmed);
        if keyword.chars().count() < 2
            || keyword.starts_with("www.")
            || [".com", ".vn", ".net"]
                .iter()
                .any(|part| keyword.contains(part))
            || keyword.chars().filter(char::is_ascii_digit).count() > 2
        {
            return None;
        }
        Some(keyword)
    } else {
        crate::gui::stickers::instant_contextual_stickers(trimmed)
            .map(|(keyword, _)| keyword.to_owned())
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::winui) enum PickerTab {
    Sticker,
    Emoji,
    Gif,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::winui) enum Popover {
    StickerEmoji(PickerTab),
    MoreMenu,
    QuickMessages,
    BankCard,
    ContactCard,
    CreatePoll,
    CreateReminder,
    CreateNote,
}

pub(super) struct State {
    pub(super) open: Option<Popover>,
    pub(super) format_bar_open: bool,
    pub(super) emoji_category: usize,
    pub(super) sticker_search: String,
    pub(super) sticker_active_query: String,
    pub(super) sticker_packs: Vec<StickerPackInfo>,
    pub(super) sticker_packs_requested: bool,
    pub(super) sticker_loading: bool,
    pub(super) selected_pack_id: Option<u64>,
    pub(super) pack_items: std::collections::HashMap<u64, Vec<StickerItem>>,
    pub(super) search_results: Vec<StickerItem>,
    pub(super) recent_stickers: Vec<StickerItem>,
    pub(super) sticker_grid_cols: usize,
    pub(super) sticker_recent_tab: bool,
    pub(super) recorder: Option<crate::audio::VoiceRecorder>,
    pub(super) link_preview: Option<crate::chat::LinkMetadata>,
    pub(super) last_preview_url: String,
    pub(super) send_hd_original: bool,
    pub(super) mention_cursor: usize,
    pub(super) quick_reply_cursor: usize,
    sticker_suggestions: StickerSuggestions,
    pub(super) gif_search: String,
    pub(super) gif_active_query: String,
    pub(super) gif_trending: Vec<GifItem>,
    pub(super) gif_search_results: Vec<GifItem>,
    pub(super) gif_trending_requested: bool,
    pub(super) gif_loading: bool,
    pub(super) gif_subtab: u8,
    pub(super) pack_strip_ref: ElementRef<ScrollView>,
    pub(super) pack_strip_metrics: Rc<Cell<ScrollViewMetrics>>,
    _pack_strip_obs: ElementObservation,
    pub(super) quick_messages: Vec<QuickMessageItem>,
    pub(super) quick_loaded: bool,
    pub(super) quick_search: String,
    pub(super) quick_add_open: bool,
    pub(super) quick_new_keyword: String,
    pub(super) quick_new_message: String,
    pub(super) bank_accounts: Vec<BankAccountItem>,
    pub(super) banks: Vec<BankInfo>,
    pub(super) bank_loaded: bool,
    pub(super) bank_add_open: bool,
    pub(super) bank_new_bin: String,
    pub(super) bank_new_name: String,
    pub(super) bank_new_number: String,
    pub(super) bank_new_holder: String,
    pub(super) contact_search: String,
    pub(super) poll_question: String,
    pub(super) poll_options: Vec<String>,
    pub(super) poll_multi: bool,
    pub(super) poll_allow_add: bool,
    pub(super) poll_anonymous: bool,
    pub(super) poll_pin: bool,
    pub(super) reminder_title: String,
    pub(super) reminder_when: String,
    pub(super) reminder_preset: Option<SchedulePreset>,
    pub(super) reminder_repeat: i32,
    pub(super) reminder_pin: bool,
    pub(super) note_title: String,
    pub(super) note_pin: bool,
    pub(super) busy: bool,
}

impl Default for State {
    fn default() -> Self {
        let banks = crate::chat::default_vn_banks();
        let default_bin = banks.first().map(|b| b.bin.clone()).unwrap_or_default();
        let default_name = banks
            .first()
            .map(|b| b.short_name.clone())
            .unwrap_or_default();
        let pack_strip_ref = ElementRef::<ScrollView>::new();
        let pack_strip_metrics = Rc::new(Cell::new(ScrollViewMetrics::default()));
        let obs_metrics = Rc::clone(&pack_strip_metrics);
        let pack_strip_obs = pack_strip_ref.observe_view(move |metrics| {
            obs_metrics.set(metrics);
        });
        Self {
            open: None,
            format_bar_open: false,
            emoji_category: 0,
            sticker_search: String::new(),
            sticker_active_query: String::new(),
            sticker_suggestions: StickerSuggestions::default(),
            sticker_packs: Vec::new(),
            sticker_packs_requested: false,
            sticker_loading: false,
            selected_pack_id: None,
            pack_items: std::collections::HashMap::new(),
            search_results: Vec::new(),
            recent_stickers: Vec::new(),
            sticker_grid_cols: 4,
            sticker_recent_tab: false,
            recorder: None,
            link_preview: None,
            last_preview_url: String::new(),
            send_hd_original: true,
            mention_cursor: 0,
            quick_reply_cursor: 0,
            gif_search: String::new(),
            gif_active_query: String::new(),
            gif_trending: Vec::new(),
            gif_search_results: Vec::new(),
            gif_trending_requested: false,
            gif_loading: false,
            gif_subtab: 0,
            pack_strip_ref,
            pack_strip_metrics,
            _pack_strip_obs: pack_strip_obs,
            quick_messages: Vec::new(),
            quick_loaded: false,
            quick_search: String::new(),
            quick_add_open: false,
            quick_new_keyword: String::new(),
            quick_new_message: String::new(),
            bank_accounts: Vec::new(),
            banks,
            bank_loaded: false,
            bank_add_open: false,
            bank_new_bin: default_bin,
            bank_new_name: default_name,
            bank_new_number: String::new(),
            bank_new_holder: String::new(),
            contact_search: String::new(),
            poll_question: String::new(),
            poll_options: vec![String::new(), String::new()],
            poll_multi: true,
            poll_allow_add: true,
            poll_anonymous: false,
            poll_pin: false,
            reminder_title: String::new(),
            reminder_when: String::new(),
            reminder_preset: Some(SchedulePreset::In15Minutes),
            reminder_repeat: 0,
            reminder_pin: false,
            note_title: String::new(),
            note_pin: false,
            busy: false,
        }
    }
}

impl State {
    pub(super) fn close_all(&mut self) {
        self.open = None;
        self.busy = false;
    }

    pub(super) fn is_modal_open(&self) -> bool {
        matches!(
            self.open,
            Some(
                Popover::ContactCard
                    | Popover::CreatePoll
                    | Popover::CreateReminder
                    | Popover::CreateNote
            )
        )
    }
}

#[derive(Clone)]
pub(in crate::winui) enum Action {
    TogglePopover(Popover),
    SwitchPickerTab(PickerTab),
    Close,
    ToggleFormatBar,
    ApplyFormat(ComposerFormatKind),
    SelectEmojiCategory(usize),
    InsertEmoji(String),
    StickerSearchChanged(String),
    SubmitStickerSearch,
    ClearStickerSearch,
    SelectStickerPack(u64, String),
    ScrollStickerPacks(i32),
    SendSticker {
        sticker_id: u64,
        cate_id: u64,
        sticker_type: u32,
    },
    SendSuggestedSticker {
        thread_id: String,
        draft: String,
        epoch: u64,
        sticker_id: u64,
        cate_id: u64,
        sticker_type: u32,
    },
    GifSearchChanged(String),
    SubmitGifSearch,
    ClearGifSearch,
    SelectGifSubtab(u8),
    SendGif(GifItem),
    QuickSearchChanged(String),
    InsertQuickMessage(String),
    ToggleQuickAdd,
    QuickNewKeyword(String),
    QuickNewMessage(String),
    SaveQuickMessage,
    DeleteQuickMessage(i64, i64),
    ToggleBankAdd,
    SelectBank(String, String),
    BankNewNumber(String),
    BankNewHolder(String),
    SaveBankAccount,
    DeleteBankAccount(i64, i64),
    SendBankAccount(BankAccountItem),
    ContactSearchChanged(String),
    SendContactCard(String, String),
    PollQuestionChanged(String),
    PollOptionChanged(usize, String),
    PollAddOption,
    PollRemoveOption(usize),
    PollToggleMulti,
    PollToggleAllowAdd,
    PollToggleAnonymous,
    PollTogglePin,
    SubmitPoll,
    ReminderTitleChanged(String),
    ReminderWhenChanged(String),
    ReminderSelectPreset(SchedulePreset),
    ReminderSelectRepeat(i32),
    ReminderTogglePin,
    SubmitReminder,
    NoteTitleChanged(String),
    NoteTogglePin,
    SubmitNote,
    StartVoiceRecord,
    StopSendVoiceRecord,
    CancelVoiceRecord,
    TriggerScreenshot,
    AttachFolder,
    ToggleSendHd,
    DismissLinkPreview,
    ToggleStickerGridCols,
    ToggleStickerRecentTab,
}

const EMOJI_CATEGORY_TABS: [(ZaloIcon, &str); 9] = [
    (ZaloIcon::EmojiCatZ, "Cổ điển"),
    (ZaloIcon::EmojiCatPeople, "Cảm xúc"),
    (ZaloIcon::EmojiCatNature, "Thiên nhiên"),
    (ZaloIcon::EmojiCatFood, "Ẩm thực"),
    (ZaloIcon::EmojiCatActivity, "Hoạt động"),
    (ZaloIcon::EmojiCatTravel, "Du lịch"),
    (ZaloIcon::EmojiCatObjects, "Đồ vật"),
    (ZaloIcon::EmojiCatSymbols, "Biểu tượng"),
    (ZaloIcon::EmojiCatFlags, "Cờ"),
];

impl WinUiApp {
    fn can_suggest_stickers(&self) -> bool {
        !self.composer_text.is_empty()
            && self.settings.suggest_stickers_while_typing
            && self.settings.enable_sticker_keyword_search
            && self.is_logged_in
            && !self.app_locked
            && !self.account_switch_in_flight
            && !self.settings_open
            && self.social.workspace == super::social::Workspace::Chat
            && self.composer_tools.open.is_none()
            && self.replying_to.is_none()
            && self.pending_attachments.is_empty()
            && self.selected_thread().is_some_and(|thread| {
                !thread.is_group
                    || (thread.presentation.posting_restricted != Some(true)
                        && crate::winui::active_mention_query(&self.composer_text).is_none())
            })
    }

    pub(super) fn sync_sticker_suggestions(&mut self, context: &ComponentContext<Self>) {
        let keyword = if self.can_suggest_stickers() {
            suggestion_query(&self.composer_text).unwrap_or_default()
        } else {
            String::new()
        };
        let state = &mut self.composer_tools.sticker_suggestions;
        if state.query == keyword {
            return;
        }
        state.timer = None;
        state.query.clone_from(&keyword);
        state.presets.clear();
        if keyword.is_empty() {
            return;
        }
        state.presets = crate::gui::stickers::instant_contextual_stickers(&self.composer_text)
            .map(|(_, items)| items)
            .unwrap_or_default();
        if !state.cache.contains_key(&keyword) && !state.pending.contains(&keyword) {
            state.timer = Some(
                context.set_local_timeout(STICKER_SUGGESTION_DEBOUNCE, move || {
                    Message::RequestStickerSuggestions(keyword)
                }),
            );
        }
        let items = self.suggested_stickers();
        self.queue_picker_sticker_thumbs(&items);
    }

    pub(super) fn request_sticker_suggestions(&mut self, keyword: String) {
        let state = &mut self.composer_tools.sticker_suggestions;
        if keyword != state.query
            || state.cache.contains_key(&keyword)
            || state.pending.contains(&keyword)
        {
            return;
        }
        state.timer = None;
        if Self::send_worker(WorkerCmd::SuggestComposerStickers {
            keyword: keyword.clone(),
        }) {
            state.pending.insert(keyword);
        }
    }

    pub(super) fn finish_sticker_suggestions(&mut self, keyword: String, items: Vec<StickerItem>) {
        let state = &mut self.composer_tools.sticker_suggestions;
        if !state.pending.remove(&keyword) {
            return;
        }
        let is_current_query = keyword == state.query;
        state.cache.insert(keyword, items);
        crate::mem_compact::cap_hash_map(&mut state.cache, 48, Some(&state.query));
        if is_current_query {
            let items = self.suggested_stickers();
            self.queue_picker_sticker_thumbs(&items);
        }
    }

    pub(super) fn suggested_stickers(&self) -> Vec<StickerItem> {
        let state = &self.composer_tools.sticker_suggestions;
        if state.query.is_empty() {
            return Vec::new();
        }
        let mut seen = HashSet::new();
        state
            .cache
            .get(&state.query)
            .into_iter()
            .flatten()
            .chain(&state.presets)
            .filter(|item| {
                let key = format!("stk_{}_{}", item.cate_id, item.sticker_id);
                (self.images.contains_key(&key) || !self.failed_images.contains(&key))
                    && seen.insert((item.cate_id, item.sticker_id))
            })
            .take(MAX_STICKER_SUGGESTIONS)
            .cloned()
            .collect()
    }

    fn record_recent_sticker(&mut self, sticker_id: u64, cate_id: u64, sticker_type: u32) {
        let existing = self
            .composer_tools
            .pack_items
            .get(&cate_id)
            .and_then(|items| items.iter().find(|it| it.sticker_id == sticker_id))
            .or_else(|| {
                self.composer_tools
                    .search_results
                    .iter()
                    .find(|it| it.cate_id == cate_id && it.sticker_id == sticker_id)
            })
            .or_else(|| {
                self.composer_tools
                    .recent_stickers
                    .iter()
                    .find(|it| it.cate_id == cate_id && it.sticker_id == sticker_id)
            })
            .cloned();
        let entry = existing.unwrap_or_else(|| StickerItem {
            sticker_id,
            cate_id,
            sticker_type,
            ..Default::default()
        });
        self.composer_tools
            .recent_stickers
            .retain(|it| !(it.cate_id == cate_id && it.sticker_id == sticker_id));
        self.composer_tools.recent_stickers.insert(0, entry);
        self.composer_tools.recent_stickers.truncate(24);
    }

    fn send_sticker(&mut self, sticker_id: u64, cate_id: u64, sticker_type: u32) -> bool {
        let Some(thread) = self.selected_thread() else {
            return false;
        };
        if !Self::send_worker(WorkerCmd::SendSticker {
            to_id: thread.id.clone(),
            sticker_id,
            cate_id,
            sticker_type,
            is_group: thread.is_group,
        }) {
            self.set_banner(BannerKind::Error, "Không thể gửi nhãn dán lúc này.");
            return false;
        }
        self.record_recent_sticker(sticker_id, cate_id, sticker_type);
        self.composer_tools.open = None;
        self.status_msg = "Đang gửi nhãn dán...".into();
        true
    }

    pub(super) fn render_sticker_suggestions(
        &self,
        palette: &Palette,
        context: &mut ViewContext<Self>,
    ) -> Option<View> {
        if self.composer_tools.open.is_some() {
            return None;
        }
        let thread_id = self.selected_thread_id.as_ref()?;
        let items = self.suggested_stickers();
        if items.is_empty() {
            return None;
        }
        let subtle = zalo_subtle_resources(palette);
        let tiles: Vec<_> = items
            .into_iter()
            .map(|item| {
                let key = format!("stk_{}_{}", item.cate_id, item.sticker_id);
                let thumb: View = match self.images.get(&key) {
                    Some(encoded) => Image::new()
                        .source_data(encoded.clone())
                        .width(64.0)
                        .height(64.0)
                        .stretch(Stretch::Uniform)
                        .is_hit_test_visible(false)
                        .into(),
                    None => assets::zalo_icon(ZaloIcon::Sticker, palette.text_secondary, 24.0),
                };
                let title = if item.label.trim().is_empty() {
                    "Gửi nhãn dán"
                } else {
                    &item.label
                };
                let button = Button::new()
                    .style(ButtonStyle::Subtle)
                    .resource_overrides(subtle.clone())
                    .width(76.0)
                    .height(72.0)
                    .padding(4.0)
                    .automation_name(title)
                    .content(thumb)
                    .on_click(context.message(Message::ComposerTool(
                        Action::SendSuggestedSticker {
                            thread_id: thread_id.clone(),
                            draft: self.composer_text.clone(),
                            epoch: self.active_account_epoch,
                            sticker_id: item.sticker_id,
                            cate_id: item.cate_id,
                            sticker_type: item.sticker_type,
                        },
                    )))
                    .tooltip(title);
                keyed(
                    key,
                    Border::new()
                        .pointer_cursor(InputSystemCursorShape::Hand)
                        .allow_focus_on_interaction(false)
                        .content(button),
                )
            })
            .collect();
        Some(
            Border::new()
                .horizontal_alignment(HorizontalAlignment::Stretch)
                .vertical_alignment(VerticalAlignment::Bottom)
                .height(86.0)
                .background(palette.header())
                .border_brush(palette.border_brush())
                .border_thickness(Thickness::new(0.0, 1.0, 0.0, 0.0))
                .allow_focus_on_interaction(false)
                .content(
                    ScrollView::new()
                        .automation_name("Nhãn dán gợi ý")
                        .content_orientation(ScrollingContentOrientation::Horizontal)
                        .horizontal_scroll_bar_visibility(ScrollingScrollBarVisibility::Auto)
                        .vertical_scroll_bar_visibility(ScrollingScrollBarVisibility::Hidden)
                        .content(
                            Border::new()
                                .padding(Thickness::new(8.0, 5.0, 8.0, 8.0))
                                .content(
                                    StackPanel::new()
                                        .orientation(Orientation::Horizontal)
                                        .spacing(4.0)
                                        .keyed_children(tiles),
                                ),
                        ),
                )
                .into(),
        )
    }

    pub(super) fn update_composer_tool(&mut self, action: Action) {
        if self.app_locked || !self.is_logged_in {
            return;
        }
        match action {
            Action::TogglePopover(target) => {
                if self.composer_tools.open == Some(target) {
                    self.composer_tools.open = None;
                    return;
                }
                if matches!(target, Popover::CreatePoll)
                    && self.selected_thread().is_some_and(|t| !t.is_group)
                {
                    self.set_banner(BannerKind::Warning, "Chỉ hỗ trợ tạo bình chọn trong nhóm.");
                    return;
                }
                self.composer_tools.open = Some(target);
                self.composer_tools.busy = false;
                match target {
                    Popover::StickerEmoji(PickerTab::Sticker) => self.ensure_sticker_store_loaded(),
                    Popover::StickerEmoji(PickerTab::Gif) => self.ensure_gif_trending_loaded(),
                    Popover::QuickMessages => {
                        if !self.composer_tools.quick_loaded {
                            let _ = Self::send_worker(WorkerCmd::LoadQuickMessages);
                        }
                    }
                    Popover::BankCard => {
                        if !self.composer_tools.bank_loaded {
                            let _ = Self::send_worker(WorkerCmd::LoadBankAccounts);
                        }
                    }
                    Popover::ContactCard => {
                        self.composer_tools.contact_search.clear();
                    }
                    Popover::CreatePoll => {
                        self.composer_tools.poll_question.clear();
                        self.composer_tools.poll_options = vec![String::new(), String::new()];
                        self.composer_tools.poll_multi = true;
                        self.composer_tools.poll_allow_add = true;
                        self.composer_tools.poll_anonymous = false;
                        self.composer_tools.poll_pin = false;
                    }
                    Popover::CreateReminder => {
                        self.composer_tools.reminder_title.clear();
                        self.composer_tools.reminder_when.clear();
                        self.composer_tools.reminder_preset = Some(SchedulePreset::In15Minutes);
                        self.composer_tools.reminder_repeat = 0;
                        self.composer_tools.reminder_pin = false;
                    }
                    Popover::CreateNote => {
                        self.composer_tools.note_title.clear();
                        self.composer_tools.note_pin = false;
                    }
                    _ => {}
                }
            }
            Action::SwitchPickerTab(tab) => {
                self.composer_tools.open = Some(Popover::StickerEmoji(tab));
                match tab {
                    PickerTab::Sticker => self.ensure_sticker_store_loaded(),
                    PickerTab::Gif => self.ensure_gif_trending_loaded(),
                    PickerTab::Emoji => {}
                }
            }
            Action::Close => {
                self.composer_tools.close_all();
                self.focus_reply_composer = true;
            }
            Action::ToggleFormatBar => {
                self.composer_tools.format_bar_open = !self.composer_tools.format_bar_open;
            }
            Action::ApplyFormat(kind) => {
                self.composer_text = apply_composer_format(&self.composer_text, kind);
                self.focus_reply_composer = true;
            }
            Action::SelectEmojiCategory(idx) => {
                self.composer_tools.emoji_category =
                    idx.min(EMOJI_CATEGORY_TABS.len().saturating_sub(1));
            }
            Action::InsertEmoji(em) => {
                self.composer_text.push_str(&em);
                self.focus_reply_composer = true;
            }
            Action::StickerSearchChanged(val) => {
                self.composer_tools.sticker_search = val;
            }
            Action::SubmitStickerSearch => {
                let q = self.composer_tools.sticker_search.trim().to_string();
                if q.is_empty() {
                    self.composer_tools.sticker_active_query.clear();
                    self.composer_tools.search_results.clear();
                    return;
                }
                self.composer_tools.sticker_active_query = q.clone();
                self.composer_tools.sticker_loading = true;
                let _ = Self::send_worker(WorkerCmd::SearchStickers { keyword: q });
            }
            Action::ClearStickerSearch => {
                self.composer_tools.sticker_search.clear();
                self.composer_tools.sticker_active_query.clear();
                self.composer_tools.search_results.clear();
            }
            Action::SelectStickerPack(cate_id, name) => {
                self.composer_tools.sticker_recent_tab = false;
                self.composer_tools.selected_pack_id = Some(cate_id);
                self.composer_tools.sticker_active_query.clear();
                if !self.composer_tools.pack_items.contains_key(&cate_id) {
                    self.composer_tools.sticker_loading = true;
                    let _ = Self::send_worker(WorkerCmd::FetchStickerPack { cate_id, name });
                } else if let Some(items) = self.composer_tools.pack_items.get(&cate_id).cloned() {
                    self.queue_picker_sticker_thumbs(&items);
                }
            }
            Action::ScrollStickerPacks(dir) => {
                let metrics = self.composer_tools.pack_strip_metrics.get();
                let step = (metrics.viewport_width * 0.72).max(160.0);
                let max_x = (metrics.extent_width - metrics.viewport_width).max(0.0);
                let target = (metrics.horizontal_offset + f64::from(dir) * step)
                    .max(0.0)
                    .min(max_x);
                let animate = !crate::winui::prefers_reduced_motion();
                let _ = self.composer_tools.pack_strip_ref.request_scroll_to(
                    target,
                    0.0,
                    animate,
                    |_| {},
                );
            }
            Action::SendSticker {
                sticker_id,
                cate_id,
                sticker_type,
            } => {
                self.send_sticker(sticker_id, cate_id, sticker_type);
            }
            Action::SendSuggestedSticker {
                thread_id,
                draft,
                epoch,
                sticker_id,
                cate_id,
                sticker_type,
            } => {
                if self.is_current_account(&self.user_uin, epoch)
                    && self.selected_thread_id.as_deref() == Some(thread_id.as_str())
                    && self.composer_text == draft
                    && self.can_suggest_stickers()
                    && self.send_sticker(sticker_id, cate_id, sticker_type)
                {
                    self.composer_text.clear();
                    self.focus_reply_composer = true;
                }
            }
            Action::GifSearchChanged(val) => {
                self.composer_tools.gif_search = val;
            }
            Action::SubmitGifSearch => {
                let q = self.composer_tools.gif_search.trim().to_string();
                if q.is_empty() {
                    self.composer_tools.gif_active_query.clear();
                    self.composer_tools.gif_search_results.clear();
                    return;
                }
                self.composer_tools.gif_active_query = q.clone();
                self.composer_tools.gif_loading = true;
                let _ = Self::send_worker(WorkerCmd::SearchGifs { keyword: q });
            }
            Action::ClearGifSearch => {
                self.composer_tools.gif_search.clear();
                self.composer_tools.gif_active_query.clear();
                self.composer_tools.gif_search_results.clear();
            }
            Action::SelectGifSubtab(idx) => {
                self.composer_tools.gif_subtab = idx;
                self.composer_tools.gif_active_query.clear();
                if idx == 1 {
                    let ami = Self::local_ami_gif_items();
                    self.queue_gif_thumbs(&ami);
                } else {
                    self.ensure_gif_trending_loaded();
                }
            }
            Action::SendGif(gif) => {
                let Some(thread) = self.selected_thread() else {
                    return;
                };
                let to_id = thread.id.clone();
                let is_group = thread.is_group;
                if Self::send_worker(WorkerCmd::SendGif {
                    to_id,
                    is_group,
                    gif,
                }) {
                    self.composer_tools.open = None;
                    self.status_msg = "Đang gửi ảnh động GIF...".into();
                } else {
                    self.set_banner(BannerKind::Error, "Không thể gửi ảnh động GIF lúc này.");
                }
            }
            Action::QuickSearchChanged(val) => {
                self.composer_tools.quick_search = val;
            }
            Action::InsertQuickMessage(text) => {
                if self.composer_text.trim().is_empty()
                    || self.composer_text.trim_start().starts_with('/')
                {
                    self.composer_text = text;
                } else {
                    self.composer_text.push(' ');
                    self.composer_text.push_str(&text);
                }
                self.composer_tools.open = None;
                self.focus_reply_composer = true;
            }
            Action::ToggleQuickAdd => {
                self.composer_tools.quick_add_open = !self.composer_tools.quick_add_open;
            }
            Action::QuickNewKeyword(val) => {
                self.composer_tools.quick_new_keyword = val;
            }
            Action::QuickNewMessage(val) => {
                self.composer_tools.quick_new_message = val;
            }
            Action::SaveQuickMessage => {
                let kw = self
                    .composer_tools
                    .quick_new_keyword
                    .trim()
                    .trim_start_matches('/')
                    .to_string();
                let msg = self.composer_tools.quick_new_message.trim().to_string();
                if kw.is_empty() || msg.is_empty() {
                    self.set_banner(
                        BannerKind::Warning,
                        "Vui lòng nhập đầy đủ phím tắt và nội dung.",
                    );
                    return;
                }
                self.composer_tools.busy = true;
                if Self::send_worker(WorkerCmd::CreateQuickMessage {
                    keyword: kw,
                    message: msg,
                }) {
                    self.composer_tools.quick_new_keyword.clear();
                    self.composer_tools.quick_new_message.clear();
                    self.composer_tools.quick_add_open = false;
                } else {
                    self.composer_tools.busy = false;
                }
            }
            Action::DeleteQuickMessage(id, remote_id) => {
                let _ = Self::send_worker(WorkerCmd::DeleteQuickMessage { id, remote_id });
            }
            Action::ToggleBankAdd => {
                self.composer_tools.bank_add_open = !self.composer_tools.bank_add_open;
            }
            Action::SelectBank(bin, name) => {
                self.composer_tools.bank_new_bin = bin;
                self.composer_tools.bank_new_name = name;
            }
            Action::BankNewNumber(val) => {
                self.composer_tools.bank_new_number = val;
            }
            Action::BankNewHolder(val) => {
                self.composer_tools.bank_new_holder = val;
            }
            Action::SaveBankAccount => {
                let bin = self.composer_tools.bank_new_bin.trim().to_string();
                let bank_name = self.composer_tools.bank_new_name.trim().to_string();
                let bank_number = self.composer_tools.bank_new_number.trim().to_string();
                let holder_name = self.composer_tools.bank_new_holder.trim().to_uppercase();
                if bin.is_empty() || bank_number.is_empty() || holder_name.is_empty() {
                    self.set_banner(
                        BannerKind::Warning,
                        "Vui lòng chọn ngân hàng và nhập số tài khoản, tên chủ tài khoản.",
                    );
                    return;
                }
                self.composer_tools.busy = true;
                if Self::send_worker(WorkerCmd::CreateBankAccount {
                    bin,
                    bank_name,
                    bank_number,
                    holder_name,
                }) {
                    self.composer_tools.bank_new_number.clear();
                    self.composer_tools.bank_new_holder.clear();
                    self.composer_tools.bank_add_open = false;
                } else {
                    self.composer_tools.busy = false;
                }
            }
            Action::DeleteBankAccount(id, remote_id) => {
                let _ = Self::send_worker(WorkerCmd::DeleteBankAccount { id, remote_id });
            }
            Action::SendBankAccount(account) => {
                let Some(thread) = self.selected_thread() else {
                    return;
                };
                let formatted_text = format_bank_card_message(&account);
                let to_id = thread.id.clone();
                let is_group = thread.is_group;
                if Self::send_worker(WorkerCmd::SendBankCard {
                    to_id,
                    is_group,
                    account,
                    formatted_text,
                }) {
                    self.composer_tools.open = None;
                    self.status_msg = "Đang gửi thông tin tài khoản ngân hàng...".into();
                } else {
                    self.set_banner(BannerKind::Error, "Không thể gửi lúc này.");
                }
            }
            Action::ContactSearchChanged(val) => {
                self.composer_tools.contact_search = val;
            }
            Action::SendContactCard(contact_uid, contact_name) => {
                let (to_id, is_group) = {
                    let Some(thread) = self.selected_thread() else {
                        return;
                    };
                    (thread.id.clone(), thread.is_group)
                };
                self.composer_tools.busy = true;
                if !Self::send_worker(WorkerCmd::SendContactCard {
                    to_id,
                    is_group,
                    contact_uid,
                    contact_name,
                }) {
                    self.composer_tools.busy = false;
                }
            }
            Action::PollQuestionChanged(val) => {
                self.composer_tools.poll_question = val;
            }
            Action::PollOptionChanged(idx, val) => {
                if let Some(slot) = self.composer_tools.poll_options.get_mut(idx) {
                    *slot = val;
                }
            }
            Action::PollAddOption => {
                if self.composer_tools.poll_options.len() < 8 {
                    self.composer_tools.poll_options.push(String::new());
                }
            }
            Action::PollRemoveOption(idx) => {
                if self.composer_tools.poll_options.len() > 2
                    && idx < self.composer_tools.poll_options.len()
                {
                    self.composer_tools.poll_options.remove(idx);
                }
            }
            Action::PollToggleMulti => {
                self.composer_tools.poll_multi = !self.composer_tools.poll_multi;
            }
            Action::PollToggleAllowAdd => {
                self.composer_tools.poll_allow_add = !self.composer_tools.poll_allow_add;
            }
            Action::PollToggleAnonymous => {
                self.composer_tools.poll_anonymous = !self.composer_tools.poll_anonymous;
            }
            Action::PollTogglePin => {
                self.composer_tools.poll_pin = !self.composer_tools.poll_pin;
            }
            Action::SubmitPoll => {
                let Some(thread) = self.selected_thread() else {
                    return;
                };
                if !thread.is_group {
                    self.set_banner(BannerKind::Warning, "Chỉ hỗ trợ tạo bình chọn trong nhóm.");
                    return;
                }
                let (question, options) = match validate_poll_inputs(
                    &self.composer_tools.poll_question,
                    &self.composer_tools.poll_options,
                ) {
                    Ok(pair) => pair,
                    Err(msg) => {
                        self.set_banner(BannerKind::Warning, msg);
                        return;
                    }
                };
                let req = CreatePollRequest {
                    group_id: thread.id.clone(),
                    question,
                    options,
                    allow_multi_choices: self.composer_tools.poll_multi,
                    allow_add_new_option: self.composer_tools.poll_allow_add,
                    is_anonymous: self.composer_tools.poll_anonymous,
                    expired_time: 0,
                    pin: self.composer_tools.poll_pin,
                };
                self.composer_tools.busy = true;
                if !Self::send_worker(WorkerCmd::CreatePoll { req }) {
                    self.composer_tools.busy = false;
                }
            }
            Action::ReminderTitleChanged(val) => {
                self.composer_tools.reminder_title = val;
            }
            Action::ReminderWhenChanged(val) => {
                self.composer_tools.reminder_when = val;
                self.composer_tools.reminder_preset = None;
            }
            Action::ReminderSelectPreset(preset) => {
                self.composer_tools.reminder_preset = Some(preset);
                self.composer_tools.reminder_when.clear();
            }
            Action::ReminderSelectRepeat(val) => {
                self.composer_tools.reminder_repeat = val;
            }
            Action::ReminderTogglePin => {
                self.composer_tools.reminder_pin = !self.composer_tools.reminder_pin;
            }
            Action::SubmitReminder => {
                let (thread_id, is_group) = {
                    let Some(thread) = self.selected_thread() else {
                        return;
                    };
                    (thread.id.clone(), thread.is_group)
                };
                let title = self.composer_tools.reminder_title.trim().to_string();
                if title.is_empty() {
                    self.set_banner(BannerKind::Warning, "Vui lòng nhập nội dung nhắc hẹn.");
                    return;
                }
                let now = now_unix();
                let when_sec = self
                    .composer_tools
                    .reminder_preset
                    .map(|p| Ok(p.resolve_unix_ts(now)))
                    .unwrap_or_else(|| {
                        parse_custom_schedule_input(&self.composer_tools.reminder_when, now)
                    });
                let start_time_ms = match when_sec {
                    Ok(sec) => sec.saturating_mul(1000),
                    Err(err) => {
                        self.set_banner(BannerKind::Warning, err);
                        return;
                    }
                };
                self.composer_tools.busy = true;
                if !Self::send_worker(WorkerCmd::CreateReminder {
                    thread_id,
                    is_group,
                    title,
                    start_time_ms,
                    repeat: self.composer_tools.reminder_repeat,
                    pin: self.composer_tools.reminder_pin && is_group,
                }) {
                    self.composer_tools.busy = false;
                }
            }
            Action::NoteTitleChanged(val) => {
                self.composer_tools.note_title = val;
            }
            Action::NoteTogglePin => {
                self.composer_tools.note_pin = !self.composer_tools.note_pin;
            }
            Action::SubmitNote => {
                let (thread_id, is_group) = {
                    let Some(thread) = self.selected_thread() else {
                        return;
                    };
                    (thread.id.clone(), thread.is_group)
                };
                let title = self.composer_tools.note_title.trim().to_string();
                if title.is_empty() {
                    self.set_banner(BannerKind::Warning, "Vui lòng nhập nội dung ghi chú.");
                    return;
                }
                self.composer_tools.busy = true;
                if !Self::send_worker(WorkerCmd::CreateNote {
                    thread_id,
                    is_group,
                    title,
                    pin: self.composer_tools.note_pin && is_group,
                }) {
                    self.composer_tools.busy = false;
                }
            }
            Action::StartVoiceRecord => {
                if self.composer_tools.recorder.is_some() {
                    return;
                }
                if self.selected_thread().is_none() {
                    return;
                }
                self.stop_voice();
                match crate::audio::VoiceRecorder::start() {
                    Ok(rec) => {
                        self.composer_tools.open = None;
                        self.composer_tools.recorder = Some(rec);
                    }
                    Err(err) => {
                        self.set_banner(
                            BannerKind::Warning,
                            format!("Không thể bắt đầu ghi âm: {err}"),
                        );
                    }
                }
            }
            Action::StopSendVoiceRecord => {
                let Some(rec) = self.composer_tools.recorder.take() else {
                    return;
                };
                let Some(thread) = self.selected_thread() else {
                    rec.cancel();
                    return;
                };
                let to_id = thread.id.clone();
                let is_group = thread.is_group;
                match rec.stop_for_encoding() {
                    Ok((samples, duration_secs)) => {
                        if Self::send_worker(WorkerCmd::SendVoicePcm {
                            to_id,
                            is_group,
                            samples,
                            duration_secs,
                        }) {
                            self.status_msg = "Đang gửi tin nhắn thoại...".into();
                        } else {
                            self.set_banner(
                                BannerKind::Error,
                                "Không thể gửi tin nhắn thoại lúc này.",
                            );
                        }
                    }
                    Err(err) => {
                        self.set_banner(BannerKind::Warning, format!("Lỗi ghi âm: {err}"));
                    }
                }
            }
            Action::CancelVoiceRecord => {
                if let Some(rec) = self.composer_tools.recorder.take() {
                    rec.cancel();
                }
            }
            Action::TriggerScreenshot => {
                self.composer_tools.open = None;
                let _ = Self::send_worker(WorkerCmd::TriggerScreenshot);
            }
            Action::AttachFolder => {
                self.composer_tools.open = None;
                let _ = Self::send_worker(WorkerCmd::PickAttachments {
                    mode: crate::gui::attachments::PickMode::Folder,
                });
            }
            Action::ToggleSendHd => {
                self.composer_tools.send_hd_original = !self.composer_tools.send_hd_original;
            }
            Action::DismissLinkPreview => {
                self.composer_tools.link_preview = None;
            }
            Action::ToggleStickerGridCols => {
                self.composer_tools.sticker_grid_cols =
                    if self.composer_tools.sticker_grid_cols == 6 {
                        4
                    } else {
                        6
                    };
            }
            Action::ToggleStickerRecentTab => {
                self.composer_tools.sticker_recent_tab = !self.composer_tools.sticker_recent_tab;
                self.composer_tools.sticker_active_query.clear();
                if self.composer_tools.sticker_recent_tab {
                    let recent = self.composer_tools.recent_stickers.clone();
                    self.queue_picker_sticker_thumbs(&recent);
                }
            }
        }
    }

    fn append_custom_sticker_packs(&mut self) {
        let custom = crate::gui::winui_bridge::load_custom_sticker_packs();
        for pack in custom {
            if self
                .composer_tools
                .sticker_packs
                .iter()
                .any(|p| p.id == pack.cate_id)
            {
                continue;
            }
            let items: Vec<StickerItem> = pack
                .sticker_ids
                .iter()
                .map(|&sid| StickerItem {
                    sticker_id: sid,
                    cate_id: pack.cate_id,
                    sticker_type: pack.sticker_type,
                    label: pack.name.clone(),
                    ..Default::default()
                })
                .collect();
            self.composer_tools.sticker_packs.push(StickerPackInfo {
                id: pack.cate_id,
                name: pack.name,
                total_image: items.len() as u32,
                icon_url: String::new(),
            });
            self.composer_tools
                .pack_items
                .entry(pack.cate_id)
                .or_insert(items);
        }
    }

    pub(super) fn ensure_sticker_store_loaded(&mut self) {
        if !self.composer_tools.sticker_packs_requested {
            self.composer_tools.sticker_packs_requested = true;
            self.composer_tools.sticker_loading = true;
            self.append_custom_sticker_packs();
            let _ = Self::send_worker(WorkerCmd::FetchStickerStore);
        } else if self.composer_tools.sticker_recent_tab {
            let recent = self.composer_tools.recent_stickers.clone();
            self.queue_picker_sticker_thumbs(&recent);
        } else if let Some(pid) = self.composer_tools.selected_pack_id {
            if let Some(items) = self.composer_tools.pack_items.get(&pid).cloned() {
                self.queue_picker_sticker_thumbs(&items);
            }
        }
    }

    pub(super) fn queue_picker_sticker_thumbs(&mut self, items: &[StickerItem]) {
        for item in items.iter().take(36) {
            let key = format!("stk_{}_{}", item.cate_id, item.sticker_id);
            let url = crate::gui::messages::sticker_url(item.cate_id, item.sticker_id);
            self.request_image(key, url);
        }
    }

    pub(super) fn finish_sticker_store_loaded(&mut self, packs: Vec<StickerPackInfo>) {
        self.composer_tools.sticker_loading = false;
        let ami_id = crate::gui::stickers::AMI_FAT_CAT_CATE_ID;
        let real_packs: Vec<StickerPackInfo> =
            packs.into_iter().filter(|p| p.id != ami_id).collect();
        let first = real_packs.first().map(|p| (p.id, p.name.clone()));
        self.composer_tools.sticker_packs = real_packs;
        self.append_custom_sticker_packs();
        if let Some((pid, name)) = first {
            if self.composer_tools.selected_pack_id.is_none()
                || self.composer_tools.selected_pack_id == Some(ami_id)
            {
                self.composer_tools.selected_pack_id = Some(pid);
                if let Some(items) = self.composer_tools.pack_items.get(&pid).cloned() {
                    self.queue_picker_sticker_thumbs(&items);
                } else {
                    self.composer_tools.sticker_loading = true;
                    let _ = Self::send_worker(WorkerCmd::FetchStickerPack { cate_id: pid, name });
                }
            }
        }
    }

    fn local_ami_gif_items() -> Vec<GifItem> {
        let ami_id = crate::gui::stickers::AMI_FAT_CAT_CATE_ID;
        crate::gui::stickers::builtin_pack_stickers(ami_id)
            .unwrap_or_default()
            .into_iter()
            .map(|st| GifItem {
                id: format!("ami_{}", st.sticker_id),
                preview_url: String::new(),
                thumb_url: String::new(),
                gif_url: String::new(),
                width: 240,
                height: 240,
                local_ami_id: Some(st.sticker_id),
            })
            .collect()
    }

    fn gif_item_cache_key(item: &GifItem) -> String {
        if let Some(sid) = item.local_ami_id {
            format!("stk_{}_{}", crate::gui::stickers::AMI_FAT_CAT_CATE_ID, sid)
        } else {
            let preview = if !item.preview_url.is_empty() {
                item.preview_url.as_str()
            } else {
                item.gif_url.as_str()
            };
            crate::gui::thumb_cache_key(preview)
        }
    }

    pub(super) fn ensure_gif_trending_loaded(&mut self) {
        if self.composer_tools.gif_subtab == 1 {
            let ami = Self::local_ami_gif_items();
            self.queue_gif_thumbs(&ami);
            return;
        }
        if !self.composer_tools.gif_trending_requested {
            self.composer_tools.gif_trending_requested = true;
            self.composer_tools.gif_loading = true;
            let _ = Self::send_worker(WorkerCmd::FetchTrendingGifs);
        } else {
            let trending = self.composer_tools.gif_trending.clone();
            self.queue_gif_thumbs(&trending);
        }
    }

    pub(super) fn queue_gif_thumbs(&mut self, items: &[GifItem]) {
        for item in items.iter().take(24) {
            let key = Self::gif_item_cache_key(item);
            if self.images.contains_key(&key)
                || self.pending_images.contains(&key)
                || self.failed_images.contains(&key)
            {
                continue;
            }
            let url = if let Some(sid) = item.local_ami_id {
                crate::gui::messages::sticker_url(crate::gui::stickers::AMI_FAT_CAT_CATE_ID, sid)
            } else if !item.preview_url.is_empty() {
                item.preview_url.clone()
            } else {
                item.gif_url.clone()
            };
            if url.is_empty() {
                continue;
            }
            self.pending_images.insert(key.clone());
            let _ = Self::send_worker(WorkerCmd::FetchStickerImage { key, url });
        }
    }

    pub(super) fn finish_gif_trending_loaded(&mut self, items: Vec<GifItem>) {
        self.composer_tools.gif_loading = false;
        self.queue_gif_thumbs(&items);
        self.composer_tools.gif_trending = items;
        if self.composer_tools.gif_trending.is_empty() && self.composer_tools.gif_subtab == 0 {
            self.composer_tools.gif_subtab = 1;
            let ami = Self::local_ami_gif_items();
            self.queue_gif_thumbs(&ami);
        }
    }

    pub(super) fn finish_gif_search(&mut self, keyword: String, items: Vec<GifItem>) {
        if keyword != self.composer_tools.gif_active_query {
            return;
        }
        self.composer_tools.gif_loading = false;
        self.queue_gif_thumbs(&items);
        self.composer_tools.gif_search_results = items;
    }

    pub(super) fn finish_sticker_pack_loaded(&mut self, cate_id: u64, items: Vec<StickerItem>) {
        self.composer_tools.sticker_loading = false;
        self.queue_picker_sticker_thumbs(&items);
        self.composer_tools.pack_items.insert(cate_id, items);
    }

    pub(super) fn finish_sticker_search(&mut self, keyword: String, items: Vec<StickerItem>) {
        if keyword != self.composer_tools.sticker_active_query {
            return;
        }
        self.composer_tools.sticker_loading = false;
        self.queue_picker_sticker_thumbs(&items);
        self.composer_tools.search_results = items;
    }

    pub(super) fn finish_quick_messages_loaded(&mut self, items: Vec<QuickMessageItem>) {
        self.composer_tools.quick_loaded = true;
        self.composer_tools.quick_messages = items;
    }

    pub(super) fn finish_bank_accounts_loaded(
        &mut self,
        accounts: Vec<BankAccountItem>,
        banks: Vec<BankInfo>,
    ) {
        self.composer_tools.bank_loaded = true;
        self.composer_tools.bank_accounts = accounts;
        if !banks.is_empty() {
            if self.composer_tools.bank_new_bin.is_empty() {
                if let Some(first) = banks.first() {
                    self.composer_tools.bank_new_bin = first.bin.clone();
                    self.composer_tools.bank_new_name = first.short_name.clone();
                }
            }
            self.composer_tools.banks = banks;
        }
    }

    pub(super) fn finish_composer_tool_result(&mut self, _kind: String, ok: bool, message: String) {
        self.composer_tools.busy = false;
        if ok {
            if self.composer_tools.is_modal_open() {
                self.composer_tools.open = None;
            }
            self.set_banner(BannerKind::Success, message);
        } else {
            self.set_banner(BannerKind::Error, message);
        }
    }

    pub(super) fn render_composer_toolbar(
        &self,
        is_group: bool,
        palette: &Palette,
        context: &mut ViewContext<Self>,
    ) -> View {
        let open = self.composer_tools.open;
        let btn = |icon: ZaloIcon,
                   active: bool,
                   tip: &str,
                   action: Action,
                   ctx: &mut ViewContext<Self>|
         -> View {
            let color = if active {
                palette.link
            } else {
                palette.text_secondary
            };
            let bg = if active {
                palette.selected
            } else {
                Color::transparent()
            };
            Border::new()
                .corner_radius(6.0)
                .background(bg)
                .content(
                    zalo_icon_button(icon, 22.0, color, palette)
                        .width(38.0)
                        .height(38.0)
                        .padding(0.0)
                        .automation_name(tip)
                        .on_click(ctx.message(Message::ComposerTool(action)))
                        .tooltip(tip),
                )
                .into()
        };
        let mut children: Vec<View> = vec![
            btn(
                ZaloIcon::Sticker,
                matches!(open, Some(Popover::StickerEmoji(PickerTab::Sticker))),
                "Gửi nhãn dán",
                Action::TogglePopover(Popover::StickerEmoji(PickerTab::Sticker)),
                context,
            ),
            zalo_icon_button(ZaloIcon::Photo, 22.0, palette.text_secondary, palette)
                .width(38.0)
                .height(38.0)
                .padding(0.0)
                .automation_name("Gửi hình ảnh")
                .on_click(context.message(Message::AttachImages))
                .tooltip("Gửi hình ảnh"),
            zalo_icon_button(ZaloIcon::Attach, 22.0, palette.text_secondary, palette)
                .width(38.0)
                .height(38.0)
                .padding(0.0)
                .automation_name("Đính kèm tệp")
                .on_click(context.message(Message::AttachFiles))
                .tooltip("Đính kèm tệp"),
            btn(
                ZaloIcon::Namecard,
                open == Some(Popover::ContactCard),
                "Gửi danh thiếp",
                Action::TogglePopover(Popover::ContactCard),
                context,
            ),
            btn(
                ZaloIcon::TextFormat,
                self.composer_tools.format_bar_open,
                "Định dạng tin nhắn",
                Action::ToggleFormatBar,
                context,
            ),
            btn(
                ZaloIcon::QuickMsg,
                open == Some(Popover::QuickMessages),
                "Tin nhắn nhanh",
                Action::TogglePopover(Popover::QuickMessages),
                context,
            ),
            btn(
                ZaloIcon::BankCard,
                open == Some(Popover::BankCard),
                "Gửi tài khoản ngân hàng",
                Action::TogglePopover(Popover::BankCard),
                context,
            ),
            btn(
                if self.composer_tools.recorder.is_some() {
                    ZaloIcon::MicFilled
                } else {
                    ZaloIcon::MicLine
                },
                self.composer_tools.recorder.is_some(),
                if self.composer_tools.recorder.is_some() {
                    "Dừng và gửi ghi âm"
                } else {
                    "Ghi âm tin nhắn thoại"
                },
                if self.composer_tools.recorder.is_some() {
                    Action::StopSendVoiceRecord
                } else {
                    Action::StartVoiceRecord
                },
                context,
            ),
            zalo_neutral_button("Chụp", palette)
                .height(34.0)
                .padding(Thickness::new(8.0, 0.0, 8.0, 0.0))
                .vertical_alignment(VerticalAlignment::Center)
                .automation_name("Chụp màn hình")
                .on_click(context.message(Message::ComposerTool(Action::TriggerScreenshot)))
                .tooltip("Chụp màn hình (Alt+A / Ctrl+Shift+A)"),
            btn(
                ZaloIcon::More,
                open == Some(Popover::MoreMenu),
                if is_group {
                    "Tạo bình chọn, nhắc hẹn, ghi chú"
                } else {
                    "Tạo nhắc hẹn, ghi chú, hẹn giờ"
                },
                Action::TogglePopover(Popover::MoreMenu),
                context,
            ),
        ];
        let _ = &mut children;
        Border::new()
            .border_brush(palette.border_subtle_brush())
            .border_thickness(Thickness::new(0.0, 0.0, 0.0, 1.0))
            .padding(Thickness::new(10.0, 5.0, 10.0, 5.0))
            .pointer_cursor(InputSystemCursorShape::Hand)
            .allow_focus_on_interaction(false)
            .content(
                ScrollView::new()
                    .content_orientation(ScrollingContentOrientation::Horizontal)
                    .horizontal_scroll_bar_visibility(ScrollingScrollBarVisibility::Hidden)
                    .vertical_scroll_bar_visibility(ScrollingScrollBarVisibility::Hidden)
                    .content(
                        StackPanel::new()
                            .orientation(Orientation::Horizontal)
                            .spacing(6.0)
                            .children(children),
                    ),
            )
            .into()
    }

    pub(super) fn render_composer_format_bar(
        &self,
        palette: &Palette,
        context: &mut ViewContext<Self>,
    ) -> Option<View> {
        if !self.composer_tools.format_bar_open {
            return None;
        }
        let fmt_btn = |icon: ZaloIcon,
                       tip: &str,
                       kind: ComposerFormatKind,
                       ctx: &mut ViewContext<Self>|
         -> View {
            zalo_icon_button(icon, 18.0, palette.text_primary, palette)
                .width(34.0)
                .height(32.0)
                .padding(0.0)
                .automation_name(tip)
                .on_click(ctx.message(Message::ComposerTool(Action::ApplyFormat(kind))))
                .tooltip(tip)
        };
        let heading_btn = Button::new()
            .style(ButtonStyle::Subtle)
            .resource_overrides(zalo_subtle_resources(palette))
            .width(34.0)
            .height(32.0)
            .padding(0.0)
            .automation_name("Tiêu đề")
            .on_click(context.message(Message::ComposerTool(Action::ApplyFormat(
                ComposerFormatKind::Heading,
            ))))
            .content(label("H", 15.0, palette.primary(), FontWeight::BOLD))
            .tooltip("Tiêu đề");
        let clear_btn = zalo_neutral_button("Xóa định dạng", palette)
            .padding(Thickness::new(8.0, 3.0, 8.0, 3.0))
            .vertical_alignment(VerticalAlignment::Center)
            .on_click(context.message(Message::ComposerTool(Action::ApplyFormat(
                ComposerFormatKind::Clear,
            ))));
        let chat_area_width = self.main_pane_width();
        let show_format_hint = chat_area_width >= 560.0;
        let fmt_toolbar = StackPanel::new()
            .orientation(Orientation::Horizontal)
            .spacing(2.0)
            .children((
                fmt_btn(
                    ZaloIcon::FmtBold,
                    "In đậm",
                    ComposerFormatKind::Bold,
                    context,
                ),
                fmt_btn(
                    ZaloIcon::FmtItalic,
                    "In nghiêng",
                    ComposerFormatKind::Italic,
                    context,
                ),
                fmt_btn(
                    ZaloIcon::FmtUnderline,
                    "Gạch chân",
                    ComposerFormatKind::Underline,
                    context,
                ),
                fmt_btn(
                    ZaloIcon::FmtStrike,
                    "Gạch ngang",
                    ComposerFormatKind::Strike,
                    context,
                ),
                heading_btn,
                fmt_btn(
                    ZaloIcon::FmtBullet,
                    "Danh sách dấu chấm",
                    ComposerFormatKind::Bullet,
                    context,
                ),
                fmt_btn(
                    ZaloIcon::FmtNumber,
                    "Danh sách đánh số",
                    ComposerFormatKind::Numbered,
                    context,
                ),
                clear_btn,
            ));
        let format_row: View = if show_format_hint {
            Grid::new()
                .columns([GridLength::Auto, GridLength::STAR])
                .column_spacing(10.0)
                .children((
                    fmt_toolbar,
                    label(
                        "Tự động gửi kèm định dạng Zalo",
                        11.0,
                        palette.secondary(),
                        FontWeight::NORMAL,
                    )
                    .grid_column(1)
                    .horizontal_alignment(HorizontalAlignment::Right)
                    .vertical_alignment(VerticalAlignment::Center)
                    .max_lines(1)
                    .text_trimming(TextTrimming::CharacterEllipsis),
                ))
                .into()
        } else {
            ScrollView::new()
                .content_orientation(ScrollingContentOrientation::Horizontal)
                .horizontal_scroll_bar_visibility(ScrollingScrollBarVisibility::Hidden)
                .vertical_scroll_bar_visibility(ScrollingScrollBarVisibility::Hidden)
                .content(fmt_toolbar)
                .into()
        };
        Some(
            Border::new()
                .background(palette.quote_bg)
                .border_brush(palette.border_subtle_brush())
                .border_thickness(Thickness::new(0.0, 0.0, 0.0, 1.0))
                .padding(Thickness::new(10.0, 4.0, 10.0, 4.0))
                .pointer_cursor(InputSystemCursorShape::Hand)
                .allow_focus_on_interaction(false)
                .content(format_row)
                .into(),
        )
    }

    pub(super) fn active_quick_reply_matches(&self) -> Vec<&crate::chat::QuickMessageItem> {
        let trimmed = self.composer_text.trim_start();
        if !trimmed.starts_with('/') || trimmed.contains([' ', '\n']) {
            return Vec::new();
        }
        if self.composer_tools.quick_messages.is_empty() {
            return Vec::new();
        }
        filter_quick_messages(&self.composer_tools.quick_messages, trimmed)
            .into_iter()
            .take(5)
            .collect()
    }

    pub(super) fn active_mention_candidates(&self) -> Vec<(String, Option<String>)> {
        let Some(thread) = self.selected_thread() else {
            return Vec::new();
        };
        if !thread.is_group {
            return Vec::new();
        }
        let Some((_, query)) = crate::winui::active_mention_query(&self.composer_text) else {
            return Vec::new();
        };
        let q = query.trim().to_lowercase();
        let mut out: Vec<(String, Option<String>)> = Vec::new();
        if q.is_empty() || "all".contains(&q) || "tất cả".contains(&q) {
            out.push(("All".to_owned(), None));
        }
        let mut seen_uids: HashSet<&str> = HashSet::new();
        for member in &thread.presentation.members {
            if out.len() >= 7 {
                break;
            }
            if member.id == self.user_uin || !seen_uids.insert(member.id.as_str()) {
                continue;
            }
            let friend_name = self
                .threads
                .iter()
                .find(|cand| {
                    !cand.is_group
                        && cand.id == member.id
                        && crate::gui::winui_bridge::is_displayable_sender(&cand.name)
                })
                .map(|cand| cand.name.trim());
            let display = friend_name
                .or_else(|| {
                    let trimmed = member.name.trim();
                    crate::gui::winui_bridge::is_displayable_sender(trimmed).then_some(trimmed)
                })
                .unwrap_or("");
            if display.is_empty() {
                continue;
            }
            if !q.is_empty() && !display.to_lowercase().contains(&q) {
                continue;
            }
            let ava_key = member
                .avatar
                .as_deref()
                .and_then(crate::gui::avatar_cache_key);
            out.push((display.to_string(), ava_key));
        }
        out
    }

    pub(super) fn render_voice_recording_strip(
        &self,
        palette: &Palette,
        context: &mut ViewContext<Self>,
    ) -> Option<View> {
        let rec = self.composer_tools.recorder.as_ref()?;
        let elapsed_secs = rec.elapsed().as_secs();
        let mm = elapsed_secs / 60;
        let ss = elapsed_secs % 60;
        let levels = rec.recent_levels();
        let bars: Vec<View> = levels
            .iter()
            .rev()
            .take(18)
            .rev()
            .map(|&lv| {
                let h = (f64::from(lv) * 20.0).max(3.0).min(20.0);
                Border::new()
                    .width(3.0)
                    .height(h)
                    .corner_radius(1.5)
                    .background(palette.danger)
                    .vertical_alignment(VerticalAlignment::Center)
                    .into()
            })
            .collect();
        let waveform: View = if bars.is_empty() {
            Border::new().height(20.0).into()
        } else {
            StackPanel::new()
                .orientation(Orientation::Horizontal)
                .spacing(2.0)
                .vertical_alignment(VerticalAlignment::Center)
                .children(bars)
                .into()
        };
        Some(
            Border::new()
                .background(palette.quote_bg)
                .border_brush(palette.border_subtle_brush())
                .border_thickness(1.0)
                .corner_radius(8.0)
                .margin(Thickness::new(10.0, 6.0, 10.0, 2.0))
                .padding(Thickness::new(10.0, 7.0, 8.0, 7.0))
                .content(
                    Grid::new()
                        .columns([
                            GridLength::Auto,
                            GridLength::Auto,
                            GridLength::STAR,
                            GridLength::Auto,
                            GridLength::Auto,
                        ])
                        .column_spacing(8.0)
                        .children((
                            Border::new()
                                .width(10.0)
                                .height(10.0)
                                .corner_radius(5.0)
                                .background(palette.danger)
                                .vertical_alignment(VerticalAlignment::Center),
                            label(
                                &format!("Đang ghi âm {mm:02}:{ss:02}"),
                                12.5,
                                Brush::Solid(palette.danger),
                                FontWeight::SEMI_BOLD,
                            )
                            .grid_column(1)
                            .vertical_alignment(VerticalAlignment::Center),
                            Border::new()
                                .grid_column(2)
                                .horizontal_alignment(HorizontalAlignment::Left)
                                .vertical_alignment(VerticalAlignment::Center)
                                .content(waveform),
                            zalo_neutral_button("Hủy", palette)
                                .grid_column(3)
                                .padding(Thickness::new(10.0, 4.0, 10.0, 4.0))
                                .vertical_alignment(VerticalAlignment::Center)
                                .on_click(
                                    context
                                        .message(Message::ComposerTool(Action::CancelVoiceRecord)),
                                ),
                            zalo_primary_button("Gửi", palette)
                                .grid_column(4)
                                .padding(Thickness::new(12.0, 4.0, 12.0, 4.0))
                                .vertical_alignment(VerticalAlignment::Center)
                                .on_click(context.message(Message::ComposerTool(
                                    Action::StopSendVoiceRecord,
                                ))),
                        )),
                )
                .into(),
        )
    }

    pub(super) fn render_link_preview_bar(
        &self,
        palette: &Palette,
        context: &mut ViewContext<Self>,
    ) -> Option<View> {
        let meta = self.composer_tools.link_preview.as_ref()?;
        let title_text = if meta.title.trim().is_empty() {
            meta.url.trim()
        } else {
            meta.title.trim()
        };
        let sub_text = if !meta.desc.trim().is_empty() {
            meta.desc.trim()
        } else {
            meta.url.trim()
        };
        Some(
            Border::new()
                .background(palette.quote_bg)
                .border_brush(palette.accent_brush())
                .border_thickness(Thickness::new(3.0, 0.0, 0.0, 0.0))
                .corner_radius(CornerRadius::new(0.0, 6.0, 6.0, 0.0))
                .margin(Thickness::new(10.0, 6.0, 10.0, 2.0))
                .padding(Thickness::new(10.0, 6.0, 6.0, 6.0))
                .content(
                    Grid::new()
                        .columns([GridLength::Auto, GridLength::STAR, GridLength::Auto])
                        .column_spacing(8.0)
                        .children((
                            Border::new()
                                .vertical_alignment(VerticalAlignment::Center)
                                .content(assets::zalo_icon(ZaloIcon::Link, palette.link, 14.0)),
                            StackPanel::new().grid_column(1).spacing(2.0).children((
                                label(
                                    title_text,
                                    12.0,
                                    Brush::Solid(palette.link),
                                    FontWeight::SEMI_BOLD,
                                )
                                .max_lines(1)
                                .text_trimming(TextTrimming::CharacterEllipsis),
                                label(sub_text, 11.5, palette.secondary(), FontWeight::NORMAL)
                                    .max_lines(1)
                                    .text_trimming(TextTrimming::CharacterEllipsis),
                            )),
                            zalo_icon_button(ZaloIcon::Close, 12.0, palette.text_secondary, palette)
                                .grid_column(2)
                                .vertical_alignment(VerticalAlignment::Center)
                                .automation_name("Ẩn xem trước liên kết")
                                .on_click(context.message(Message::ComposerTool(
                                    Action::DismissLinkPreview,
                                )))
                                .tooltip("Ẩn xem trước"),
                        )),
                )
                .into(),
        )
    }

    pub(super) fn render_quick_reply_suggestions(
        &self,
        palette: &Palette,
        context: &mut ViewContext<Self>,
    ) -> Option<View> {
        let matches = self.active_quick_reply_matches();
        if matches.is_empty() {
            return None;
        }
        let active_idx = self.composer_tools.quick_reply_cursor % matches.len();
        let rows: Vec<View> = matches
            .into_iter()
            .enumerate()
            .map(|(idx, item)| {
                let row_bg = if idx == active_idx {
                    palette.selected
                } else {
                    Color::transparent()
                };
                Border::new()
                    .corner_radius(6.0)
                    .background(row_bg)
                    .content(
                        Button::new()
                            .style(ButtonStyle::Subtle)
                            .resource_overrides(zalo_subtle_resources(palette))
                            .padding(Thickness::new(10.0, 5.0, 10.0, 5.0))
                            .horizontal_alignment(HorizontalAlignment::Stretch)
                            .horizontal_content_alignment(HorizontalAlignment::Stretch)
                            .on_click(context.message(Message::ComposerTool(
                                Action::InsertQuickMessage(item.message.clone()),
                            )))
                            .content(
                                Grid::new()
                                    .columns([GridLength::Auto, GridLength::STAR])
                                    .column_spacing(8.0)
                                    .children((
                                        label(
                                            &format!("/{}", item.keyword),
                                            12.5,
                                            Brush::Solid(palette.link),
                                            FontWeight::SEMI_BOLD,
                                        ),
                                        label(
                                            &item.message,
                                            12.5,
                                            palette.secondary(),
                                            FontWeight::NORMAL,
                                        )
                                        .grid_column(1)
                                        .max_lines(1)
                                        .text_trimming(TextTrimming::CharacterEllipsis),
                                    )),
                            ),
                    )
                    .into()
            })
            .collect();
        Some(
            Border::new()
                .background(palette.header())
                .border_brush(palette.border_brush())
                .border_thickness(1.0)
                .corner_radius(8.0)
                .margin(Thickness::new(8.0, 4.0, 8.0, 4.0))
                .padding(Thickness::uniform(4.0))
                .content(StackPanel::new().spacing(2.0).children(rows))
                .into(),
        )
    }

    pub(super) fn render_composer_emoji_button(
        &self,
        palette: &Palette,
        context: &mut ViewContext<Self>,
    ) -> View {
        let active = self.composer_tools.open == Some(Popover::StickerEmoji(PickerTab::Emoji));
        let color = if active {
            palette.link
        } else {
            palette.text_secondary
        };
        Border::new()
            .grid_column(1)
            .vertical_alignment(VerticalAlignment::Center)
            .pointer_cursor(InputSystemCursorShape::Hand)
            .allow_focus_on_interaction(false)
            .content(
                zalo_icon_button(ZaloIcon::Emoji, 24.0, color, palette)
                    .width(40.0)
                    .height(40.0)
                    .padding(0.0)
                    .automation_name("Biểu tượng cảm xúc")
                    .on_click(context.message(Message::ComposerTool(Action::TogglePopover(
                        Popover::StickerEmoji(PickerTab::Emoji),
                    ))))
                    .tooltip("Biểu tượng cảm xúc"),
            )
            .into()
    }

    pub(super) fn render_composer_tool_overlays(
        &self,
        thread: &Thread,
        palette: &Palette,
        context: &mut ViewContext<Self>,
    ) -> Vec<View> {
        let Some(open) = self.composer_tools.open else {
            return Vec::new();
        };
        if self.composer_tools.is_modal_open() {
            return Vec::new();
        }
        let backdrop: View = Border::new()
            .background(Brush::Solid(Color::argb(0, 0, 0, 0)))
            .horizontal_alignment(HorizontalAlignment::Stretch)
            .vertical_alignment(VerticalAlignment::Stretch)
            .on_pointer_pressed(
                context.callback(|_: PointerEventInfo| Message::ComposerTool(Action::Close)),
            )
            .into();
        let content: View = match open {
            Popover::StickerEmoji(tab) => self.render_sticker_emoji_popover(tab, palette, context),
            Popover::MoreMenu => self.render_more_menu_popover(thread.is_group, palette, context),
            Popover::QuickMessages => self.render_quick_messages_popover(palette, context),
            Popover::BankCard => self.render_bank_card_popover(palette, context),
            _ => return Vec::new(),
        };
        vec![backdrop, content]
    }

    pub(super) fn render_composer_modals(
        &self,
        palette: &Palette,
        context: &mut ViewContext<Self>,
    ) -> Option<View> {
        let open = self.composer_tools.open?;
        if !self.composer_tools.is_modal_open() {
            return None;
        }
        let thread = self.selected_thread()?;
        let backdrop: View = Border::new()
            .background(Brush::Solid(Color::argb(120, 0, 0, 0)))
            .horizontal_alignment(HorizontalAlignment::Stretch)
            .vertical_alignment(VerticalAlignment::Stretch)
            .on_pointer_pressed(
                context.callback(|_: PointerEventInfo| Message::ComposerTool(Action::Close)),
            )
            .into();
        let content: View = match open {
            Popover::ContactCard => self.render_contact_card_modal(thread, palette, context),
            Popover::CreatePoll => self.render_create_poll_modal(palette, context),
            Popover::CreateReminder => {
                self.render_create_reminder_modal(thread.is_group, palette, context)
            }
            Popover::CreateNote => self.render_create_note_modal(thread.is_group, palette, context),
            _ => return None,
        };
        Some(
            Grid::new()
                .horizontal_alignment(HorizontalAlignment::Stretch)
                .vertical_alignment(VerticalAlignment::Stretch)
                .children((backdrop, content))
                .into(),
        )
    }

    fn render_sticker_emoji_popover(
        &self,
        tab: PickerTab,
        palette: &Palette,
        context: &mut ViewContext<Self>,
    ) -> View {
        let tab_btn =
            |title: &str, target: PickerTab, col: i32, ctx: &mut ViewContext<Self>| -> View {
                let active = tab == target;
                Border::new()
                    .grid_column(col)
                    .border_brush(if active {
                        Brush::Solid(palette.link)
                    } else {
                        Brush::Solid(Color::transparent())
                    })
                    .border_thickness(Thickness::new(0.0, 0.0, 0.0, 2.0))
                    .content(
                        Button::new()
                            .style(ButtonStyle::Subtle)
                            .resource_overrides(zalo_subtle_resources(palette))
                            .horizontal_alignment(HorizontalAlignment::Stretch)
                            .height(38.0)
                            .padding(0.0)
                            .on_click(
                                ctx.message(Message::ComposerTool(Action::SwitchPickerTab(target))),
                            )
                            .content(label(
                                title,
                                12.5,
                                if active {
                                    Brush::Solid(palette.link)
                                } else {
                                    palette.secondary()
                                },
                                FontWeight::SEMI_BOLD,
                            )),
                    )
                    .into()
            };
        let header = Border::new()
            .grid_row(0)
            .border_brush(palette.border_subtle_brush())
            .border_thickness(Thickness::new(0.0, 0.0, 0.0, 1.0))
            .content(
                Grid::new()
                    .columns([GridLength::STAR, GridLength::STAR, GridLength::STAR])
                    .children((
                        tab_btn("STICKER", PickerTab::Sticker, 0, context),
                        tab_btn("EMOJI", PickerTab::Emoji, 1, context),
                        tab_btn("GIF", PickerTab::Gif, 2, context),
                    )),
            );

        let body: View = match tab {
            PickerTab::Emoji => self.render_emoji_tab(palette, context),
            PickerTab::Sticker => self.render_sticker_tab(palette, context),
            PickerTab::Gif => self.render_gif_tab(palette, context),
        };

        let (pop_w, pop_h, _) = crate::winui::clamp_popover_bounds(
            self.main_pane_width(),
            self.transcript_height,
            360.0,
            412.0,
            8.0,
        );
        Border::new()
            .width(pop_w)
            .height(pop_h)
            .margin(Thickness::new(0.0, 0.0, 12.0, 8.0))
            .horizontal_alignment(HorizontalAlignment::Right)
            .vertical_alignment(VerticalAlignment::Bottom)
            .background(palette.header())
            .border_brush(palette.border_brush())
            .border_thickness(1.0)
            .corner_radius(10.0)
            .content(
                Grid::new()
                    .rows([GridLength::Auto, GridLength::STAR])
                    .children((header, body)),
            )
            .into()
    }

    fn render_emoji_tab(&self, palette: &Palette, context: &mut ViewContext<Self>) -> View {
        let cat = self
            .composer_tools
            .emoji_category
            .min(EMOJI_CATEGORY_TABS.len().saturating_sub(1));
        let subtle = zalo_subtle_resources(palette);
        let title = EMOJI_CATEGORY_TABS.get(cat).map_or("Cổ điển", |(_, t)| *t);
        let total = crate::gui::color_emoji::zalo_emoji_category_len(cat);
        let row_count = total.div_ceil(8);
        let sender = context.sender();
        let rows_source = VirtualSource::new(cat as u64, row_count, Key::from, {
            let subtle = subtle.clone();
            move |row_idx| {
                let mut cells: Vec<View> = Vec::with_capacity(8);
                for col_idx in 0..8 {
                    let item_idx = row_idx * 8 + col_idx;
                    if let Some((key, png)) =
                        crate::gui::color_emoji::zalo_emoji_category_item(cat, item_idx)
                    {
                        cells.push(
                            Border::new()
                                .grid_column(col_idx as i32)
                                .pointer_cursor(InputSystemCursorShape::Hand)
                                .allow_focus_on_interaction(false)
                                .content(
                                    Button::new()
                                        .style(ButtonStyle::Subtle)
                                        .resource_overrides(subtle.clone())
                                        .horizontal_alignment(HorizontalAlignment::Stretch)
                                        .horizontal_content_alignment(HorizontalAlignment::Center)
                                        .height(38.0)
                                        .padding(0.0)
                                        .automation_name(key)
                                        .on_click(sender.message(Message::ComposerTool(
                                            Action::InsertEmoji(key.to_owned()),
                                        )))
                                        .content(assets::zalo_emoji_static(png, 26.0))
                                        .tooltip(key),
                                )
                                .into(),
                        );
                    }
                }
                Grid::new()
                    .columns([GridLength::STAR; 8])
                    .column_spacing(2.0)
                    .margin(Thickness::new(0.0, 0.0, 0.0, 2.0))
                    .children(cells)
            }
        });
        let cat_buttons: Vec<View> = EMOJI_CATEGORY_TABS
            .into_iter()
            .enumerate()
            .map(|(idx, (icon, tip))| {
                let active = idx == cat;
                zalo_icon_button(
                    icon,
                    18.0,
                    if active {
                        palette.link
                    } else {
                        palette.text_secondary
                    },
                    palette,
                )
                .grid_column(idx as i32)
                .horizontal_alignment(HorizontalAlignment::Center)
                .width(34.0)
                .height(34.0)
                .padding(0.0)
                .automation_name(tip)
                .on_click(context.message(Message::ComposerTool(Action::SelectEmojiCategory(idx))))
                .tooltip(tip)
            })
            .collect();

        Grid::new()
            .grid_row(1)
            .rows([GridLength::Auto, GridLength::STAR, GridLength::Auto])
            .children((
                Border::new()
                    .grid_row(0)
                    .padding(Thickness::new(12.0, 8.0, 12.0, 4.0))
                    .content(label(
                        title,
                        12.5,
                        palette.secondary(),
                        FontWeight::SEMI_BOLD,
                    )),
                ScrollViewer::new()
                    .grid_row(1)
                    .horizontal_scroll_bar_visibility(ScrollBarVisibility::Disabled)
                    .vertical_scroll_bar_visibility(ScrollBarVisibility::Auto)
                    .content(
                        Border::new()
                            .padding(Thickness::new(8.0, 0.0, 8.0, 8.0))
                            .content(ItemsRepeater::new().virtual_source(rows_source)),
                    ),
                Border::new()
                    .grid_row(2)
                    .border_brush(palette.border_subtle_brush())
                    .border_thickness(Thickness::new(0.0, 1.0, 0.0, 0.0))
                    .padding(Thickness::new(4.0, 2.0, 4.0, 2.0))
                    .pointer_cursor(InputSystemCursorShape::Hand)
                    .allow_focus_on_interaction(false)
                    .content(
                        Grid::new()
                            .columns([GridLength::STAR; 9])
                            .children(cat_buttons),
                    ),
            ))
            .into()
    }

    fn render_sticker_tab(&self, palette: &Palette, context: &mut ViewContext<Self>) -> View {
        let action_btn_view: View = if !self.composer_tools.sticker_active_query.is_empty() {
            View::from(
                zalo_neutral_button("Xóa", palette)
                    .padding(Thickness::new(10.0, 4.0, 10.0, 4.0))
                    .on_click(context.message(Message::ComposerTool(Action::ClearStickerSearch))),
            )
        } else {
            View::from(
                zalo_primary_button("Tìm", palette)
                    .padding(Thickness::new(12.0, 4.0, 12.0, 4.0))
                    .on_click(context.message(Message::ComposerTool(Action::SubmitStickerSearch))),
            )
        };
        let action_btn = Border::new()
            .grid_column(1)
            .pointer_cursor(InputSystemCursorShape::Hand)
            .allow_focus_on_interaction(false)
            .content(action_btn_view);
        let search_row = Border::new()
            .grid_row(0)
            .padding(Thickness::new(10.0, 8.0, 10.0, 4.0))
            .content(
                Grid::new()
                    .columns([GridLength::STAR, GridLength::Auto])
                    .column_spacing(6.0)
                    .children((
                        TextBox::new()
                            .text(&self.composer_tools.sticker_search)
                            .placeholder_text("Tìm nhãn dán...")
                            .padding(Thickness::new(8.0, 5.0, 8.0, 5.0))
                            .on_text_changed(context.callback(|v: Rc<str>| {
                                Message::ComposerTool(Action::StickerSearchChanged(v.to_string()))
                            })),
                        action_btn,
                    )),
            );

        let items: &[StickerItem] = if !self.composer_tools.sticker_active_query.is_empty() {
            &self.composer_tools.search_results
        } else if self.composer_tools.sticker_recent_tab {
            &self.composer_tools.recent_stickers
        } else if let Some(pid) = self.composer_tools.selected_pack_id {
            self.composer_tools
                .pack_items
                .get(&pid)
                .map(Vec::as_slice)
                .unwrap_or(&[])
        } else {
            &[]
        };

        let active_pack_title: String = if !self.composer_tools.sticker_active_query.is_empty() {
            format!("Kết quả: {}", self.composer_tools.sticker_active_query)
        } else if self.composer_tools.sticker_recent_tab {
            "Gần đây".into()
        } else if let Some(pid) = self.composer_tools.selected_pack_id {
            self.composer_tools
                .sticker_packs
                .iter()
                .find(|p| p.id == pid)
                .map(|p| p.name.clone())
                .unwrap_or_else(|| "Nhãn dán".into())
        } else {
            "Nhãn dán".into()
        };
        let active_pack_has_gif = !self.composer_tools.sticker_recent_tab
            && self.composer_tools.selected_pack_id
                == Some(crate::gui::stickers::AMI_FAT_CAT_CATE_ID)
            && self.composer_tools.sticker_active_query.is_empty()
            || items.iter().any(StickerItem::is_animated);
        let mut right_controls: Vec<View> = Vec::new();
        if active_pack_has_gif {
            right_controls.push(
                Border::new()
                    .background(Brush::Solid(palette.accent_tonal_bg))
                    .corner_radius(4.0)
                    .padding(Thickness::new(5.0, 1.0, 5.0, 1.0))
                    .vertical_alignment(VerticalAlignment::Center)
                    .content(label(
                        "GIF",
                        10.0,
                        Brush::Solid(palette.accent_tonal_text),
                        FontWeight::SEMI_BOLD,
                    ))
                    .into(),
            );
        }
        let recent_active = self.composer_tools.sticker_recent_tab
            && self.composer_tools.sticker_active_query.is_empty();
        right_controls.push(
            Border::new()
                .corner_radius(4.0)
                .background(if recent_active {
                    palette.selected
                } else {
                    Color::transparent()
                })
                .content(
                    Button::new()
                        .style(ButtonStyle::Subtle)
                        .resource_overrides(zalo_subtle_resources(palette))
                        .padding(Thickness::new(6.0, 2.0, 6.0, 2.0))
                        .on_click(
                            context.message(Message::ComposerTool(Action::ToggleStickerRecentTab)),
                        )
                        .content(label(
                            "Gần đây",
                            10.5,
                            if recent_active {
                                Brush::Solid(palette.link)
                            } else {
                                palette.secondary()
                            },
                            FontWeight::SEMI_BOLD,
                        ))
                        .tooltip("Nhãn dán dùng gần đây"),
                )
                .into(),
        );
        let cols_count = if self.composer_tools.sticker_grid_cols == 6 {
            6
        } else {
            4
        };
        right_controls.push(
            Border::new()
                .corner_radius(4.0)
                .content(
                    Button::new()
                        .style(ButtonStyle::Subtle)
                        .resource_overrides(zalo_subtle_resources(palette))
                        .padding(Thickness::new(6.0, 2.0, 6.0, 2.0))
                        .on_click(
                            context.message(Message::ComposerTool(Action::ToggleStickerGridCols)),
                        )
                        .content(label(
                            if cols_count == 6 { "6 cột" } else { "4 cột" },
                            10.5,
                            palette.secondary(),
                            FontWeight::MEDIUM,
                        ))
                        .tooltip("Đổi mật độ lưới nhãn dán (4↔6 cột)"),
                )
                .into(),
        );
        let pack_header = Border::new()
            .grid_row(1)
            .padding(Thickness::new(12.0, 2.0, 12.0, 4.0))
            .content(
                Grid::new()
                    .columns([GridLength::STAR, GridLength::Auto])
                    .column_spacing(6.0)
                    .children((
                        label(
                            &active_pack_title,
                            12.0,
                            palette.secondary(),
                            FontWeight::SEMI_BOLD,
                        )
                        .text_trimming(TextTrimming::CharacterEllipsis)
                        .vertical_alignment(VerticalAlignment::Center),
                        StackPanel::new()
                            .grid_column(1)
                            .orientation(Orientation::Horizontal)
                            .spacing(4.0)
                            .vertical_alignment(VerticalAlignment::Center)
                            .children(right_controls),
                    )),
            );

        let grid_body: View = if self.composer_tools.sticker_loading && items.is_empty() {
            Border::new()
                .padding(Thickness::uniform(24.0))
                .content(
                    label(
                        "Đang tải nhãn dán...",
                        12.5,
                        palette.secondary(),
                        FontWeight::NORMAL,
                    )
                    .horizontal_alignment(HorizontalAlignment::Center),
                )
                .into()
        } else if items.is_empty() {
            Border::new()
                .padding(Thickness::uniform(24.0))
                .content(
                    label(
                        if !self.composer_tools.sticker_active_query.is_empty() {
                            "Không tìm thấy nhãn dán phù hợp."
                        } else if self.composer_tools.sticker_recent_tab {
                            "Chưa có nhãn dán dùng gần đây."
                        } else {
                            "Chưa có nhãn dán để hiển thị."
                        },
                        12.5,
                        palette.secondary(),
                        FontWeight::NORMAL,
                    )
                    .text_alignment(TextAlignment::Center)
                    .horizontal_alignment(HorizontalAlignment::Center),
                )
                .into()
        } else {
            let subtle = zalo_subtle_resources(palette);
            let tile_img = if cols_count == 6 { 44.0 } else { 64.0 };
            let tile_h = if cols_count == 6 { 54.0 } else { 74.0 };
            let mut rows: Vec<View> = Vec::new();
            for chunk in items.iter().take(48).collect::<Vec<_>>().chunks(cols_count) {
                let cells: Vec<View> = chunk
                    .iter()
                    .enumerate()
                    .map(|(col_idx, item)| {
                        let key = format!("stk_{}_{}", item.cate_id, item.sticker_id);
                        let thumb: View = if let Some(encoded) = self.images.get(&key) {
                            Image::new()
                                .source_data(encoded.clone())
                                .width(tile_img)
                                .height(tile_img)
                                .stretch(Stretch::Uniform)
                                .is_hit_test_visible(false)
                                .into()
                        } else {
                            assets::zalo_icon(
                                ZaloIcon::Sticker,
                                palette.text_secondary,
                                if cols_count == 6 { 22.0 } else { 28.0 },
                            )
                        };
                        Border::new()
                            .grid_column(col_idx as i32)
                            .pointer_cursor(InputSystemCursorShape::Hand)
                            .allow_focus_on_interaction(false)
                            .content(
                                Button::new()
                                    .style(ButtonStyle::Subtle)
                                    .resource_overrides(subtle.clone())
                                    .horizontal_alignment(HorizontalAlignment::Stretch)
                                    .horizontal_content_alignment(HorizontalAlignment::Center)
                                    .height(tile_h)
                                    .padding(Thickness::uniform(4.0))
                                    .on_click(context.message(Message::ComposerTool(
                                        Action::SendSticker {
                                            sticker_id: item.sticker_id,
                                            cate_id: item.cate_id,
                                            sticker_type: item.sticker_type,
                                        },
                                    )))
                                    .content(thumb)
                                    .tooltip(item.label.as_str()),
                            )
                            .into()
                    })
                    .collect();
                let row_grid = if cols_count == 6 {
                    Grid::new()
                        .columns([GridLength::STAR; 6])
                        .column_spacing(3.0)
                        .children(cells)
                } else {
                    Grid::new()
                        .columns([GridLength::STAR; 4])
                        .column_spacing(4.0)
                        .children(cells)
                };
                rows.push(row_grid.into());
            }
            ScrollView::new()
                .content_orientation(ScrollingContentOrientation::Vertical)
                .horizontal_scroll_bar_visibility(ScrollingScrollBarVisibility::Hidden)
                .content(
                    Border::new()
                        .padding(Thickness::new(10.0, 4.0, 10.0, 8.0))
                        .content(StackPanel::new().spacing(4.0).children(rows)),
                )
                .into()
        };

        let pack_strip: View = if self.composer_tools.sticker_packs.is_empty() {
            Border::new().grid_row(3).height(0.0).into()
        } else {
            let btns: Vec<View> = self
                .composer_tools
                .sticker_packs
                .iter()
                .take(30)
                .map(|pack| {
                    let active = self.composer_tools.selected_pack_id == Some(pack.id)
                        && self.composer_tools.sticker_active_query.is_empty();
                    let short = if pack.name.chars().count() > 13 {
                        let s: String = pack.name.chars().take(12).collect();
                        format!("{s}…")
                    } else {
                        pack.name.clone()
                    };
                    Border::new()
                        .corner_radius(6.0)
                        .background(if active {
                            palette.selected
                        } else {
                            Color::transparent()
                        })
                        .content(
                            Button::new()
                                .style(ButtonStyle::Subtle)
                                .resource_overrides(zalo_subtle_resources(palette))
                                .height(30.0)
                                .padding(Thickness::new(9.0, 4.0, 9.0, 4.0))
                                .on_click(context.message(Message::ComposerTool(
                                    Action::SelectStickerPack(pack.id, pack.name.clone()),
                                )))
                                .content(label(
                                    &short,
                                    11.5,
                                    if active {
                                        Brush::Solid(palette.link)
                                    } else {
                                        palette.secondary()
                                    },
                                    if active {
                                        FontWeight::SEMI_BOLD
                                    } else {
                                        FontWeight::MEDIUM
                                    },
                                ))
                                .tooltip(pack.name.as_str()),
                        )
                        .into()
                })
                .collect();
            let left_btn =
                zalo_icon_button(ZaloIcon::ArrowLeft, 13.0, palette.text_secondary, palette)
                    .grid_column(0)
                    .width(26.0)
                    .height(30.0)
                    .padding(0.0)
                    .automation_name("Cuộn bộ nhãn sang trái")
                    .on_click(
                        context.message(Message::ComposerTool(Action::ScrollStickerPacks(-1))),
                    )
                    .tooltip("Cuộn bộ nhãn sang trái");
            let right_btn =
                zalo_icon_button(ZaloIcon::ArrowRight, 13.0, palette.text_secondary, palette)
                    .grid_column(2)
                    .width(26.0)
                    .height(30.0)
                    .padding(0.0)
                    .automation_name("Cuộn bộ nhãn sang phải")
                    .on_click(context.message(Message::ComposerTool(Action::ScrollStickerPacks(1))))
                    .tooltip("Cuộn bộ nhãn sang phải");
            let strip_scroll = ScrollView::new()
                .grid_column(1)
                .element_ref(&self.composer_tools.pack_strip_ref)
                .content_orientation(ScrollingContentOrientation::Horizontal)
                .vertical_scroll_bar_visibility(ScrollingScrollBarVisibility::Hidden)
                .horizontal_scroll_bar_visibility(ScrollingScrollBarVisibility::Hidden)
                .content(
                    StackPanel::new()
                        .orientation(Orientation::Horizontal)
                        .spacing(4.0)
                        .children(btns),
                );
            Border::new()
                .grid_row(3)
                .border_brush(palette.border_subtle_brush())
                .border_thickness(Thickness::new(0.0, 1.0, 0.0, 0.0))
                .padding(Thickness::new(4.0, 6.0, 4.0, 6.0))
                .pointer_cursor(InputSystemCursorShape::Hand)
                .allow_focus_on_interaction(false)
                .content(
                    Grid::new()
                        .columns([GridLength::Auto, GridLength::STAR, GridLength::Auto])
                        .column_spacing(4.0)
                        .children((left_btn, strip_scroll, right_btn)),
                )
                .into()
        };

        Grid::new()
            .grid_row(1)
            .rows([
                GridLength::Auto,
                GridLength::Auto,
                GridLength::STAR,
                GridLength::Auto,
            ])
            .children((
                search_row,
                pack_header,
                Border::new().grid_row(2).content(grid_body),
                pack_strip,
            ))
            .into()
    }

    fn render_gif_tab(&self, palette: &Palette, context: &mut ViewContext<Self>) -> View {
        let action_btn_view: View = if !self.composer_tools.gif_active_query.is_empty() {
            View::from(
                zalo_neutral_button("Xóa", palette)
                    .padding(Thickness::new(10.0, 4.0, 10.0, 4.0))
                    .on_click(context.message(Message::ComposerTool(Action::ClearGifSearch))),
            )
        } else {
            View::from(
                zalo_primary_button("Tìm", palette)
                    .padding(Thickness::new(12.0, 4.0, 12.0, 4.0))
                    .on_click(context.message(Message::ComposerTool(Action::SubmitGifSearch))),
            )
        };
        let search_row = Border::new()
            .grid_row(0)
            .padding(Thickness::new(10.0, 8.0, 10.0, 4.0))
            .content(
                Grid::new()
                    .columns([GridLength::STAR, GridLength::Auto])
                    .column_spacing(6.0)
                    .children((
                        TextBox::new()
                            .text(&self.composer_tools.gif_search)
                            .placeholder_text("Tìm ảnh động GIF...")
                            .padding(Thickness::new(8.0, 5.0, 8.0, 5.0))
                            .on_text_changed(context.callback(|v: Rc<str>| {
                                Message::ComposerTool(Action::GifSearchChanged(v.to_string()))
                            })),
                        Border::new()
                            .grid_column(1)
                            .pointer_cursor(InputSystemCursorShape::Hand)
                            .allow_focus_on_interaction(false)
                            .content(action_btn_view),
                    )),
            );

        let local_ami = Self::local_ami_gif_items();
        let items: &[GifItem] = if !self.composer_tools.gif_active_query.is_empty() {
            &self.composer_tools.gif_search_results
        } else if self.composer_tools.gif_subtab == 1 {
            &local_ami
        } else {
            &self.composer_tools.gif_trending
        };
        let header_title = if !self.composer_tools.gif_active_query.is_empty() {
            format!("Kết quả GIF: {}", self.composer_tools.gif_active_query)
        } else if self.composer_tools.gif_subtab == 1 {
            "Mèo Ami (GIF)".to_string()
        } else {
            "GIF thịnh hành".to_string()
        };
        let header_row = Border::new()
            .grid_row(1)
            .padding(Thickness::new(12.0, 2.0, 12.0, 4.0))
            .content(
                label(
                    &header_title,
                    12.0,
                    palette.secondary(),
                    FontWeight::SEMI_BOLD,
                )
                .text_trimming(TextTrimming::CharacterEllipsis),
            );

        let grid_body: View = if self.composer_tools.gif_loading && items.is_empty() {
            Border::new()
                .padding(Thickness::uniform(24.0))
                .content(
                    label(
                        "Đang tải ảnh động GIF...",
                        12.5,
                        palette.secondary(),
                        FontWeight::NORMAL,
                    )
                    .horizontal_alignment(HorizontalAlignment::Center),
                )
                .into()
        } else if items.is_empty() {
            Border::new()
                .padding(Thickness::uniform(24.0))
                .content(
                    label(
                        if !self.composer_tools.gif_active_query.is_empty() {
                            "Không tìm thấy ảnh động GIF phù hợp."
                        } else {
                            "Chưa có ảnh động GIF để hiển thị."
                        },
                        12.5,
                        palette.secondary(),
                        FontWeight::NORMAL,
                    )
                    .text_alignment(TextAlignment::Center)
                    .horizontal_alignment(HorizontalAlignment::Center),
                )
                .into()
        } else {
            let subtle = zalo_subtle_resources(palette);
            let mut rows: Vec<View> = Vec::new();
            for chunk in items.iter().take(24).collect::<Vec<_>>().chunks(3) {
                let cells: Vec<View> = chunk
                    .iter()
                    .enumerate()
                    .map(|(col_idx, item)| {
                        let key = Self::gif_item_cache_key(item);
                        let thumb: View = if let Some(encoded) = self.images.get(&key) {
                            Border::new()
                                .corner_radius(6.0)
                                .content(
                                    Image::new()
                                        .source_data(encoded.clone())
                                        .width(100.0)
                                        .height(78.0)
                                        .stretch(Stretch::Uniform)
                                        .is_hit_test_visible(false),
                                )
                                .into()
                        } else {
                            Border::new()
                                .width(100.0)
                                .height(78.0)
                                .corner_radius(6.0)
                                .background(Brush::Solid(palette.quote_bg))
                                .content(
                                    label("GIF", 11.0, palette.secondary(), FontWeight::SEMI_BOLD)
                                        .horizontal_alignment(HorizontalAlignment::Center)
                                        .vertical_alignment(VerticalAlignment::Center),
                                )
                                .into()
                        };
                        Border::new()
                            .grid_column(col_idx as i32)
                            .pointer_cursor(InputSystemCursorShape::Hand)
                            .allow_focus_on_interaction(false)
                            .content(
                                Button::new()
                                    .style(ButtonStyle::Subtle)
                                    .resource_overrides(subtle.clone())
                                    .horizontal_alignment(HorizontalAlignment::Stretch)
                                    .horizontal_content_alignment(HorizontalAlignment::Center)
                                    .height(86.0)
                                    .padding(Thickness::uniform(4.0))
                                    .on_click(context.message(Message::ComposerTool(
                                        Action::SendGif((*item).clone()),
                                    )))
                                    .content(thumb)
                                    .tooltip("Gửi ảnh động GIF"),
                            )
                            .into()
                    })
                    .collect();
                rows.push(
                    Grid::new()
                        .columns([GridLength::STAR; 3])
                        .column_spacing(6.0)
                        .children(cells)
                        .into(),
                );
            }
            ScrollView::new()
                .content_orientation(ScrollingContentOrientation::Vertical)
                .horizontal_scroll_bar_visibility(ScrollingScrollBarVisibility::Hidden)
                .content(
                    Border::new()
                        .padding(Thickness::new(10.0, 4.0, 10.0, 8.0))
                        .content(StackPanel::new().spacing(6.0).children(rows)),
                )
                .into()
        };

        let subtab_btn = |title: &str, idx: u8, ctx: &mut ViewContext<Self>| -> View {
            let active = self.composer_tools.gif_subtab == idx
                && self.composer_tools.gif_active_query.is_empty();
            Border::new()
                .corner_radius(6.0)
                .background(if active {
                    palette.selected
                } else {
                    Color::transparent()
                })
                .content(
                    Button::new()
                        .style(ButtonStyle::Subtle)
                        .resource_overrides(zalo_subtle_resources(palette))
                        .height(30.0)
                        .padding(Thickness::new(12.0, 4.0, 12.0, 4.0))
                        .on_click(ctx.message(Message::ComposerTool(Action::SelectGifSubtab(idx))))
                        .content(label(
                            title,
                            11.5,
                            if active {
                                Brush::Solid(palette.link)
                            } else {
                                palette.secondary()
                            },
                            if active {
                                FontWeight::SEMI_BOLD
                            } else {
                                FontWeight::MEDIUM
                            },
                        )),
                )
                .into()
        };
        let footer = Border::new()
            .grid_row(3)
            .border_brush(palette.border_subtle_brush())
            .border_thickness(Thickness::new(0.0, 1.0, 0.0, 0.0))
            .padding(Thickness::new(8.0, 6.0, 8.0, 6.0))
            .pointer_cursor(InputSystemCursorShape::Hand)
            .allow_focus_on_interaction(false)
            .content(
                StackPanel::new()
                    .orientation(Orientation::Horizontal)
                    .spacing(6.0)
                    .children((
                        subtab_btn("Thịnh hành", 0, context),
                        subtab_btn("Mèo Ami", 1, context),
                    )),
            );

        Grid::new()
            .grid_row(1)
            .rows([
                GridLength::Auto,
                GridLength::Auto,
                GridLength::STAR,
                GridLength::Auto,
            ])
            .children((
                search_row,
                header_row,
                Border::new().grid_row(2).content(grid_body),
                footer,
            ))
            .into()
    }

    fn render_more_menu_popover(
        &self,
        is_group: bool,
        palette: &Palette,
        context: &mut ViewContext<Self>,
    ) -> View {
        let menu_row = |icon: ZaloIcon,
                        title: &str,
                        msg: Message,
                        enabled: bool,
                        ctx: &mut ViewContext<Self>|
         -> View {
            Button::new()
                .style(ButtonStyle::Subtle)
                .resource_overrides(zalo_subtle_resources(palette))
                .horizontal_alignment(HorizontalAlignment::Stretch)
                .horizontal_content_alignment(HorizontalAlignment::Left)
                .padding(Thickness::new(12.0, 9.0, 16.0, 9.0))
                .is_enabled(enabled)
                .on_click(ctx.message(msg))
                .content(
                    StackPanel::new()
                        .orientation(Orientation::Horizontal)
                        .spacing(12.0)
                        .children((
                            assets::zalo_icon(
                                icon,
                                if enabled {
                                    palette.text_primary
                                } else {
                                    palette.text_secondary
                                },
                                18.0,
                            ),
                            label(
                                title,
                                13.0,
                                if enabled {
                                    palette.primary()
                                } else {
                                    palette.secondary()
                                },
                                FontWeight::NORMAL,
                            )
                            .vertical_alignment(VerticalAlignment::Center),
                        )),
                )
                .into()
        };
        let mut items: Vec<View> = Vec::new();
        if is_group {
            items.push(menu_row(
                ZaloIcon::Poll,
                "Tạo bình chọn",
                Message::ComposerTool(Action::TogglePopover(Popover::CreatePoll)),
                true,
                context,
            ));
        }
        items.push(menu_row(
            ZaloIcon::Reminder,
            "Tạo nhắc hẹn",
            Message::ComposerTool(Action::TogglePopover(Popover::CreateReminder)),
            true,
            context,
        ));
        items.push(menu_row(
            ZaloIcon::BoardNote,
            "Tạo ghi chú",
            Message::ComposerTool(Action::TogglePopover(Popover::CreateNote)),
            true,
            context,
        ));
        items.push(
            Border::new()
                .height(1.0)
                .margin(Thickness::new(8.0, 4.0, 8.0, 4.0))
                .background(palette.border_subtle_brush())
                .into(),
        );
        items.push(menu_row(
            ZaloIcon::FolderLine,
            "Gửi thư mục",
            Message::ComposerTool(Action::AttachFolder),
            true,
            context,
        ));
        items.push(menu_row(
            ZaloIcon::Clock,
            "Hẹn giờ gửi tin nhắn",
            Message::ChatTools(chat_tools_ui::Action::NewSchedule),
            true,
            context,
        ));
        let (pop_w, _, pop_left) = crate::winui::clamp_popover_bounds(
            self.main_pane_width(),
            self.transcript_height,
            220.0,
            220.0,
            220.0,
        );
        Border::new()
            .width(pop_w)
            .margin(Thickness::new(pop_left, 0.0, 0.0, 8.0))
            .horizontal_alignment(HorizontalAlignment::Left)
            .vertical_alignment(VerticalAlignment::Bottom)
            .background(palette.header())
            .border_brush(palette.border_brush())
            .border_thickness(1.0)
            .corner_radius(10.0)
            .pointer_cursor(InputSystemCursorShape::Hand)
            .allow_focus_on_interaction(false)
            .padding(Thickness::uniform(4.0))
            .content(StackPanel::new().spacing(2.0).children(items))
            .into()
    }

    fn render_quick_messages_popover(
        &self,
        palette: &Palette,
        context: &mut ViewContext<Self>,
    ) -> View {
        let filtered = filter_quick_messages(
            &self.composer_tools.quick_messages,
            &self.composer_tools.quick_search,
        );
        let mut list_rows: Vec<View> = Vec::new();
        if filtered.is_empty() {
            list_rows.push(
                Border::new()
                    .padding(Thickness::uniform(16.0))
                    .content(
                        label(
                            "Chưa có tin nhắn nhanh. Bấm + Thêm để tạo mẫu mới.",
                            12.5,
                            palette.secondary(),
                            FontWeight::NORMAL,
                        )
                        .text_wrapping(TextWrapping::Wrap)
                        .text_alignment(TextAlignment::Center),
                    )
                    .into(),
            );
        } else {
            for item in filtered.into_iter().take(40) {
                list_rows.push(
                    Border::new()
                        .corner_radius(6.0)
                        .background(palette.quote_bg)
                        .padding(Thickness::new(8.0, 6.0, 6.0, 6.0))
                        .content(
                            Grid::new()
                                .columns([GridLength::STAR, GridLength::Auto])
                                .column_spacing(6.0)
                                .children((
                                    Button::new()
                                        .style(ButtonStyle::Subtle)
                                        .resource_overrides(zalo_subtle_resources(palette))
                                        .horizontal_alignment(HorizontalAlignment::Stretch)
                                        .horizontal_content_alignment(HorizontalAlignment::Left)
                                        .padding(Thickness::uniform(2.0))
                                        .on_click(context.message(Message::ComposerTool(
                                            Action::InsertQuickMessage(item.message.clone()),
                                        )))
                                        .content(
                                            StackPanel::new().spacing(2.0).children((
                                                label(
                                                    &format!("/{}", item.keyword),
                                                    12.0,
                                                    Brush::Solid(palette.link),
                                                    FontWeight::SEMI_BOLD,
                                                ),
                                                label(
                                                    &item.message,
                                                    12.5,
                                                    palette.primary(),
                                                    FontWeight::NORMAL,
                                                )
                                                .max_lines(2)
                                                .text_wrapping(TextWrapping::Wrap),
                                            )),
                                        ),
                                    zalo_icon_button(
                                        ZaloIcon::Trash,
                                        15.0,
                                        palette.text_secondary,
                                        palette,
                                    )
                                    .grid_column(1)
                                    .width(28.0)
                                    .height(28.0)
                                    .padding(0.0)
                                    .vertical_alignment(VerticalAlignment::Center)
                                    .on_click(context.message(Message::ComposerTool(
                                        Action::DeleteQuickMessage(item.id, item.remote_id),
                                    )))
                                    .tooltip("Xóa mẫu"),
                                )),
                        )
                        .into(),
                );
            }
        }
        let add_form: View = if self.composer_tools.quick_add_open {
            Border::new()
                .grid_row(3)
                .border_brush(palette.border_subtle_brush())
                .border_thickness(Thickness::new(0.0, 1.0, 0.0, 0.0))
                .padding(Thickness::uniform(10.0))
                .content(
                    StackPanel::new().spacing(6.0).children((
                        TextBox::new()
                            .text(&self.composer_tools.quick_new_keyword)
                            .placeholder_text("Phím tắt (vd: xc)")
                            .on_text_changed(context.callback(|v: Rc<str>| {
                                Message::ComposerTool(Action::QuickNewKeyword(v.to_string()))
                            })),
                        TextBox::new()
                            .text(&self.composer_tools.quick_new_message)
                            .placeholder_text("Nội dung tin nhắn nhanh...")
                            .accepts_return(true)
                            .text_wrapping(TextWrapping::Wrap)
                            .max_height(72.0)
                            .on_text_changed(context.callback(|v: Rc<str>| {
                                Message::ComposerTool(Action::QuickNewMessage(v.to_string()))
                            })),
                        StackPanel::new()
                            .orientation(Orientation::Horizontal)
                            .horizontal_alignment(HorizontalAlignment::Right)
                            .spacing(6.0)
                            .children((
                                zalo_neutral_button("Hủy", palette).on_click(
                                    context.message(Message::ComposerTool(Action::ToggleQuickAdd)),
                                ),
                                zalo_primary_button("Lưu", palette)
                                    .is_enabled(!self.composer_tools.busy)
                                    .on_click(
                                        context.message(Message::ComposerTool(
                                            Action::SaveQuickMessage,
                                        )),
                                    ),
                            )),
                    )),
                )
                .into()
        } else {
            Border::new().grid_row(3).height(0.0).into()
        };

        let (pop_w, pop_h, pop_left) = crate::winui::clamp_popover_bounds(
            self.main_pane_width(),
            self.transcript_height,
            360.0,
            388.0,
            16.0,
        );
        Border::new()
            .width(pop_w)
            .height(pop_h)
            .margin(Thickness::new(pop_left, 0.0, 0.0, 8.0))
            .horizontal_alignment(HorizontalAlignment::Left)
            .vertical_alignment(VerticalAlignment::Bottom)
            .background(palette.header())
            .border_brush(palette.border_brush())
            .border_thickness(1.0)
            .corner_radius(10.0)
            .content(
                Grid::new()
                    .rows([
                        GridLength::Auto,
                        GridLength::Auto,
                        GridLength::STAR,
                        GridLength::Auto,
                    ])
                    .children((
                        Border::new()
                            .grid_row(0)
                            .padding(Thickness::new(12.0, 10.0, 8.0, 6.0))
                            .content(
                                Grid::new()
                                    .columns([GridLength::STAR, GridLength::Auto])
                                    .children((
                                        label(
                                            "Tin nhắn nhanh",
                                            14.0,
                                            palette.primary(),
                                            FontWeight::SEMI_BOLD,
                                        )
                                        .vertical_alignment(VerticalAlignment::Center),
                                        zalo_primary_button("+ Thêm", palette)
                                            .grid_column(1)
                                            .padding(Thickness::new(10.0, 4.0, 10.0, 4.0))
                                            .on_click(context.message(Message::ComposerTool(
                                                Action::ToggleQuickAdd,
                                            ))),
                                    )),
                            ),
                        Border::new()
                            .grid_row(1)
                            .padding(Thickness::new(10.0, 0.0, 10.0, 8.0))
                            .content(
                                TextBox::new()
                                    .text(&self.composer_tools.quick_search)
                                    .placeholder_text("Tìm theo /phím tắt hoặc nội dung...")
                                    .on_text_changed(context.callback(|v: Rc<str>| {
                                        Message::ComposerTool(Action::QuickSearchChanged(
                                            v.to_string(),
                                        ))
                                    })),
                            ),
                        ScrollView::new()
                            .grid_row(2)
                            .content_orientation(ScrollingContentOrientation::Vertical)
                            .horizontal_scroll_bar_visibility(ScrollingScrollBarVisibility::Hidden)
                            .content(
                                Border::new()
                                    .padding(Thickness::new(10.0, 0.0, 10.0, 8.0))
                                    .content(StackPanel::new().spacing(6.0).children(list_rows)),
                            ),
                        add_form,
                    )),
            )
            .into()
    }

    fn render_bank_card_popover(&self, palette: &Palette, context: &mut ViewContext<Self>) -> View {
        let mut rows: Vec<View> = Vec::new();
        if self.composer_tools.bank_accounts.is_empty() {
            rows.push(
                Border::new()
                    .padding(Thickness::uniform(16.0))
                    .content(
                        label(
                            "Chưa có tài khoản ngân hàng đã lưu. Bấm + Thêm để lưu và gửi nhanh.",
                            12.5,
                            palette.secondary(),
                            FontWeight::NORMAL,
                        )
                        .text_wrapping(TextWrapping::Wrap)
                        .text_alignment(TextAlignment::Center),
                    )
                    .into(),
            );
        } else {
            for acc in self.composer_tools.bank_accounts.iter().take(20) {
                rows.push(
                    Border::new()
                        .corner_radius(8.0)
                        .background(palette.quote_bg)
                        .padding(Thickness::new(10.0, 7.0, 6.0, 7.0))
                        .content(
                            Grid::new()
                                .columns([GridLength::STAR, GridLength::Auto])
                                .column_spacing(6.0)
                                .children((
                                    Button::new()
                                        .style(ButtonStyle::Subtle)
                                        .resource_overrides(zalo_subtle_resources(palette))
                                        .horizontal_alignment(HorizontalAlignment::Stretch)
                                        .horizontal_content_alignment(HorizontalAlignment::Left)
                                        .padding(Thickness::uniform(2.0))
                                        .on_click(context.message(Message::ComposerTool(
                                            Action::SendBankAccount(acc.clone()),
                                        )))
                                        .content(StackPanel::new().spacing(2.0).children((
                                            label(
                                                &acc.bank_name,
                                                12.5,
                                                Brush::Solid(palette.link),
                                                FontWeight::SEMI_BOLD,
                                            ),
                                            label(
                                                &acc.bank_number,
                                                13.0,
                                                palette.primary(),
                                                FontWeight::MEDIUM,
                                            ),
                                            label(
                                                &acc.holder_name,
                                                11.5,
                                                palette.secondary(),
                                                FontWeight::NORMAL,
                                            ),
                                        ))),
                                    zalo_icon_button(
                                        ZaloIcon::Trash,
                                        15.0,
                                        palette.text_secondary,
                                        palette,
                                    )
                                    .grid_column(1)
                                    .width(28.0)
                                    .height(28.0)
                                    .padding(0.0)
                                    .vertical_alignment(VerticalAlignment::Center)
                                    .on_click(context.message(Message::ComposerTool(
                                        Action::DeleteBankAccount(acc.id, acc.remote_id),
                                    )))
                                    .tooltip("Xóa tài khoản"),
                                )),
                        )
                        .into(),
                );
            }
        }
        let add_form: View = if self.composer_tools.bank_add_open {
            let bank_chips: Vec<View> = self
                .composer_tools
                .banks
                .iter()
                .take(12)
                .map(|b| {
                    let active = self.composer_tools.bank_new_bin == b.bin;
                    Border::new()
                        .corner_radius(6.0)
                        .background(if active {
                            palette.selected
                        } else {
                            palette.quote_bg
                        })
                        .content(
                            Button::new()
                                .style(ButtonStyle::Subtle)
                                .resource_overrides(zalo_subtle_resources(palette))
                                .padding(Thickness::new(8.0, 4.0, 8.0, 4.0))
                                .on_click(context.message(Message::ComposerTool(
                                    Action::SelectBank(b.bin.clone(), b.short_name.clone()),
                                )))
                                .content(label(
                                    &b.short_name,
                                    11.0,
                                    if active {
                                        Brush::Solid(palette.link)
                                    } else {
                                        palette.secondary()
                                    },
                                    FontWeight::MEDIUM,
                                )),
                        )
                        .into()
                })
                .collect();
            Border::new()
                .grid_row(2)
                .border_brush(palette.border_subtle_brush())
                .border_thickness(Thickness::new(0.0, 1.0, 0.0, 0.0))
                .padding(Thickness::uniform(10.0))
                .content(
                    StackPanel::new().spacing(6.0).children((
                        ScrollView::new()
                            .content_orientation(ScrollingContentOrientation::Horizontal)
                            .vertical_scroll_bar_visibility(ScrollingScrollBarVisibility::Hidden)
                            .content(
                                StackPanel::new()
                                    .orientation(Orientation::Horizontal)
                                    .spacing(4.0)
                                    .children(bank_chips),
                            ),
                        TextBox::new()
                            .text(&self.composer_tools.bank_new_number)
                            .placeholder_text("Số tài khoản")
                            .on_text_changed(context.callback(|v: Rc<str>| {
                                Message::ComposerTool(Action::BankNewNumber(v.to_string()))
                            })),
                        TextBox::new()
                            .text(&self.composer_tools.bank_new_holder)
                            .placeholder_text("Tên chủ tài khoản (vd: NGUYEN VAN A)")
                            .on_text_changed(context.callback(|v: Rc<str>| {
                                Message::ComposerTool(Action::BankNewHolder(v.to_string()))
                            })),
                        StackPanel::new()
                            .orientation(Orientation::Horizontal)
                            .horizontal_alignment(HorizontalAlignment::Right)
                            .spacing(6.0)
                            .children((
                                zalo_neutral_button("Hủy", palette).on_click(
                                    context.message(Message::ComposerTool(Action::ToggleBankAdd)),
                                ),
                                zalo_primary_button("Lưu tài khoản", palette)
                                    .is_enabled(!self.composer_tools.busy)
                                    .on_click(
                                        context.message(Message::ComposerTool(
                                            Action::SaveBankAccount,
                                        )),
                                    ),
                            )),
                    )),
                )
                .into()
        } else {
            Border::new().grid_row(2).height(0.0).into()
        };

        let (pop_w, pop_h, pop_left) = crate::winui::clamp_popover_bounds(
            self.main_pane_width(),
            self.transcript_height,
            360.0,
            392.0,
            60.0,
        );
        Border::new()
            .width(pop_w)
            .height(pop_h)
            .margin(Thickness::new(pop_left, 0.0, 0.0, 8.0))
            .horizontal_alignment(HorizontalAlignment::Left)
            .vertical_alignment(VerticalAlignment::Bottom)
            .background(palette.header())
            .border_brush(palette.border_brush())
            .border_thickness(1.0)
            .corner_radius(10.0)
            .content(
                Grid::new()
                    .rows([GridLength::Auto, GridLength::STAR, GridLength::Auto])
                    .children((
                        Border::new()
                            .grid_row(0)
                            .padding(Thickness::new(12.0, 10.0, 8.0, 8.0))
                            .content(
                                Grid::new()
                                    .columns([GridLength::STAR, GridLength::Auto])
                                    .children((
                                        label(
                                            "Tài khoản ngân hàng",
                                            14.0,
                                            palette.primary(),
                                            FontWeight::SEMI_BOLD,
                                        )
                                        .vertical_alignment(VerticalAlignment::Center),
                                        zalo_primary_button("+ Thêm", palette)
                                            .grid_column(1)
                                            .padding(Thickness::new(10.0, 4.0, 10.0, 4.0))
                                            .on_click(context.message(Message::ComposerTool(
                                                Action::ToggleBankAdd,
                                            ))),
                                    )),
                            ),
                        ScrollView::new()
                            .grid_row(1)
                            .content_orientation(ScrollingContentOrientation::Vertical)
                            .horizontal_scroll_bar_visibility(ScrollingScrollBarVisibility::Hidden)
                            .content(
                                Border::new()
                                    .padding(Thickness::new(10.0, 0.0, 10.0, 8.0))
                                    .content(StackPanel::new().spacing(6.0).children(rows)),
                            ),
                        add_form,
                    )),
            )
            .into()
    }

    fn render_checkbox_row(
        checked: bool,
        text: &str,
        action: Action,
        palette: &Palette,
        context: &mut ViewContext<Self>,
    ) -> View {
        let box_view = Border::new()
            .width(18.0)
            .height(18.0)
            .corner_radius(4.0)
            .background(if checked {
                Brush::Solid(palette.link)
            } else {
                Brush::Solid(Color::transparent())
            })
            .border_brush(if checked {
                Brush::Solid(palette.link)
            } else {
                palette.border_brush()
            })
            .border_thickness(1.5)
            .content(if checked {
                assets::zalo_icon(ZaloIcon::Check, Color::rgb(255, 255, 255), 12.0)
            } else {
                Border::new().width(12.0).height(12.0).into()
            });
        Button::new()
            .style(ButtonStyle::Subtle)
            .resource_overrides(zalo_subtle_resources(palette))
            .horizontal_alignment(HorizontalAlignment::Stretch)
            .horizontal_content_alignment(HorizontalAlignment::Left)
            .padding(Thickness::new(2.0, 4.0, 2.0, 4.0))
            .on_click(context.message(Message::ComposerTool(action)))
            .content(
                StackPanel::new()
                    .orientation(Orientation::Horizontal)
                    .spacing(10.0)
                    .children((
                        box_view,
                        label(text, 13.0, palette.primary(), FontWeight::NORMAL)
                            .vertical_alignment(VerticalAlignment::Center),
                    )),
            )
            .into()
    }

    fn render_modal_shell(
        &self,
        title: &str,
        width: f64,
        body: View,
        footer: View,
        palette: &Palette,
        context: &mut ViewContext<Self>,
    ) -> View {
        let clamped_w = (self.window_width - 32.0).max(280.0).min(width);
        let clamped_h = (self.window_height - 64.0).clamp(240.0, 560.0);
        Border::new()
            .width(clamped_w)
            .max_height(clamped_h)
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
                                            title,
                                            15.0,
                                            palette.primary(),
                                            FontWeight::SEMI_BOLD,
                                        )
                                        .vertical_alignment(VerticalAlignment::Center),
                                        zalo_icon_button(
                                            ZaloIcon::Close,
                                            16.0,
                                            palette.text_secondary,
                                            palette,
                                        )
                                        .grid_column(1)
                                        .width(30.0)
                                        .height(30.0)
                                        .padding(0.0)
                                        .on_click(
                                            context.message(Message::ComposerTool(Action::Close)),
                                        ),
                                    )),
                            ),
                        Border::new().grid_row(1).content(body),
                        Border::new()
                            .grid_row(2)
                            .border_brush(palette.border_subtle_brush())
                            .border_thickness(Thickness::new(0.0, 1.0, 0.0, 0.0))
                            .padding(Thickness::new(16.0, 10.0, 16.0, 10.0))
                            .content(footer),
                    )),
            )
            .into()
    }

    fn render_contact_card_modal(
        &self,
        current_thread: &Thread,
        palette: &Palette,
        context: &mut ViewContext<Self>,
    ) -> View {
        let q = self.composer_tools.contact_search.trim().to_lowercase();
        let mut seen = HashSet::new();
        let mut rows: Vec<View> = Vec::new();
        for t in &self.threads {
            if rows.len() >= 40 {
                break;
            }
            if t.is_group
                || t.id == current_thread.id
                || t.id == self.user_uin
                || t.presentation.is_oa == Some(true)
                || t.name.trim().is_empty()
                || !seen.insert(t.id.as_str())
            {
                continue;
            }
            if !q.is_empty() && !t.name.to_lowercase().contains(&q) {
                continue;
            }
            let ava_key = t.avatar.as_deref().and_then(crate::gui::avatar_cache_key);
            rows.push(
                Border::new()
                    .corner_radius(6.0)
                    .padding(Thickness::new(6.0, 5.0, 6.0, 5.0))
                    .content(
                        Grid::new()
                            .columns([GridLength::Auto, GridLength::STAR, GridLength::Auto])
                            .column_spacing(10.0)
                            .children((
                                self.render_avatar(ava_key.as_deref(), &t.name, 34.0, palette),
                                label(&t.name, 13.0, palette.primary(), FontWeight::MEDIUM)
                                    .grid_column(1)
                                    .vertical_alignment(VerticalAlignment::Center)
                                    .max_lines(1)
                                    .text_trimming(TextTrimming::CharacterEllipsis),
                                zalo_primary_button("Gửi", palette)
                                    .grid_column(2)
                                    .padding(Thickness::new(12.0, 4.0, 12.0, 4.0))
                                    .is_enabled(!self.composer_tools.busy)
                                    .on_click(context.message(Message::ComposerTool(
                                        Action::SendContactCard(t.id.clone(), t.name.clone()),
                                    ))),
                            )),
                    )
                    .into(),
            );
        }
        if rows.is_empty() {
            rows.push(
                Border::new()
                    .padding(Thickness::uniform(18.0))
                    .content(
                        label(
                            "Không tìm thấy liên hệ phù hợp.",
                            12.5,
                            palette.secondary(),
                            FontWeight::NORMAL,
                        )
                        .horizontal_alignment(HorizontalAlignment::Center),
                    )
                    .into(),
            );
        }
        let body = Grid::new()
            .rows([GridLength::Auto, GridLength::STAR])
            .children((
                Border::new()
                    .grid_row(0)
                    .padding(Thickness::new(14.0, 10.0, 14.0, 8.0))
                    .content(
                        TextBox::new()
                            .text(&self.composer_tools.contact_search)
                            .placeholder_text("Tìm bạn bè để gửi danh thiếp...")
                            .on_text_changed(context.callback(|v: Rc<str>| {
                                Message::ComposerTool(Action::ContactSearchChanged(v.to_string()))
                            })),
                    ),
                ScrollView::new()
                    .grid_row(1)
                    .content_orientation(ScrollingContentOrientation::Vertical)
                    .horizontal_scroll_bar_visibility(ScrollingScrollBarVisibility::Hidden)
                    .content(
                        Border::new()
                            .padding(Thickness::new(10.0, 0.0, 10.0, 10.0))
                            .content(StackPanel::new().spacing(4.0).children(rows)),
                    ),
            ))
            .into();
        let footer = StackPanel::new()
            .orientation(Orientation::Horizontal)
            .horizontal_alignment(HorizontalAlignment::Right)
            .children((zalo_neutral_button("Đóng", palette)
                .on_click(context.message(Message::ComposerTool(Action::Close))),))
            .into();
        self.render_modal_shell("Gửi danh thiếp", 400.0, body, footer, palette, context)
    }

    fn render_create_poll_modal(&self, palette: &Palette, context: &mut ViewContext<Self>) -> View {
        let mut fields: Vec<View> = vec![
            label(
                "Chủ đề bình chọn",
                12.5,
                palette.secondary(),
                FontWeight::SEMI_BOLD,
            )
            .into(),
            TextBox::new()
                .text(&self.composer_tools.poll_question)
                .placeholder_text("Đặt câu hỏi bình chọn")
                .on_text_changed(context.callback(|v: Rc<str>| {
                    Message::ComposerTool(Action::PollQuestionChanged(v.to_string()))
                }))
                .into(),
            label(
                "Các lựa chọn",
                12.5,
                palette.secondary(),
                FontWeight::SEMI_BOLD,
            )
            .into(),
        ];
        for (idx, opt) in self.composer_tools.poll_options.iter().enumerate() {
            let can_remove = self.composer_tools.poll_options.len() > 2;
            let remove_btn: View = if can_remove {
                View::from(
                    zalo_icon_button(ZaloIcon::Close, 14.0, palette.text_secondary, palette)
                        .grid_column(1)
                        .width(28.0)
                        .height(28.0)
                        .padding(0.0)
                        .on_click(
                            context.message(Message::ComposerTool(Action::PollRemoveOption(idx))),
                        ),
                )
            } else {
                View::from(Border::new().grid_column(1).width(0.0))
            };
            fields.push(
                Grid::new()
                    .columns([GridLength::STAR, GridLength::Auto])
                    .column_spacing(6.0)
                    .children((
                        TextBox::new()
                            .text(opt)
                            .placeholder_text(format!("Lựa chọn {}", idx + 1))
                            .on_text_changed(context.callback(move |v: Rc<str>| {
                                Message::ComposerTool(Action::PollOptionChanged(idx, v.to_string()))
                            })),
                        remove_btn,
                    ))
                    .into(),
            );
        }
        if self.composer_tools.poll_options.len() < 8 {
            fields.push(
                zalo_neutral_button("+ Thêm lựa chọn", palette)
                    .horizontal_alignment(HorizontalAlignment::Left)
                    .on_click(context.message(Message::ComposerTool(Action::PollAddOption)))
                    .into(),
            );
        }
        fields.push(Self::render_checkbox_row(
            self.composer_tools.poll_multi,
            "Chọn nhiều phương án",
            Action::PollToggleMulti,
            palette,
            context,
        ));
        fields.push(Self::render_checkbox_row(
            self.composer_tools.poll_allow_add,
            "Cho phép thành viên thêm phương án",
            Action::PollToggleAllowAdd,
            palette,
            context,
        ));
        fields.push(Self::render_checkbox_row(
            self.composer_tools.poll_anonymous,
            "Ẩn người bình chọn",
            Action::PollToggleAnonymous,
            palette,
            context,
        ));
        fields.push(Self::render_checkbox_row(
            self.composer_tools.poll_pin,
            "Ghim lên đầu trò chuyện",
            Action::PollTogglePin,
            palette,
            context,
        ));
        let body = ScrollView::new()
            .content_orientation(ScrollingContentOrientation::Vertical)
            .horizontal_scroll_bar_visibility(ScrollingScrollBarVisibility::Hidden)
            .content(
                Border::new()
                    .padding(Thickness::uniform(16.0))
                    .content(StackPanel::new().spacing(8.0).children(fields)),
            )
            .into();
        let footer = StackPanel::new()
            .orientation(Orientation::Horizontal)
            .horizontal_alignment(HorizontalAlignment::Right)
            .spacing(8.0)
            .children((
                zalo_neutral_button("Hủy", palette)
                    .on_click(context.message(Message::ComposerTool(Action::Close))),
                zalo_primary_button("Tạo bình chọn", palette)
                    .is_enabled(!self.composer_tools.busy)
                    .on_click(context.message(Message::ComposerTool(Action::SubmitPoll))),
            ))
            .into();
        self.render_modal_shell("Tạo bình chọn", 440.0, body, footer, palette, context)
    }

    fn render_create_reminder_modal(
        &self,
        is_group: bool,
        palette: &Palette,
        context: &mut ViewContext<Self>,
    ) -> View {
        let presets = [
            (SchedulePreset::In15Minutes, "15 phút nữa"),
            (SchedulePreset::In1Hour, "1 giờ nữa"),
            (SchedulePreset::Tomorrow08h, "8:00 ngày mai"),
        ];
        let preset_btns: Vec<View> = presets
            .into_iter()
            .map(|(preset, text)| {
                let active = self.composer_tools.reminder_preset == Some(preset);
                Border::new()
                    .corner_radius(6.0)
                    .background(if active {
                        palette.selected
                    } else {
                        palette.quote_bg
                    })
                    .content(
                        Button::new()
                            .style(ButtonStyle::Subtle)
                            .resource_overrides(zalo_subtle_resources(palette))
                            .padding(Thickness::new(10.0, 5.0, 10.0, 5.0))
                            .on_click(context.message(Message::ComposerTool(
                                Action::ReminderSelectPreset(preset),
                            )))
                            .content(label(
                                text,
                                12.0,
                                if active {
                                    Brush::Solid(palette.link)
                                } else {
                                    palette.primary()
                                },
                                FontWeight::MEDIUM,
                            )),
                    )
                    .into()
            })
            .collect();
        let repeats = [
            (0, "Không lặp"),
            (1, "Hàng ngày"),
            (2, "Hàng tuần"),
            (3, "Hàng tháng"),
        ];
        let repeat_btns: Vec<View> =
            repeats
                .into_iter()
                .map(|(val, text)| {
                    let active = self.composer_tools.reminder_repeat == val;
                    Border::new()
                        .corner_radius(6.0)
                        .background(if active {
                            palette.selected
                        } else {
                            palette.quote_bg
                        })
                        .content(
                            Button::new()
                                .style(ButtonStyle::Subtle)
                                .resource_overrides(zalo_subtle_resources(palette))
                                .padding(Thickness::new(9.0, 5.0, 9.0, 5.0))
                                .on_click(context.message(Message::ComposerTool(
                                    Action::ReminderSelectRepeat(val),
                                )))
                                .content(label(
                                    text,
                                    11.5,
                                    if active {
                                        Brush::Solid(palette.link)
                                    } else {
                                        palette.primary()
                                    },
                                    FontWeight::MEDIUM,
                                )),
                        )
                        .into()
                })
                .collect();
        let mut fields: Vec<View> = vec![
            label(
                "Nội dung nhắc hẹn",
                12.5,
                palette.secondary(),
                FontWeight::SEMI_BOLD,
            )
            .into(),
            TextBox::new()
                .text(&self.composer_tools.reminder_title)
                .placeholder_text("Nhập nội dung cần nhắc")
                .on_text_changed(context.callback(|v: Rc<str>| {
                    Message::ComposerTool(Action::ReminderTitleChanged(v.to_string()))
                }))
                .into(),
            label(
                "Thời gian nhắc",
                12.5,
                palette.secondary(),
                FontWeight::SEMI_BOLD,
            )
            .into(),
            StackPanel::new()
                .orientation(Orientation::Horizontal)
                .spacing(6.0)
                .children(preset_btns)
                .into(),
            TextBox::new()
                .text(&self.composer_tools.reminder_when)
                .placeholder_text("Hoặc nhập tay: HH:MM DD/MM/YYYY")
                .on_text_changed(context.callback(|v: Rc<str>| {
                    Message::ComposerTool(Action::ReminderWhenChanged(v.to_string()))
                }))
                .into(),
            label("Lặp lại", 12.5, palette.secondary(), FontWeight::SEMI_BOLD).into(),
            StackPanel::new()
                .orientation(Orientation::Horizontal)
                .spacing(6.0)
                .children(repeat_btns)
                .into(),
        ];
        if is_group {
            fields.push(Self::render_checkbox_row(
                self.composer_tools.reminder_pin,
                "Ghim lên đầu trò chuyện",
                Action::ReminderTogglePin,
                palette,
                context,
            ));
        }
        let body = ScrollView::new()
            .content_orientation(ScrollingContentOrientation::Vertical)
            .horizontal_scroll_bar_visibility(ScrollingScrollBarVisibility::Hidden)
            .content(
                Border::new()
                    .padding(Thickness::uniform(16.0))
                    .content(StackPanel::new().spacing(8.0).children(fields)),
            )
            .into();
        let footer = StackPanel::new()
            .orientation(Orientation::Horizontal)
            .horizontal_alignment(HorizontalAlignment::Right)
            .spacing(8.0)
            .children((
                zalo_neutral_button("Hủy", palette)
                    .on_click(context.message(Message::ComposerTool(Action::Close))),
                zalo_primary_button("Tạo nhắc hẹn", palette)
                    .is_enabled(!self.composer_tools.busy)
                    .on_click(context.message(Message::ComposerTool(Action::SubmitReminder))),
            ))
            .into();
        self.render_modal_shell("Tạo nhắc hẹn", 440.0, body, footer, palette, context)
    }

    fn render_create_note_modal(
        &self,
        is_group: bool,
        palette: &Palette,
        context: &mut ViewContext<Self>,
    ) -> View {
        let mut fields: Vec<View> = vec![
            label(
                "Nội dung ghi chú",
                12.5,
                palette.secondary(),
                FontWeight::SEMI_BOLD,
            )
            .into(),
            TextBox::new()
                .text(&self.composer_tools.note_title)
                .placeholder_text("Nhập nội dung ghi chú...")
                .accepts_return(true)
                .text_wrapping(TextWrapping::Wrap)
                .min_height(108.0)
                .max_height(200.0)
                .on_text_changed(context.callback(|v: Rc<str>| {
                    Message::ComposerTool(Action::NoteTitleChanged(v.to_string()))
                }))
                .into(),
        ];
        if is_group {
            fields.push(Self::render_checkbox_row(
                self.composer_tools.note_pin,
                "Ghim lên đầu trò chuyện",
                Action::NoteTogglePin,
                palette,
                context,
            ));
        }
        let body = ScrollView::new()
            .content_orientation(ScrollingContentOrientation::Vertical)
            .horizontal_scroll_bar_visibility(ScrollingScrollBarVisibility::Hidden)
            .content(
                Border::new()
                    .padding(Thickness::uniform(16.0))
                    .content(StackPanel::new().spacing(8.0).children(fields)),
            )
            .into();
        let footer = StackPanel::new()
            .orientation(Orientation::Horizontal)
            .horizontal_alignment(HorizontalAlignment::Right)
            .spacing(8.0)
            .children((
                zalo_neutral_button("Hủy", palette)
                    .on_click(context.message(Message::ComposerTool(Action::Close))),
                zalo_primary_button("Tạo ghi chú", palette)
                    .is_enabled(!self.composer_tools.busy)
                    .on_click(context.message(Message::ComposerTool(Action::SubmitNote))),
            ))
            .into();
        self.render_modal_shell("Tạo ghi chú", 420.0, body, footer, palette, context)
    }
}
