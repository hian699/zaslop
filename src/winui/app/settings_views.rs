use std::rc::Rc;

use windows_reactor::*;

use crate::gui::{TrayBubbleMode, UiLang, WorkerCmd};
use crate::winui::util::Palette;

use super::sidebar_org::HiddenPinAction;
use super::views::{
    label, settings_action_button, settings_combo, settings_note, settings_row, settings_section,
    zalo_danger_button, zalo_neutral_button, zalo_primary_button, zalo_switch,
};
use super::{BannerKind, Message, WinUiApp};

const ACCENT_SWATCHES: [(&str, &str); 7] = [
    ("#0068FF", "Zalo Blue"),
    ("#2F855A", "Emerald"),
    ("#D97706", "Amber"),
    ("#C53030", "Crimson"),
    ("#6B46C1", "Violet"),
    ("#0086B3", "Cyan"),
    ("#B83280", "Rose"),
];

#[derive(Default)]
pub(super) struct State {
    pub(super) quick_reply_draft: String,
    pub(super) llm_status: String,
    pub(super) storage_status: String,
    pub(super) custom_primary_draft: String,
    pub(super) custom_accent_draft: String,
    pub(super) custom_bubble_out_draft: String,
    pub(super) custom_bubble_in_draft: String,
    pub(super) multi_profile_draft: String,
    pub(super) drafts_seeded: bool,
}

#[derive(Clone)]
pub(in crate::winui) enum Action {
    MultiProfileChanged(String),
    LaunchMultiProfile,
    ShowBirthdaySelected(usize),
    ShowOnlineToggled(bool),
    ShowSeenToggled(bool),
    AllowMessageFromSelected(usize),
    AllowSearchByPhoneToggled(bool),
    FriendSrcQrToggled(bool),
    FriendSrcGroupToggled(bool),
    FriendSrcCardToggled(bool),
    OpenHiddenPin(HiddenPinAction),
    ImportLegacyHistory(bool),
    RescanStorage,
    ClearStorageCache,
    RelocateStorage,
    ScrollSpeedChanged(f64),
    AnimationsToggled(bool),
    SelectAccentSwatch(&'static str),
    CustomHexChanged(u8, String),
    ApplyCustomColors,
    ResetCustomColors,
    ToggleAvatarWallpaper(bool),
    ExportThemeTemplate,
    ExportCustomStickersTemplate,
    TrayBubbleModeSelected(usize),
    SplitPriorityInboxToggled(bool),
    QuickMessagesToggled(bool),
    QuickReplyToggled(bool),
    QuickReplyDraftChanged(String),
    AddQuickReplyItem,
    RemoveQuickReplyItem(usize),
    SuggestStickersToggled(bool),
    StickerKeywordSearchToggled(bool),
    SuggestMentionsToggled(bool),
    EnableGifSearchToggled(bool),
    ExcelPasteModeSelected(usize),
    RescanMediaDevices,
    DisableProxy,
    ExportAutoreplyRules,
    LlmBaseUrlChanged(String),
    LlmApiKeyChanged(String),
    LlmModelChanged(String),
    SyncOpencodeLlm,
    TestLlmConnection,
    OpenGithubReleases,
    StatusMessage(String),
}

impl WinUiApp {
    pub(super) fn seed_settings_ext_drafts(&mut self) {
        if self.settings_ext.drafts_seeded {
            return;
        }
        self.settings_ext.drafts_seeded = true;
        self.settings_ext.custom_primary_draft = self
            .settings
            .custom_primary_color
            .clone()
            .unwrap_or_default();
        self.settings_ext.custom_accent_draft = self
            .settings
            .custom_accent_color
            .clone()
            .unwrap_or_default();
        self.settings_ext.custom_bubble_out_draft = self
            .settings
            .custom_bubble_out_bg
            .clone()
            .unwrap_or_default();
        self.settings_ext.custom_bubble_in_draft = self
            .settings
            .custom_bubble_in_bg
            .clone()
            .unwrap_or_default();
        self.settings_ext.multi_profile_draft = self.settings.multi_profile_name.clone();
    }

    pub(super) fn update_settings_ext(
        &mut self,
        action: Action,
        context: &ComponentContext<Self>,
    ) {
        match action {
            Action::MultiProfileChanged(v) => {
                self.settings_ext.multi_profile_draft = v.clone();
                self.settings.multi_profile_name = v;
            }
            Action::LaunchMultiProfile => {
                let name = self.settings.multi_profile_name.trim().to_owned();
                if name.is_empty() {
                    self.set_banner(BannerKind::Warning, "Nhập tên profile trước khi mở.");
                    return;
                }
                if let Ok(exe) = std::env::current_exe() {
                    let _ = std::process::Command::new(exe)
                        .arg("--profile")
                        .arg(&name)
                        .spawn();
                    self.save_settings();
                    self.set_banner(
                        BannerKind::Info,
                        format!("Đã khởi chạy phiên phụ “{name}”."),
                    );
                }
            }
            Action::ShowBirthdaySelected(idx) => {
                self.settings.show_birthday = match idx {
                    1 => "Ngày tháng năm",
                    2 => "Ngày tháng",
                    _ => "Không hiện",
                }
                .to_owned();
                self.save_settings();
            }
            Action::ShowOnlineToggled(v) => {
                self.settings.show_online_status = v;
                self.save_settings();
            }
            Action::ShowSeenToggled(v) => {
                self.settings.show_seen_status = v;
                self.save_settings();
            }
            Action::AllowMessageFromSelected(idx) => {
                self.settings.allow_message_from = match idx {
                    1 => "Bạn bè",
                    _ => "Tất cả mọi người",
                }
                .to_owned();
                self.save_settings();
            }
            Action::AllowSearchByPhoneToggled(v) => {
                self.settings.allow_search_by_phone = v;
                self.save_settings();
            }
            Action::FriendSrcQrToggled(v) => {
                self.settings.friend_src_qr = v;
                self.save_settings();
            }
            Action::FriendSrcGroupToggled(v) => {
                self.settings.friend_src_group = v;
                self.save_settings();
            }
            Action::FriendSrcCardToggled(v) => {
                self.settings.friend_src_card = v;
                self.save_settings();
            }
            Action::OpenHiddenPin(pin_action) => {
                self.update_sidebar_org(super::sidebar_org::Action::OpenHiddenPin(pin_action));
            }
            Action::ImportLegacyHistory(is_dir) => {
                let uin = self.user_uin.clone();
                if !crate::account_manager::is_safe_uin(&uin) {
                    return;
                }
                let completion = context.completion();
                let _ = std::thread::Builder::new()
                    .name("winui-import-history".into())
                    .spawn(move || {
                        let picked = if is_dir {
                            crate::gui::winui_bridge::pick_native_folder_dialog()
                        } else {
                            crate::gui::winui_bridge::pick_native_file_dialog(false, false)
                                .into_iter()
                                .next()
                        };
                        let Some(path) = picked else {
                            return;
                        };
                        let dst = crate::store::db_path_for_account(&uin);
                        let msg = match crate::store::import_history_from_path(&path, &dst) {
                            Ok(rep) => format!(
                                "Đã nhập {} tin nhắn ({} hội thoại).",
                                rep.messages_imported, rep.threads_imported
                            ),
                            Err(e) => format!("Lỗi nhập lịch sử: {e}"),
                        };
                        let _ = completion.complete(Message::SettingsExt(Action::StatusMessage(msg)));
                    });
            }
            Action::RescanStorage => {
                crate::storage_manager::trigger_scan();
                self.settings_ext.storage_status = "Đang quét lại dung lượng...".to_owned();
            }
            Action::ClearStorageCache => {
                let freed = crate::storage_manager::clear_all_caches();
                crate::storage_manager::trigger_scan();
                self.set_banner(
                    BannerKind::Success,
                    format!(
                        "Đã dọn {} bộ nhớ đệm.",
                        crate::storage_manager::format_bytes(freed)
                    ),
                );
            }
            Action::RelocateStorage => {
                let completion = context.completion();
                let _ = std::thread::Builder::new()
                    .name("winui-relocate-storage".into())
                    .spawn(move || {
                        let Some(dir) = crate::gui::winui_bridge::pick_native_folder_dialog() else {
                            return;
                        };
                        let msg = match crate::storage_manager::relocate_storage_root(&dir) {
                            Ok(()) => format!("Đã chuyển thư mục lưu trữ sang {}", dir.display()),
                            Err(e) => format!("Không thể chuyển thư mục lưu trữ: {e}"),
                        };
                        let _ = completion.complete(Message::SettingsExt(Action::StatusMessage(msg)));
                    });
            }
            Action::ScrollSpeedChanged(val) => {
                if val.is_finite() {
                    self.settings.scroll_speed = val.clamp(0.5, 4.0) as f32;
                    self.save_settings();
                }
            }
            Action::AnimationsToggled(v) => {
                self.settings.animations_enabled = v;
                self.save_settings();
            }
            Action::SelectAccentSwatch(hex) => {
                self.settings.custom_primary_color = Some(hex.to_owned());
                self.settings_ext.custom_primary_draft = hex.to_owned();
                self.save_settings();
            }
            Action::CustomHexChanged(slot, val) => match slot {
                0 => self.settings_ext.custom_primary_draft = val,
                1 => self.settings_ext.custom_accent_draft = val,
                2 => self.settings_ext.custom_bubble_out_draft = val,
                _ => self.settings_ext.custom_bubble_in_draft = val,
            },
            Action::ApplyCustomColors => {
                let clean = |s: &str| -> Option<String> {
                    let t = s.trim();
                    if t.is_empty() {
                        None
                    } else {
                        Some(t.to_owned())
                    }
                };
                self.settings.custom_primary_color =
                    clean(&self.settings_ext.custom_primary_draft);
                self.settings.custom_accent_color = clean(&self.settings_ext.custom_accent_draft);
                self.settings.custom_bubble_out_bg =
                    clean(&self.settings_ext.custom_bubble_out_draft);
                self.settings.custom_bubble_in_bg =
                    clean(&self.settings_ext.custom_bubble_in_draft);
                self.save_settings();
                self.set_banner(BannerKind::Success, "Đã áp dụng bảng màu tùy chỉnh.");
            }
            Action::ResetCustomColors => {
                self.settings.custom_primary_color = None;
                self.settings.custom_accent_color = None;
                self.settings.custom_bubble_out_bg = None;
                self.settings.custom_bubble_in_bg = None;
                self.settings_ext.custom_primary_draft.clear();
                self.settings_ext.custom_accent_draft.clear();
                self.settings_ext.custom_bubble_out_draft.clear();
                self.settings_ext.custom_bubble_in_draft.clear();
                self.save_settings();
            }
            Action::ToggleAvatarWallpaper(v) => {
                self.settings.use_avatar_as_wallpaper = v;
                self.save_settings();
            }
            Action::ExportThemeTemplate => {
                match crate::gui::winui_bridge::export_theme_template("theme.json") {
                    Ok(()) => self.set_banner(BannerKind::Success, "Đã xuất mẫu theme.json."),
                    Err(e) => {
                        self.set_banner(BannerKind::Error, format!("Lỗi xuất theme.json: {e}"))
                    }
                }
            }
            Action::ExportCustomStickersTemplate => {
                match crate::gui::winui_bridge::export_custom_stickers_template(
                    "custom_stickers.json",
                ) {
                    Ok(()) => {
                        self.set_banner(BannerKind::Success, "Đã xuất mẫu custom_stickers.json.")
                    }
                    Err(e) => self.set_banner(
                        BannerKind::Error,
                        format!("Lỗi xuất custom_stickers.json: {e}"),
                    ),
                }
            }
            Action::TrayBubbleModeSelected(idx) => {
                self.settings.tray_bubble_mode = match idx {
                    1 => TrayBubbleMode::Simple,
                    2 => TrayBubbleMode::Off,
                    _ => TrayBubbleMode::Full,
                };
                self.save_settings();
            }
            Action::SplitPriorityInboxToggled(v) => {
                self.settings.split_priority_inbox = v;
                self.mark_sidebar_dirty();
                self.save_settings();
            }
            Action::QuickMessagesToggled(v) => {
                self.settings.quick_messages_enabled = v;
                self.save_settings();
            }
            Action::QuickReplyToggled(v) => {
                self.settings.quick_reply_enabled = v;
                self.save_settings();
            }
            Action::QuickReplyDraftChanged(v) => {
                self.settings_ext.quick_reply_draft = v;
            }
            Action::AddQuickReplyItem => {
                let text = self.settings_ext.quick_reply_draft.trim().to_owned();
                if !text.is_empty() && !self.settings.quick_reply_items.contains(&text) {
                    self.settings.quick_reply_items.push(text);
                    self.settings_ext.quick_reply_draft.clear();
                    self.save_settings();
                }
            }
            Action::RemoveQuickReplyItem(idx) => {
                if idx < self.settings.quick_reply_items.len() {
                    self.settings.quick_reply_items.remove(idx);
                    self.save_settings();
                }
            }
            Action::SuggestStickersToggled(v) => {
                self.settings.suggest_stickers_while_typing = v;
                self.save_settings();
            }
            Action::StickerKeywordSearchToggled(v) => {
                self.settings.enable_sticker_keyword_search = v;
                self.save_settings();
            }
            Action::SuggestMentionsToggled(v) => {
                self.settings.suggest_mentions = v;
                self.save_settings();
            }
            Action::EnableGifSearchToggled(v) => {
                self.settings.enable_gif_search = v;
                self.save_settings();
            }
            Action::ExcelPasteModeSelected(idx) => {
                self.settings.excel_paste_mode = match idx {
                    0 => "image",
                    1 => "text",
                    _ => "ask",
                }
                .to_owned();
                self.save_settings();
            }
            Action::RescanMediaDevices => {
                let _ = crate::media::list_media_devices_nonblocking(true);
                self.set_banner(BannerKind::Info, "Đang quét lại micrô và camera...");
            }
            Action::DisableProxy => {
                self.proxy_input.clear();
                self.settings.proxy_url.clear();
                self.save_settings();
                let _ = Self::send_worker(WorkerCmd::SetProxy {
                    proxy_url: String::new(),
                });
                self.set_banner(BannerKind::Success, "Đã tắt proxy.");
            }
            Action::ExportAutoreplyRules => {
                let mut rules = crate::api_mcp::load_autoreply_rules();
                if rules.is_empty() {
                    rules.push(crate::api_mcp::AutoReplyRule {
                        id: "default_busy".into(),
                        keyword: "/busy".into(),
                        match_mode: "contains".into(),
                        reply_text: "Hiện mình đang bận, mình sẽ phản hồi sớm nhé!".into(),
                        enabled: false,
                        scope: "direct".into(),
                    });
                }
                match crate::api_mcp::save_autoreply_rules(&rules) {
                    Ok(()) => self.set_banner(
                        BannerKind::Success,
                        "Đã xuất mẫu autoreply_rules.json.",
                    ),
                    Err(e) => self.set_banner(
                        BannerKind::Error,
                        format!("Lỗi lưu autoreply_rules.json: {e}"),
                    ),
                }
            }
            Action::LlmBaseUrlChanged(v) => {
                self.settings.llm_base_url = v;
                self.save_settings();
            }
            Action::LlmApiKeyChanged(v) => {
                self.settings.llm_api_key = v;
                self.save_settings();
            }
            Action::LlmModelChanged(v) => {
                self.settings.llm_model = v;
                self.save_settings();
            }
            Action::SyncOpencodeLlm => {
                if let Some((mref, url)) = crate::llm::opencode_model_info() {
                    let id = crate::llm::parse_opencode_model(&mref)
                        .map(|(_, m)| m)
                        .unwrap_or_default();
                    self.settings.llm_base_url = url;
                    if !id.is_empty() {
                        self.settings.llm_model = id;
                    }
                    self.save_settings();
                    self.settings_ext.llm_status = format!("Đã đồng bộ {mref}");
                } else {
                    self.settings_ext.llm_status = "Không tìm thấy ~/.config/opencode/opencode.json".to_owned();
                }
            }
            Action::TestLlmConnection => {
                let ep = crate::llm::UnifiedProvider::from_settings(
                    &self.settings.llm_base_url,
                    &self.settings.llm_api_key,
                    &self.settings.llm_model,
                )
                .ep;
                self.settings_ext.llm_status = format!("{} · {} ({})", ep.source, ep.model, ep.base_url);
            }
            Action::OpenGithubReleases => {
                if let Err(err) =
                    crate::gui::messages::open_external_url("https://github.com/hian101/zaslop/releases")
                {
                    self.set_banner(BannerKind::Error, err);
                }
            }
            Action::StatusMessage(msg) => {
                self.settings_ext.storage_status = msg.clone();
                self.set_banner(BannerKind::Info, msg);
            }
        }
    }

    pub(super) fn append_extended_settings_sections(
        &self,
        category: usize,
        lang: UiLang,
        palette: &Palette,
        body: &mut Vec<View>,
        context: &mut ViewContext<Self>,
    ) {
        match category {
            0 => {
                body.push(settings_section(
                    lang.pick("Hồ sơ đa tài khoản", "Multi-profile launcher"),
                    vec![
                        settings_row(
                            lang.pick("Tên profile phụ", "Secondary profile name"),
                            TextBox::new()
                                .min_width(140.0)
                                .max_width(220.0)
                                .text(&self.settings.multi_profile_name)
                                .placeholder_text("acc2")
                                .on_text_changed(context.callback(|v: Rc<str>| {
                                    Message::SettingsExt(Action::MultiProfileChanged(v.to_string()))
                                }))
                                .into(),
                            palette,
                        ),
                        settings_row(
                            lang.pick("Khởi chạy phiên riêng", "Launch isolated instance"),
                            settings_action_button(
                                lang.pick("Mở profile", "Launch profile"),
                                false,
                                palette,
                                context.message(Message::SettingsExt(Action::LaunchMultiProfile)),
                            ),
                            palette,
                        ),
                    ],
                    palette,
                ));
            }
            2 => {
                let bday_idx = match self.settings.show_birthday.as_str() {
                    "Ngày tháng năm" => Some(1),
                    "Ngày tháng" => Some(2),
                    _ => Some(0),
                };
                let allow_msg_idx = if self.settings.allow_message_from == "Bạn bè" {
                    Some(1)
                } else {
                    Some(0)
                };
                body.push(settings_section(
                    lang.pick("Hiển thị & Tìm kiếm", "Visibility & Search"),
                    vec![
                        settings_row(
                            lang.pick("Hiển thị ngày sinh", "Show birthday"),
                            settings_combo(
                                "Hiển thị ngày sinh",
                                ["Không hiện", "Ngày tháng năm", "Ngày tháng"],
                                bday_idx,
                                context.callback(|i: Option<usize>| {
                                    Message::SettingsExt(Action::ShowBirthdaySelected(
                                        i.unwrap_or(0),
                                    ))
                                }),
                            ),
                            palette,
                        ),
                        settings_row(
                            lang.pick("Hiển thị trạng thái truy cập", "Show online status"),
                            zalo_switch(
                                "Hiển thị trạng thái truy cập",
                                self.settings.show_online_status,
                                palette,
                                context.callback(|v| Message::SettingsExt(Action::ShowOnlineToggled(v))),
                            ),
                            palette,
                        ),
                        settings_row(
                            lang.pick("Hiển thị trạng thái đã xem", "Show read receipts"),
                            zalo_switch(
                                "Hiển thị trạng thái đã xem",
                                self.settings.show_seen_status,
                                palette,
                                context.callback(|v| Message::SettingsExt(Action::ShowSeenToggled(v))),
                            ),
                            palette,
                        ),
                        settings_row(
                            lang.pick("Nhận tin nhắn từ", "Allow messages from"),
                            settings_combo(
                                "Nhận tin nhắn từ",
                                ["Tất cả mọi người", "Bạn bè"],
                                allow_msg_idx,
                                context.callback(|i: Option<usize>| {
                                    Message::SettingsExt(Action::AllowMessageFromSelected(
                                        i.unwrap_or(0),
                                    ))
                                }),
                            ),
                            palette,
                        ),
                        settings_row(
                            lang.pick("Cho phép tìm qua số điện thoại", "Allow search by phone"),
                            zalo_switch(
                                "Cho phép tìm qua số điện thoại",
                                self.settings.allow_search_by_phone,
                                palette,
                                context.callback(|v| {
                                    Message::SettingsExt(Action::AllowSearchByPhoneToggled(v))
                                }),
                            ),
                            palette,
                        ),
                        settings_row(
                            lang.pick("Nguồn kết bạn: Mã QR", "Friend source: QR code"),
                            zalo_switch(
                                "Nguồn kết bạn: Mã QR",
                                self.settings.friend_src_qr,
                                palette,
                                context.callback(|v| Message::SettingsExt(Action::FriendSrcQrToggled(v))),
                            ),
                            palette,
                        ),
                        settings_row(
                            lang.pick("Nguồn kết bạn: Nhóm chung", "Friend source: Group"),
                            zalo_switch(
                                "Nguồn kết bạn: Nhóm chung",
                                self.settings.friend_src_group,
                                palette,
                                context.callback(|v| {
                                    Message::SettingsExt(Action::FriendSrcGroupToggled(v))
                                }),
                            ),
                            palette,
                        ),
                        settings_row(
                            lang.pick("Nguồn kết bạn: Danh thiếp", "Friend source: Card"),
                            zalo_switch(
                                "Nguồn kết bạn: Danh thiếp",
                                self.settings.friend_src_card,
                                palette,
                                context.callback(|v| {
                                    Message::SettingsExt(Action::FriendSrcCardToggled(v))
                                }),
                            ),
                            palette,
                        ),
                    ],
                    palette,
                ));
                let has_pin = self.settings.has_hidden_chat_pin();
                body.push(settings_section(
                    lang.pick("PIN trò chuyện ẩn (4 số)", "Hidden chat PIN (4 digits)"),
                    vec![settings_row(
                        if has_pin {
                            lang.pick("Đang bật bảo vệ bằng mã PIN", "PIN protection is enabled")
                        } else {
                            lang.pick("Chưa thiết lập mã PIN", "No PIN configured")
                        },
                        StackPanel::new()
                            .orientation(Orientation::Horizontal)
                            .spacing(6.0)
                            .children(if has_pin {
                                vec![
                                    zalo_neutral_button(lang.pick("Đổi PIN", "Change PIN"), palette)
                                        .on_click(context.message(Message::SettingsExt(
                                            Action::OpenHiddenPin(HiddenPinAction::Change),
                                        )))
                                        .into(),
                                    zalo_danger_button(lang.pick("Tắt PIN", "Disable PIN"), palette, true)
                                        .on_click(context.message(Message::SettingsExt(
                                            Action::OpenHiddenPin(HiddenPinAction::Disable),
                                        )))
                                        .into(),
                                ]
                            } else {
                                vec![zalo_primary_button(lang.pick("Thiết lập PIN", "Set PIN"), palette)
                                    .on_click(context.message(Message::SettingsExt(
                                        Action::OpenHiddenPin(HiddenPinAction::Setup),
                                    )))
                                    .into()]
                            })
                            .into(),
                        palette,
                    )],
                    palette,
                ));
            }
            3 => {
                body.push(settings_section(
                    lang.pick("Nhập lịch sử cũ", "Legacy history import"),
                    vec![
                        settings_row(
                            lang.pick("Nhập từ tệp SQLite/JSON hoặc thư mục", "Import from file or folder"),
                            StackPanel::new()
                                .orientation(Orientation::Horizontal)
                                .spacing(6.0)
                                .children((
                                    zalo_neutral_button(lang.pick("Chọn tệp", "Pick file"), palette)
                                        .on_click(context.message(Message::SettingsExt(
                                            Action::ImportLegacyHistory(false),
                                        ))),
                                    zalo_neutral_button(lang.pick("Chọn thư mục", "Pick folder"), palette)
                                        .on_click(context.message(Message::SettingsExt(
                                            Action::ImportLegacyHistory(true),
                                        ))),
                                ))
                                .into(),
                            palette,
                        ),
                    ],
                    palette,
                ));
            }
            4 => {
                let mut rows: Vec<View> = vec![
                    settings_row(
                        lang.pick("Quét và dọn bộ nhớ đệm", "Scan & clear cache"),
                        StackPanel::new()
                            .orientation(Orientation::Horizontal)
                            .spacing(6.0)
                            .children((
                                zalo_neutral_button(lang.pick("Quét lại", "Rescan"), palette)
                                    .on_click(context.message(Message::SettingsExt(
                                        Action::RescanStorage,
                                    ))),
                                zalo_neutral_button(lang.pick("Dọn cache", "Clear cache"), palette)
                                    .on_click(context.message(Message::SettingsExt(
                                        Action::ClearStorageCache,
                                    ))),
                            ))
                            .into(),
                        palette,
                    ),
                    settings_row(
                        lang.pick("Đổi thư mục lưu trữ gốc", "Relocate storage root"),
                        settings_action_button(
                            lang.pick("Chọn vị trí mới", "Choose new location"),
                            false,
                            palette,
                            context.message(Message::SettingsExt(Action::RelocateStorage)),
                        ),
                        palette,
                    ),
                ];
                if !self.settings_ext.storage_status.is_empty() {
                    rows.push(settings_note(&self.settings_ext.storage_status, palette));
                }
                body.push(settings_section(
                    lang.pick("Quản lý bộ nhớ nâng cao", "Advanced storage"),
                    rows,
                    palette,
                ));
            }
            5 => {
                let scroll_spd = f64::from(self.settings.normalized_scroll_speed());
                let swatches: Vec<View> = ACCENT_SWATCHES
                    .iter()
                    .map(|&(hex, name)| {
                        let rgb = crate::gui::winui_bridge::parse_hex_color(hex)
                            .map(|(r, g, b, _)| Color::rgb(r, g, b))
                            .unwrap_or(palette.accent);
                        Border::new()
                            .width(24.0)
                            .height(24.0)
                            .corner_radius(12.0)
                            .background(rgb)
                            .border_brush(if self.settings.custom_primary_color.as_deref() == Some(hex) {
                                palette.text_primary
                            } else {
                                Color::transparent()
                            })
                            .border_thickness(2.0)
                            .content(
                                Button::new()
                                    .style(ButtonStyle::Subtle)
                                    .padding(0.0)
                                    .width(24.0)
                                    .height(24.0)
                                    .on_click(context.message(Message::SettingsExt(
                                        Action::SelectAccentSwatch(hex),
                                    )))
                                    .content(Border::new())
                                    .tooltip(name),
                            )
                            .into()
                    })
                    .collect();
                body.push(settings_section(
                    lang.pick("Hiệu ứng & cuộn", "Motion & scrolling"),
                    vec![
                        settings_row(
                            lang.pick("Tốc độ cuộn tin nhắn", "Message scroll speed"),
                            StackPanel::new()
                                .orientation(Orientation::Horizontal)
                                .spacing(8.0)
                                .children((
                                    Slider::new()
                                        .width(150.0)
                                        .minimum(0.5)
                                        .maximum(4.0)
                                        .step_frequency(0.25)
                                        .value(scroll_spd)
                                        .on_value_changed(context.callback(|v| {
                                            Message::SettingsExt(Action::ScrollSpeedChanged(v))
                                        })),
                                    label(
                                        &format!("{scroll_spd:.2}×"),
                                        12.0,
                                        palette.secondary(),
                                        FontWeight::NORMAL,
                                    )
                                    .vertical_alignment(VerticalAlignment::Center),
                                ))
                                .into(),
                            palette,
                        ),
                        settings_row(
                            lang.pick("Hiệu ứng chuyển động", "Animations"),
                            zalo_switch(
                                "Hiệu ứng chuyển động",
                                self.settings.animations_enabled,
                                palette,
                                context.callback(|v| Message::SettingsExt(Action::AnimationsToggled(v))),
                            ),
                            palette,
                        ),
                        settings_row(
                            lang.pick("Dùng ảnh đại diện làm hình nền", "Avatar wallpaper"),
                            zalo_switch(
                                "Dùng ảnh đại diện làm hình nền",
                                self.settings.use_avatar_as_wallpaper,
                                palette,
                                context.callback(|v| {
                                    Message::SettingsExt(Action::ToggleAvatarWallpaper(v))
                                }),
                            ),
                            palette,
                        ),
                    ],
                    palette,
                ));
                body.push(settings_section(
                    lang.pick("Màu chủ đạo & tùy chỉnh Hex", "Accent swatches & Hex overrides"),
                    vec![
                        settings_row(
                            lang.pick("Màu nhấn", "Accent color"),
                            StackPanel::new()
                                .orientation(Orientation::Horizontal)
                                .spacing(6.0)
                                .children(swatches)
                                .into(),
                            palette,
                        ),
                        settings_row(
                            "Primary Hex",
                            TextBox::new()
                                .min_width(120.0)
                                .max_width(160.0)
                                .text(&self.settings_ext.custom_primary_draft)
                                .placeholder_text("#0068FF")
                                .on_text_changed(context.callback(|v: Rc<str>| {
                                    Message::SettingsExt(Action::CustomHexChanged(0, v.to_string()))
                                }))
                                .into(),
                            palette,
                        ),
                        settings_row(
                            "Accent Hex",
                            TextBox::new()
                                .min_width(120.0)
                                .max_width(160.0)
                                .text(&self.settings_ext.custom_accent_draft)
                                .placeholder_text("#66A6FF")
                                .on_text_changed(context.callback(|v: Rc<str>| {
                                    Message::SettingsExt(Action::CustomHexChanged(1, v.to_string()))
                                }))
                                .into(),
                            palette,
                        ),
                        settings_row(
                            "Bubble Out Hex",
                            TextBox::new()
                                .min_width(120.0)
                                .max_width(160.0)
                                .text(&self.settings_ext.custom_bubble_out_draft)
                                .placeholder_text("#1F344D")
                                .on_text_changed(context.callback(|v: Rc<str>| {
                                    Message::SettingsExt(Action::CustomHexChanged(2, v.to_string()))
                                }))
                                .into(),
                            palette,
                        ),
                        settings_row(
                            "Bubble In Hex",
                            TextBox::new()
                                .min_width(120.0)
                                .max_width(160.0)
                                .text(&self.settings_ext.custom_bubble_in_draft)
                                .placeholder_text("#282D33")
                                .on_text_changed(context.callback(|v: Rc<str>| {
                                    Message::SettingsExt(Action::CustomHexChanged(3, v.to_string()))
                                }))
                                .into(),
                            palette,
                        ),
                        settings_row(
                            lang.pick("Áp dụng & xuất mẫu", "Apply & export templates"),
                            StackPanel::new()
                                .orientation(Orientation::Horizontal)
                                .spacing(6.0)
                                .children((
                                    zalo_primary_button(lang.pick("Áp dụng", "Apply"), palette)
                                        .on_click(context.message(Message::SettingsExt(
                                            Action::ApplyCustomColors,
                                        ))),
                                    zalo_neutral_button(lang.pick("Đặt lại", "Reset"), palette)
                                        .on_click(context.message(Message::SettingsExt(
                                            Action::ResetCustomColors,
                                        ))),
                                    zalo_neutral_button("theme.json", palette).on_click(
                                        context.message(Message::SettingsExt(
                                            Action::ExportThemeTemplate,
                                        )),
                                    ),
                                    zalo_neutral_button("stickers.json", palette).on_click(
                                        context.message(Message::SettingsExt(
                                            Action::ExportCustomStickersTemplate,
                                        )),
                                    ),
                                ))
                                .into(),
                            palette,
                        ),
                    ],
                    palette,
                ));
            }
            6 => {
                let bubble_idx = match self.settings.tray_bubble_mode {
                    TrayBubbleMode::Full => Some(0),
                    TrayBubbleMode::Simple => Some(1),
                    TrayBubbleMode::Off => Some(2),
                };
                body.push(settings_section(
                    lang.pick("Bong bóng thông báo khay", "Tray notification bubble"),
                    vec![settings_row(
                        lang.pick("Chế độ hiển thị", "Display mode"),
                        settings_combo(
                            "Chế độ hiển thị",
                            ["Đầy đủ (nội dung)", "Đơn giản (chỉ báo)", "Tắt"],
                            bubble_idx,
                            context.callback(|i: Option<usize>| {
                                Message::SettingsExt(Action::TrayBubbleModeSelected(i.unwrap_or(0)))
                            }),
                        ),
                        palette,
                    )],
                    palette,
                ));
            }
            7 => {
                let excel_idx = match self.settings.excel_paste_mode.as_str() {
                    "image" => Some(0),
                    "text" => Some(1),
                    _ => Some(2),
                };
                let mut rows: Vec<View> = vec![
                    settings_row(
                        lang.pick("Tách hộp thư Ưu tiên / Khác", "Split Priority / Other inbox"),
                        zalo_switch(
                            "Tách hộp thư Ưu tiên / Khác",
                            self.settings.split_priority_inbox,
                            palette,
                            context.callback(|v| {
                                Message::SettingsExt(Action::SplitPriorityInboxToggled(v))
                            }),
                        ),
                        palette,
                    ),
                    settings_row(
                        lang.pick("Bật tin nhắn nhanh (/)", "Enable quick messages (/)"),
                        zalo_switch(
                            "Bật tin nhắn nhanh",
                            self.settings.quick_messages_enabled,
                            palette,
                            context.callback(|v| {
                                Message::SettingsExt(Action::QuickMessagesToggled(v))
                            }),
                        ),
                        palette,
                    ),
                    settings_row(
                        lang.pick("Bật gợi ý trả lời nhanh", "Enable quick reply chips"),
                        zalo_switch(
                            "Bật gợi ý trả lời nhanh",
                            self.settings.quick_reply_enabled,
                            palette,
                            context.callback(|v| Message::SettingsExt(Action::QuickReplyToggled(v))),
                        ),
                        palette,
                    ),
                    settings_row(
                        lang.pick("Gợi ý nhãn dán khi gõ", "Suggest stickers while typing"),
                        zalo_switch(
                            "Gợi ý nhãn dán khi gõ",
                            self.settings.suggest_stickers_while_typing,
                            palette,
                            context.callback(|v| {
                                Message::SettingsExt(Action::SuggestStickersToggled(v))
                            }),
                        ),
                        palette,
                    ),
                    settings_row(
                        lang.pick("Tìm nhãn dán theo từ khóa", "Sticker keyword search"),
                        zalo_switch(
                            "Tìm nhãn dán theo từ khóa",
                            self.settings.enable_sticker_keyword_search,
                            palette,
                            context.callback(|v| {
                                Message::SettingsExt(Action::StickerKeywordSearchToggled(v))
                            }),
                        ),
                        palette,
                    ),
                    settings_row(
                        lang.pick("Gợi ý @nhắc tên", "Suggest @mentions"),
                        zalo_switch(
                            "Gợi ý @nhắc tên",
                            self.settings.suggest_mentions,
                            palette,
                            context.callback(|v| {
                                Message::SettingsExt(Action::SuggestMentionsToggled(v))
                            }),
                        ),
                        palette,
                    ),
                    settings_row(
                        lang.pick("Bật tìm kiếm GIF", "Enable GIF search"),
                        zalo_switch(
                            "Bật tìm kiếm GIF",
                            self.settings.enable_gif_search,
                            palette,
                            context.callback(|v| {
                                Message::SettingsExt(Action::EnableGifSearchToggled(v))
                            }),
                        ),
                        palette,
                    ),
                    settings_row(
                        lang.pick("Dán bảng Excel", "Excel paste mode"),
                        settings_combo(
                            "Dán bảng Excel",
                            ["Dán thành ảnh", "Dán thành văn bản", "Hỏi mỗi lần"],
                            excel_idx,
                            context.callback(|i: Option<usize>| {
                                Message::SettingsExt(Action::ExcelPasteModeSelected(i.unwrap_or(2)))
                            }),
                        ),
                        palette,
                    ),
                    settings_row(
                        lang.pick("Thêm câu trả lời nhanh", "Add quick reply"),
                        StackPanel::new()
                            .orientation(Orientation::Horizontal)
                            .spacing(6.0)
                            .children((
                                TextBox::new()
                                    .min_width(140.0)
                                    .max_width(220.0)
                                    .text(&self.settings_ext.quick_reply_draft)
                                    .placeholder_text("VD: OK, lát gọi lại!")
                                    .on_text_changed(context.callback(|v: Rc<str>| {
                                        Message::SettingsExt(Action::QuickReplyDraftChanged(
                                            v.to_string(),
                                        ))
                                    })),
                                zalo_primary_button(lang.pick("Thêm", "Add"), palette).on_click(
                                    context.message(Message::SettingsExt(Action::AddQuickReplyItem)),
                                ),
                            ))
                            .into(),
                        palette,
                    ),
                ];
                for (idx, item) in self.settings.quick_reply_items.iter().enumerate() {
                    rows.push(settings_row(
                        item,
                        zalo_danger_button(lang.pick("Xóa", "Remove"), palette, true)
                            .on_click(
                                context.message(Message::SettingsExt(
                                    Action::RemoveQuickReplyItem(idx),
                                )),
                            )
                            .into(),
                        palette,
                    ));
                }
                body.push(settings_section(
                    lang.pick("Nhắn tin nâng cao", "Advanced messaging"),
                    rows,
                    palette,
                ));
            }
            8 => {
                body.push(settings_section(
                    lang.pick("Kiểm tra thiết bị", "Device tools"),
                    vec![settings_row(
                        lang.pick("Quét lại danh sách micrô và camera", "Rescan mics and cameras"),
                        settings_action_button(
                            lang.pick("Quét lại", "Rescan"),
                            false,
                            palette,
                            context.message(Message::SettingsExt(Action::RescanMediaDevices)),
                        ),
                        palette,
                    )],
                    palette,
                ));
            }
            9 => {
                let rule_count = crate::api_mcp::load_autoreply_rules().len();
                let mut rows: Vec<View> = vec![
                    settings_row(
                        lang.pick("Tắt proxy", "Disable proxy"),
                        settings_action_button(
                            lang.pick("Xóa cấu hình proxy", "Clear proxy"),
                            false,
                            palette,
                            context.message(Message::SettingsExt(Action::DisableProxy)),
                        ),
                        palette,
                    ),
                    settings_row(
                        &format!(
                            "{}: {rule_count}",
                            lang.pick("Quy tắc tự động trả lời", "Auto-reply rules")
                        ),
                        settings_action_button(
                            lang.pick("Xuất mẫu JSON", "Export JSON"),
                            false,
                            palette,
                            context.message(Message::SettingsExt(Action::ExportAutoreplyRules)),
                        ),
                        palette,
                    ),
                    settings_row(
                        "LLM Base URL",
                        TextBox::new()
                            .min_width(150.0)
                            .max_width(250.0)
                            .text(&self.settings.llm_base_url)
                            .placeholder_text("https://.../v1")
                            .on_text_changed(context.callback(|v: Rc<str>| {
                                Message::SettingsExt(Action::LlmBaseUrlChanged(v.to_string()))
                            }))
                            .into(),
                        palette,
                    ),
                    settings_row(
                        "LLM API Key",
                        PasswordBox::new()
                            .min_width(150.0)
                            .max_width(250.0)
                            .password(&self.settings.llm_api_key)
                            .password_reveal_mode(PasswordRevealMode::Hidden)
                            .on_password_changed(context.callback(|v: Rc<str>| {
                                Message::SettingsExt(Action::LlmApiKeyChanged(v.to_string()))
                            }))
                            .into(),
                        palette,
                    ),
                    settings_row(
                        "LLM Model",
                        TextBox::new()
                            .min_width(150.0)
                            .max_width(250.0)
                            .text(&self.settings.llm_model)
                            .placeholder_text("model-id")
                            .on_text_changed(context.callback(|v: Rc<str>| {
                                Message::SettingsExt(Action::LlmModelChanged(v.to_string()))
                            }))
                            .into(),
                        palette,
                    ),
                    settings_row(
                        lang.pick("Đồng bộ & kiểm tra AI", "Sync & test AI"),
                        StackPanel::new()
                            .orientation(Orientation::Horizontal)
                            .spacing(6.0)
                            .children((
                                zalo_neutral_button("opencode.json", palette).on_click(
                                    context.message(Message::SettingsExt(Action::SyncOpencodeLlm)),
                                ),
                                zalo_primary_button(lang.pick("Kiểm tra", "Test"), palette)
                                    .on_click(context.message(Message::SettingsExt(
                                        Action::TestLlmConnection,
                                    ))),
                                zalo_neutral_button("GitHub", palette).on_click(
                                    context.message(Message::SettingsExt(
                                        Action::OpenGithubReleases,
                                    )),
                                ),
                            ))
                            .into(),
                        palette,
                    ),
                ];
                if !self.settings_ext.llm_status.is_empty() {
                    rows.push(settings_note(&self.settings_ext.llm_status, palette));
                }
                body.push(settings_section(
                    lang.pick("Proxy, Tự động trả lời & AI", "Proxy, Auto-reply & AI"),
                    rows,
                    palette,
                ));
            }
            _ => {}
        }
    }
}
