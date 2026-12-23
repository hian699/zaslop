use std::collections::HashSet;
use std::rc::Rc;

use windows_reactor::{
    Border, Brush, Button, ButtonStyle, Color, FontWeight, Grid, GridLength, HorizontalAlignment,
    Image, InputSystemCursorShape, Menu, Orientation, ScrollBarVisibility,
    ScrollViewer, StackPanel, Stretch, TextAlignment, TextBlock, TextBox, TextTrimming,
    TextWrapping, Thickness, VerticalAlignment, View, ViewContext,
};

use super::assets::{self, ZaloIcon};
use super::popup_menu::native_menu;
use super::views::{
    label, render_thread_avatar_view, thread_action_entries, zalo_icon_button,
    zalo_subtle_resources, ThreadAvatarStyle,
};
use super::*;
use crate::chat::{ChatMessage, SidebarMember, Thread};
use crate::winui::util::{truncate_chars, Palette};

const MAX_OVERVIEW_MEDIA: usize = 8;
const MAX_EXPANDED_MEDIA: usize = 32;
const MAX_RECENT_FILES: usize = 6;
const MAX_RECENT_LINKS: usize = 6;
const MAX_MEMBERS: usize = 40;
const MAX_PINNED_PREVIEWS: usize = 5;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::winui) enum Section {
    Members,
    Board,
    Media,
    Files,
    Links,
}

#[derive(Clone)]
pub(in crate::winui) enum Action {
    Toggle,
    OpenMembers,
    ToggleSection(Section),
    StartEditAlias,
    AliasChanged(String),
    SaveAlias,
    CancelAlias,
    MemberSearchChanged(String),
    RefreshMembers,
    ToggleAllMedia,
    ToggleAllFiles,
    ToggleAllLinks,
    SetVanishDuration(i64),
    ReportAbuse,
    CopyThreadId(String),
    SyncThreadHistory,
}

pub(super) struct State {
    pub(super) open: bool,
    pub(super) phase: crate::winui::RightSidebarPhase,
    pub(super) editing_alias: bool,
    pub(super) alias_draft: String,
    pub(super) members_expanded: bool,
    pub(super) board_expanded: bool,
    pub(super) media_expanded: bool,
    pub(super) files_expanded: bool,
    pub(super) links_expanded: bool,
    pub(super) show_all_media: bool,
    pub(super) show_all_files: bool,
    pub(super) show_all_links: bool,
    pub(super) member_search: String,
}

impl Default for State {
    fn default() -> Self {
        Self {
            open: false,
            phase: crate::winui::RightSidebarPhase::Closed,
            editing_alias: false,
            alias_draft: String::new(),
            members_expanded: true,
            board_expanded: true,
            media_expanded: true,
            files_expanded: true,
            links_expanded: true,
            show_all_media: false,
            show_all_files: false,
            show_all_links: false,
            member_search: String::new(),
        }
    }
}

impl State {
    pub(super) fn is_mounted(&self) -> bool {
        self.open
            || matches!(
                self.phase,
                crate::winui::RightSidebarPhase::ClosingSlide { .. }
            )
    }

    pub(super) fn close_immediately(&mut self) {
        self.open = false;
        self.phase = crate::winui::RightSidebarPhase::Closed;
    }

    pub(super) fn reset_for_thread(&mut self) {
        self.editing_alias = false;
        self.alias_draft.clear();
        self.show_all_media = false;
        self.show_all_files = false;
        self.show_all_links = false;
        self.member_search.clear();
    }
}

fn section_divider(palette: &Palette) -> View {
    Border::new()
        .height(6.0)
        .background(palette.bg())
        .horizontal_alignment(HorizontalAlignment::Stretch)
        .into()
}

fn section_header(
    title: &str,
    expanded: bool,
    section: Section,
    palette: &Palette,
    context: &mut ViewContext<WinUiApp>,
) -> View {
    let chevron = if expanded {
        ZaloIcon::ChevronDown
    } else {
        ZaloIcon::ChevronRight
    };
    Border::new()
        .pointer_cursor(InputSystemCursorShape::Hand)
        .allow_focus_on_interaction(false)
        .content(
            Button::new()
                .style(ButtonStyle::Subtle)
                .resource_overrides(zalo_subtle_resources(palette))
                .padding(Thickness::new(14.0, 10.0, 14.0, 10.0))
                .min_height(0.0)
                .horizontal_alignment(HorizontalAlignment::Stretch)
                .horizontal_content_alignment(HorizontalAlignment::Stretch)
                .on_click(context.message(Message::InfoSidebar(Action::ToggleSection(section))))
                .content(
                    Grid::new()
                        .columns([GridLength::STAR, GridLength::Auto])
                        .children((
                            label(title, 15.0, palette.primary(), FontWeight::SEMI_BOLD)
                                .vertical_alignment(VerticalAlignment::Center),
                            Border::new()
                                .grid_column(1)
                                .vertical_alignment(VerticalAlignment::Center)
                                .content(assets::zalo_icon(chevron, palette.text_secondary, 16.0)),
                        )),
                ),
        )
        .into()
}

fn quick_action_tile_resources(palette: &Palette) -> ResourceOverrides {
    zalo_subtle_resources(palette).set("ButtonBorderThemeThickness", Thickness::uniform(0.0))
}

fn quick_action_tile_button(
    icon: ZaloIcon,
    caption: &str,
    active: bool,
    enabled: bool,
    palette: &Palette,
) -> Button {
    let circle_bg = if active {
        palette.accent_tonal_bg
    } else {
        palette.quote_bg
    };
    let icon_color = if active {
        palette.accent_tonal_text
    } else {
        palette.text_primary
    };
    Button::new()
        .style(ButtonStyle::Subtle)
        .resource_overrides(quick_action_tile_resources(palette))
        .padding(Thickness::new(
            2.0,
            crate::winui::INFO_QUICK_ACTION_PADDING_Y,
            2.0,
            crate::winui::INFO_QUICK_ACTION_PADDING_Y,
        ))
        .min_width(0.0)
        .min_height(0.0)
        .height(crate::winui::INFO_QUICK_ACTION_TILE_HEIGHT)
        .automation_name(caption)
        .vertical_alignment(VerticalAlignment::Stretch)
        .vertical_content_alignment(VerticalAlignment::Top)
        .is_enabled(enabled)
        .horizontal_alignment(HorizontalAlignment::Stretch)
        .horizontal_content_alignment(HorizontalAlignment::Stretch)
        .content(
            Grid::new()
                .rows([
                    GridLength::Pixel(crate::winui::INFO_QUICK_ACTION_ICON_SIZE),
                    GridLength::Pixel(crate::winui::INFO_QUICK_ACTION_CAPTION_HEIGHT),
                ])
                .row_spacing(crate::winui::INFO_QUICK_ACTION_ROW_SPACING)
                .children((
                    Border::new()
                        .grid_row(0)
                        .width(crate::winui::INFO_QUICK_ACTION_ICON_SIZE)
                        .height(crate::winui::INFO_QUICK_ACTION_ICON_SIZE)
                        .corner_radius(crate::winui::INFO_QUICK_ACTION_ICON_SIZE * 0.5)
                        .background(Brush::Solid(circle_bg))
                        .horizontal_alignment(HorizontalAlignment::Center)
                        .vertical_alignment(VerticalAlignment::Center)
                        .content(
                            Border::new()
                                .horizontal_alignment(HorizontalAlignment::Center)
                                .vertical_alignment(VerticalAlignment::Center)
                                .content(assets::zalo_icon(icon, icon_color, 20.0)),
                        ),
                    label(caption, 12.5, palette.secondary(), FontWeight::NORMAL)
                        .grid_row(1)
                        .vertical_alignment(VerticalAlignment::Top)
                        .line_height(16.0)
                        .text_wrapping(TextWrapping::Wrap)
                        .text_trimming(TextTrimming::CharacterEllipsis)
                        .text_alignment(TextAlignment::Center)
                        .max_lines(2)
                        .horizontal_alignment(HorizontalAlignment::Center),
                )),
        )
}

fn quick_action_tile(
    icon: ZaloIcon,
    caption: &str,
    active: bool,
    enabled: bool,
    palette: &Palette,
    on_click: Message,
    context: &mut ViewContext<WinUiApp>,
) -> View {
    Border::new()
        .horizontal_alignment(HorizontalAlignment::Stretch)
        .vertical_alignment(VerticalAlignment::Stretch)
        .pointer_cursor(InputSystemCursorShape::Hand)
        .allow_focus_on_interaction(false)
        .content(
            quick_action_tile_button(icon, caption, active, enabled, palette)
                .on_click(context.message(on_click)),
        )
        .into()
}

fn quick_action_tile_menu(icon: ZaloIcon, caption: &str, palette: &Palette, menu: Menu) -> View {
    Border::new()
        .horizontal_alignment(HorizontalAlignment::Stretch)
        .vertical_alignment(VerticalAlignment::Stretch)
        .pointer_cursor(InputSystemCursorShape::Hand)
        .allow_focus_on_interaction(false)
        .content(quick_action_tile_button(icon, caption, false, true, palette).menu(menu))
        .into()
}

struct SidebarMemberRow {
    rank: u8,
    badge: Option<(&'static str, Color)>,
    id: String,
    name: String,
    avatar_key: Option<String>,
}

fn member_role_rank(role: &str) -> (u8, Option<(&'static str, Color)>) {
    match crate::winui::classify_group_member_role(role) {
        (0, Some(label)) => (0, Some((label, Color::rgb(245, 158, 11)))),
        (1, Some(label)) => (1, Some((label, Color::rgb(59, 130, 246)))),
        (rank, _) => (rank, None),
    }
}

fn extract_thread_links(thread: &Thread) -> Vec<(String, String, String)> {
    let mut seen: HashSet<String> = HashSet::new();
    let mut out: Vec<(String, String, String)> = Vec::new();
    for msg in thread.messages.iter().rev() {
        if out.len() >= MAX_RECENT_LINKS {
            break;
        }
        if crate::gui::winui_bridge::photo_url(msg).is_some()
            || crate::gui::winui_bridge::sticker_target(msg).is_some()
            || crate::gui::winui_bridge::attachment_info(msg).is_some()
            || crate::gui::winui_bridge::is_voice_message(msg)
            || crate::gui::winui_bridge::call_card(msg).is_some()
        {
            continue;
        }
        let mut candidates: Vec<String> = Vec::new();
        if let Some(url) = msg.link_url.as_deref() {
            candidates.push(url.trim().to_owned());
        }
        for token in msg.text.split_whitespace() {
            let trimmed = token.trim_matches(|ch: char| {
                matches!(
                    ch,
                    '<' | '>' | '(' | ')' | '[' | ']' | ',' | ';' | '"' | '\''
                )
            });
            if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
                candidates.push(trimmed.to_owned());
            }
        }
        for raw in candidates {
            if out.len() >= MAX_RECENT_LINKS {
                break;
            }
            let Ok(parsed) = reqwest::Url::parse(&raw) else {
                continue;
            };
            if !matches!(parsed.scheme(), "http" | "https") {
                continue;
            }
            let Some(host) = parsed.host_str().map(str::to_owned) else {
                continue;
            };
            let url = parsed.to_string();
            if !seen.insert(url.clone()) {
                continue;
            }
            let title = msg
                .link_title
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(|s| truncate_chars(s, 64))
                .unwrap_or_else(|| truncate_chars(&url, 64));
            out.push((url, title, host));
        }
    }
    out
}

impl WinUiApp {
    pub(super) fn update_info_sidebar(&mut self, action: Action) {
        let reduced =
            !self.settings.animations_enabled || crate::winui::prefers_reduced_motion();
        match action {
            Action::Toggle => {
                let want_open = !self.info_sidebar.open;
                self.info_sidebar.open = want_open;
                self.info_sidebar.phase = crate::winui::transition_right_sidebar_phase(
                    self.info_sidebar.phase,
                    want_open,
                    Instant::now(),
                    reduced,
                );
                if want_open {
                    self.info_sidebar.editing_alias = false;
                    self.info_sidebar.alias_draft.clear();
                    self.ensure_selected_group_members();
                    self.schedule_assets();
                }
            }
            Action::OpenMembers => {
                self.info_sidebar.open = true;
                self.info_sidebar.phase = crate::winui::transition_right_sidebar_phase(
                    self.info_sidebar.phase,
                    true,
                    Instant::now(),
                    reduced,
                );
                self.info_sidebar.members_expanded = true;
                self.ensure_selected_group_members();
                self.schedule_assets();
            }
            Action::ToggleSection(section) => match section {
                Section::Members => {
                    self.info_sidebar.members_expanded = !self.info_sidebar.members_expanded;
                }
                Section::Board => {
                    self.info_sidebar.board_expanded = !self.info_sidebar.board_expanded;
                }
                Section::Media => {
                    self.info_sidebar.media_expanded = !self.info_sidebar.media_expanded;
                }
                Section::Files => {
                    self.info_sidebar.files_expanded = !self.info_sidebar.files_expanded;
                }
                Section::Links => {
                    self.info_sidebar.links_expanded = !self.info_sidebar.links_expanded;
                }
            },
            Action::StartEditAlias => {
                if let Some(thread) = self.selected_thread() {
                    self.info_sidebar.alias_draft = thread.name.clone();
                    self.info_sidebar.editing_alias = true;
                }
            }
            Action::AliasChanged(value) => {
                self.info_sidebar.alias_draft = value;
            }
            Action::SaveAlias => {
                let Some(thread) = self.selected_thread() else {
                    return;
                };
                let tid = thread.id.clone();
                let is_group = thread.is_group;
                let next_name = self.info_sidebar.alias_draft.trim().to_owned();
                if is_group && next_name.is_empty() {
                    self.set_banner(BannerKind::Warning, "Tên nhóm không được để trống.");
                    return;
                }
                if Self::send_worker(WorkerCmd::RenameThread {
                    thread_id: tid,
                    is_group,
                    new_name: next_name,
                }) {
                    self.info_sidebar.editing_alias = false;
                    self.info_sidebar.alias_draft.clear();
                    self.set_banner(
                        BannerKind::Info,
                        if is_group {
                            "Đang đồng bộ tên nhóm lên Zalo..."
                        } else {
                            "Đang đồng bộ tên gợi nhớ lên Zalo..."
                        },
                    );
                } else {
                    self.set_banner(BannerKind::Error, "Không thể gửi yêu cầu đổi tên lúc này.");
                }
            }
            Action::CancelAlias => {
                self.info_sidebar.editing_alias = false;
                self.info_sidebar.alias_draft.clear();
            }
            Action::MemberSearchChanged(value) => {
                self.info_sidebar.member_search = value;
            }
            Action::RefreshMembers => {
                let Some(thread) = self.selected_thread() else {
                    return;
                };
                if !thread.is_group {
                    return;
                }
                let tid = thread.id.clone();
                self.fetching_group_members.insert(tid.clone());
                if Self::send_worker(WorkerCmd::FetchGroupMembers { group_id: tid }) {
                    self.set_banner(BannerKind::Info, "Đang tải danh sách thành viên nhóm...");
                } else {
                    self.fetching_group_members.clear();
                    self.set_banner(
                        BannerKind::Error,
                        "Không thể gửi yêu cầu tải thành viên nhóm.",
                    );
                }
            }
            Action::ToggleAllMedia => {
                self.info_sidebar.show_all_media = !self.info_sidebar.show_all_media;
                self.schedule_assets();
            }
            Action::ToggleAllFiles => {
                self.info_sidebar.show_all_files = !self.info_sidebar.show_all_files;
            }
            Action::ToggleAllLinks => {
                self.info_sidebar.show_all_links = !self.info_sidebar.show_all_links;
            }
            Action::SetVanishDuration(duration_sec) => {
                if let Some(thread) = self.selected_thread() {
                    let tid = thread.id.clone();
                    if Self::send_worker(WorkerCmd::SetThreadVanish {
                        thread_id: tid,
                        duration_sec,
                    }) {
                        self.set_banner(
                            BannerKind::Info,
                            if duration_sec <= 0 {
                                "Đã tắt tin nhắn tự xóa."
                            } else {
                                "Đã cập nhật thời gian tự xóa tin nhắn."
                            },
                        );
                    }
                }
            }
            Action::ReportAbuse => {
                self.set_banner(
                    BannerKind::Info,
                    "Đã ghi nhận yêu cầu báo xấu — hãy dùng ứng dụng Zalo di động để gửi báo cáo chính thức.",
                );
            }
            Action::CopyThreadId(id) => {
                if super::message_actions::copy_text_to_clipboard(&id) {
                    self.set_banner(BannerKind::Success, "Đã sao chép ID hội thoại.");
                } else {
                    self.set_banner(BannerKind::Error, "Không thể sao chép ID hội thoại.");
                }
            }
            Action::SyncThreadHistory => {
                let Some(thread) = self.selected_thread() else {
                    return;
                };
                let tid = thread.id.clone();
                let is_group = thread.is_group;
                self.request_group_history(&tid, false);
                if Self::send_worker(WorkerCmd::RefreshBoardPins {
                    thread_id: tid,
                    is_group,
                    user_initiated: true,
                }) {
                    self.set_banner(BannerKind::Info, "Đang đồng bộ lịch sử và tin nhắn ghim...");
                } else {
                    self.set_banner(
                        BannerKind::Error,
                        "Không gửi được yêu cầu đồng bộ tin nhắn ghim.",
                    );
                }
            }
        }
    }

    fn ensure_selected_group_members(&mut self) {
        let target = self
            .selected_thread()
            .filter(|t| t.is_group && t.presentation.members.is_empty())
            .map(|t| t.id.clone());
        if let Some(tid) = target {
            if !self.fetching_group_members.contains(&tid) {
                self.fetching_group_members.insert(tid.clone());
                if !Self::send_worker(WorkerCmd::FetchGroupMembers { group_id: tid }) {
                    self.fetching_group_members.clear();
                }
            }
        }
    }

    pub(super) fn schedule_info_sidebar_assets(&mut self) {
        if !self.info_sidebar.open {
            return;
        }
        let mut requests: Vec<(String, String)> = Vec::new();
        if let Some(thread) = self.selected_thread() {
            for msg in thread.messages.iter().rev() {
                if requests.len() >= MAX_EXPANDED_MEDIA {
                    break;
                }
                if let Some(url) = crate::gui::winui_bridge::photo_url(msg) {
                    let key = crate::gui::thumb_cache_key(&url);
                    requests.push((key, url));
                }
            }
            for member in thread.presentation.members.iter().take(MAX_MEMBERS) {
                if let Some(url) = member.avatar.as_deref() {
                    if let Some(key) = crate::gui::avatar_cache_key(url) {
                        requests.push((key, url.to_owned()));
                    }
                }
            }
        }
        for (key, url) in requests {
            self.request_image(key, url);
        }
    }

    fn resolve_sidebar_member_name(&self, member: &SidebarMember) -> String {
        let friend_name = self
            .threads
            .iter()
            .find(|cand| {
                !cand.is_group
                    && cand.id == member.id
                    && crate::gui::winui_bridge::is_displayable_sender(&cand.name)
            })
            .map(|cand| cand.name.trim());
        friend_name
            .or_else(|| {
                let trimmed = member.name.trim();
                crate::gui::winui_bridge::is_displayable_sender(trimmed).then_some(trimmed)
            })
            .unwrap_or("Thành viên")
            .to_owned()
    }

    pub(super) fn render_info_sidebar(
        &self,
        thread: &Thread,
        palette: &Palette,
        context: &mut ViewContext<Self>,
    ) -> View {
        let tid = thread.id.clone();
        let is_group = thread.is_group;
        let is_cloud = crate::chat::is_cloud_thread(thread, &self.user_uin);
        let is_oa = crate::chat::is_oa_or_system_thread(thread);
        let is_system_zalo = is_oa
            && (thread.id == "0"
                || thread.name.trim().eq_ignore_ascii_case("zalo")
                || thread.name.trim().eq_ignore_ascii_case("zalo oa"));
        let is_pinned = thread.presentation.pinned;
        let is_muted = thread.presentation.muted || thread.unread.muted;
        let display_name = self.thread_display_name(thread);
        let avatar_key = WinUiApp::thread_avatar_key(thread);
        let subtitle = if is_cloud {
            "Lưu trữ và truy cập nhanh nội dung quan trọng của bạn trên Zalo".to_owned()
        } else if is_group {
            let count = thread
                .presentation
                .member_count
                .unwrap_or(thread.presentation.members.len() as u64);
            if count > 0 {
                format!("Nhóm · {count} thành viên")
            } else {
                "Nhóm đang hoạt động".to_owned()
            }
        } else if is_oa {
            "Tài khoản chính thức".to_owned()
        } else {
            "Hội thoại cá nhân".to_owned()
        };

        let header_title = if is_group {
            "Thông tin nhóm"
        } else {
            "Thông tin hội thoại"
        };
        let top_bar = Border::new()
            .grid_row(0)
            .height(72.0)
            .border_brush(palette.border_brush())
            .border_thickness(Thickness::new(0.0, 0.0, 0.0, 1.0))
            .background(palette.header())
            .content(
                label(header_title, 17.0, palette.primary(), FontWeight::SEMI_BOLD)
                    .horizontal_alignment(HorizontalAlignment::Center)
                    .vertical_alignment(VerticalAlignment::Center),
            );

        let name_block: View = if self.info_sidebar.editing_alias {
            StackPanel::new()
                .spacing(6.0)
                .margin(Thickness::new(14.0, 0.0, 14.0, 0.0))
                .children((
                    TextBox::new()
                        .text(&self.info_sidebar.alias_draft)
                        .placeholder_text(if is_group {
                            "Nhập tên nhóm mới"
                        } else {
                            "Nhập tên gợi nhớ (để trống để xóa)"
                        })
                        .horizontal_alignment(HorizontalAlignment::Stretch)
                        .on_text_changed(context.callback(|val: Rc<str>| {
                            Message::InfoSidebar(Action::AliasChanged(val.to_string()))
                        })),
                    StackPanel::new()
                        .orientation(Orientation::Horizontal)
                        .spacing(6.0)
                        .horizontal_alignment(HorizontalAlignment::Center)
                        .children((
                            Button::new()
                                .style(ButtonStyle::Accent)
                                .padding(Thickness::new(12.0, 4.0, 12.0, 4.0))
                                .content("Lưu")
                                .on_click(context.message(Message::InfoSidebar(Action::SaveAlias))),
                            Button::new()
                                .style(ButtonStyle::Subtle)
                                .resource_overrides(zalo_subtle_resources(palette))
                                .padding(Thickness::new(12.0, 4.0, 12.0, 4.0))
                                .content("Hủy")
                                .on_click(
                                    context.message(Message::InfoSidebar(Action::CancelAlias)),
                                ),
                        )),
                ))
                .into()
        } else if is_cloud {
            label(display_name, 17.5, palette.primary(), FontWeight::SEMI_BOLD)
                .horizontal_alignment(HorizontalAlignment::Center)
                .into()
        } else {
            Grid::new()
                .columns([GridLength::STAR, GridLength::Auto])
                .column_spacing(4.0)
                .horizontal_alignment(HorizontalAlignment::Center)
                .margin(Thickness::new(14.0, 0.0, 14.0, 0.0))
                .children((
                    label(
                        &display_name,
                        17.5,
                        palette.primary(),
                        FontWeight::SEMI_BOLD,
                    )
                    .max_lines(2)
                    .text_wrapping(TextWrapping::Wrap)
                    .text_trimming(TextTrimming::CharacterEllipsis)
                    .text_alignment(TextAlignment::Center)
                    .horizontal_alignment(HorizontalAlignment::Center)
                    .vertical_alignment(VerticalAlignment::Center),
                    zalo_icon_button(ZaloIcon::EditName, 16.0, palette.text_secondary, palette)
                        .grid_column(1)
                        .padding(Thickness::uniform(4.0))
                        .min_width(0.0)
                        .min_height(0.0)
                        .vertical_alignment(VerticalAlignment::Center)
                        .automation_name("Đổi tên gợi nhớ")
                        .on_click(context.message(Message::InfoSidebar(Action::StartEditAlias)))
                        .tooltip("Đổi tên gợi nhớ"),
                ))
                .into()
        };

        let col2_action = if is_group {
            quick_action_tile(
                ZaloIcon::Group,
                "Thành viên",
                false,
                true,
                palette,
                Message::InfoSidebar(Action::OpenMembers),
                context,
            )
        } else if is_cloud {
            quick_action_tile(
                ZaloIcon::Sync,
                "Đồng bộ",
                false,
                true,
                palette,
                Message::InfoSidebar(Action::SyncThreadHistory),
                context,
            )
        } else {
            quick_action_tile(
                ZaloIcon::User,
                "Xem hồ sơ",
                false,
                !is_oa,
                palette,
                Message::OpenProfile(tid.clone(), display_name.to_owned()),
                context,
            )
        };
        let col3_action = if is_group {
            let can_load_older = crate::winui::can_load_older_messages(
                thread.messages.len(),
                self.message_window,
                self.history_start_reached.contains(&tid),
            );
            let entries = thread_action_entries(is_pinned, is_muted, can_load_older);
            let menu_tid = tid.clone();
            let menu = native_menu(
                &entries,
                context,
                Rc::new(move |key| Message::SidebarRowMenu(menu_tid.clone(), key)),
            );
            quick_action_tile_menu(ZaloIcon::Settings, "Quản lý nhóm", palette, menu)
        } else {
            quick_action_tile(
                ZaloIcon::Search,
                "Tìm tin nhắn",
                false,
                true,
                palette,
                Message::MessageSearch(message_search::Action::OpenThreadSearch(tid.clone())),
                context,
            )
        };

        let profile_section = Border::new()
            .padding(Thickness::new(10.0, 18.0, 10.0, 14.0))
            .content(
                StackPanel::new().spacing(8.0).children((
                    Border::new()
                        .horizontal_alignment(HorizontalAlignment::Center)
                        .content(render_thread_avatar_view(
                            avatar_key.as_deref().and_then(|k| self.images.get(k)),
                            &display_name,
                            64.0,
                            ThreadAvatarStyle {
                                is_cloud,
                                is_group,
                                is_system_zalo,
                                is_oa,
                            },
                            palette,
                        )),
                    name_block,
                    label(&subtitle, 13.0, palette.secondary(), FontWeight::NORMAL)
                        .text_wrapping(TextWrapping::Wrap)
                        .horizontal_alignment(HorizontalAlignment::Center)
                        .text_alignment(TextAlignment::Center),
                    Grid::new()
                        .columns([GridLength::STAR; 4])
                        .column_spacing(4.0)
                        .margin(Thickness::new(0.0, 6.0, 0.0, 0.0))
                        .children((
                            Border::new()
                                .grid_column(0)
                                .vertical_alignment(VerticalAlignment::Stretch)
                                .content(quick_action_tile(
                                    if is_muted {
                                        ZaloIcon::NotifOff
                                    } else {
                                        ZaloIcon::NotifOn
                                    },
                                    if is_muted {
                                        "Bật thông báo"
                                    } else {
                                        "Tắt thông báo"
                                    },
                                    is_muted,
                                    true,
                                    palette,
                                    Message::ThreadMute(tid.clone(), !is_muted),
                                    context,
                                )),
                            Border::new()
                                .grid_column(1)
                                .vertical_alignment(VerticalAlignment::Stretch)
                                .content(quick_action_tile(
                                    if is_pinned {
                                        ZaloIcon::Unpin
                                    } else {
                                        ZaloIcon::Pin
                                    },
                                    if is_pinned {
                                        "Bỏ ghim"
                                    } else {
                                        "Ghim hội thoại"
                                    },
                                    is_pinned,
                                    true,
                                    palette,
                                    Message::ThreadPin(tid.clone(), !is_pinned),
                                    context,
                                )),
                            Border::new()
                                .grid_column(2)
                                .vertical_alignment(VerticalAlignment::Stretch)
                                .content(col2_action),
                            Border::new()
                                .grid_column(3)
                                .vertical_alignment(VerticalAlignment::Stretch)
                                .content(col3_action),
                        )),
                )),
            );

        let mut body: Vec<View> = vec![profile_section.into(), section_divider(palette)];

        if is_group {
            body.push(self.render_members_section(thread, palette, context));
            body.push(section_divider(palette));
        }

        body.push(self.render_board_section(thread, palette, context));
        body.push(section_divider(palette));
        body.push(self.render_media_section(thread, palette, context));
        body.push(section_divider(palette));
        body.push(self.render_files_section(thread, palette, context));
        body.push(section_divider(palette));
        body.push(self.render_links_section(thread, palette, context));
        body.push(section_divider(palette));
        for sec in self.render_group_workspace_sections(thread, palette, context) {
            body.push(sec);
            body.push(section_divider(palette));
        }
        body.push(self.render_misc_section(thread, palette, context));

        let scroll = ScrollViewer::new()
            .grid_row(1)
            .vertical_scroll_bar_visibility(ScrollBarVisibility::Auto)
            .horizontal_scroll_bar_visibility(ScrollBarVisibility::Disabled)
            .content(StackPanel::new().spacing(0.0).children(body));

        Border::new()
            .background(palette.sidebar())
            .border_brush(palette.border_brush())
            .border_thickness(Thickness::new(1.0, 0.0, 0.0, 0.0))
            .horizontal_alignment(HorizontalAlignment::Stretch)
            .vertical_alignment(VerticalAlignment::Stretch)
            .content(
                Grid::new()
                    .rows([GridLength::Auto, GridLength::STAR])
                    .children((top_bar, scroll)),
            )
            .into()
    }

    fn render_members_section(
        &self,
        thread: &Thread,
        palette: &Palette,
        context: &mut ViewContext<Self>,
    ) -> View {
        let mut children: Vec<View> = vec![section_header(
            "Thành viên nhóm",
            self.info_sidebar.members_expanded,
            Section::Members,
            palette,
            context,
        )];
        if self.info_sidebar.members_expanded {
            let count = thread
                .presentation
                .member_count
                .unwrap_or(thread.presentation.members.len() as u64);
            let mut inner: Vec<View> = vec![Border::new()
                .padding(Thickness::new(14.0, 2.0, 8.0, 6.0))
                .content(
                    Grid::new()
                        .columns([GridLength::Auto, GridLength::STAR, GridLength::Auto])
                        .column_spacing(8.0)
                        .children((
                            Border::new()
                                .vertical_alignment(VerticalAlignment::Center)
                                .content(assets::zalo_icon(
                                    ZaloIcon::Group,
                                    palette.text_secondary,
                                    16.0,
                                )),
                            label(
                                &format!("{count} thành viên"),
                                13.0,
                                palette.primary(),
                                FontWeight::NORMAL,
                            )
                            .grid_column(1)
                            .vertical_alignment(VerticalAlignment::Center),
                            zalo_icon_button(ZaloIcon::Sync, 14.0, palette.text_secondary, palette)
                                .grid_column(2)
                                .padding(Thickness::uniform(4.0))
                                .min_width(0.0)
                                .min_height(0.0)
                                .automation_name("Làm mới danh sách thành viên")
                                .on_click(
                                    context.message(Message::InfoSidebar(Action::RefreshMembers)),
                                )
                                .tooltip("Làm mới danh sách thành viên"),
                        )),
                )
                .into()];

            if thread.presentation.members.len() > 5 {
                inner.push(
                    Border::new()
                        .padding(Thickness::new(14.0, 0.0, 14.0, 6.0))
                        .content(
                            TextBox::new()
                                .text(&self.info_sidebar.member_search)
                                .placeholder_text("Tìm thành viên")
                                .on_text_changed(context.callback(|val: Rc<str>| {
                                    Message::InfoSidebar(Action::MemberSearchChanged(
                                        val.to_string(),
                                    ))
                                })),
                        )
                        .into(),
                );
            }

            let query = self.info_sidebar.member_search.trim().to_lowercase();
            let mut members: Vec<SidebarMemberRow> = thread
                .presentation
                .members
                .iter()
                .map(|member| {
                    let (rank, badge) = member_role_rank(&member.role);
                    let name = self.resolve_sidebar_member_name(member);
                    let avatar_key = member
                        .avatar
                        .as_deref()
                        .and_then(crate::gui::avatar_cache_key);
                    SidebarMemberRow {
                        rank,
                        badge,
                        id: member.id.clone(),
                        name,
                        avatar_key,
                    }
                })
                .filter(|row| query.is_empty() || row.name.to_lowercase().contains(&query))
                .collect();
            members.sort_by(|a, b| a.rank.cmp(&b.rank).then_with(|| a.name.cmp(&b.name)));

            if members.is_empty() {
                let loading = self.fetching_group_members.contains(&thread.id);
                let msg = if loading {
                    "Đang tải danh sách thành viên..."
                } else if !query.is_empty() {
                    "Không tìm thấy thành viên phù hợp."
                } else {
                    "Chưa có dữ liệu thành viên."
                };
                inner.push(
                    Border::new()
                        .padding(Thickness::new(14.0, 4.0, 14.0, 10.0))
                        .content(StackPanel::new().spacing(6.0).children((
                            label(msg, 12.0, palette.secondary(), FontWeight::NORMAL)
                                .text_wrapping(TextWrapping::Wrap),
                            if !loading && query.is_empty() {
                                Button::new()
                                    .style(ButtonStyle::Subtle)
                                    .resource_overrides(zalo_subtle_resources(palette))
                                    .content("Tải danh sách")
                                    .on_click(
                                        context
                                            .message(Message::InfoSidebar(Action::RefreshMembers)),
                                    )
                                    .into()
                            } else {
                                View::from(Border::new())
                            },
                        )))
                        .into(),
                );
            } else {
                for row in members.into_iter().take(MAX_MEMBERS) {
                    let SidebarMemberRow {
                        badge,
                        id: member_id,
                        name,
                        avatar_key: ava_key,
                        ..
                    } = row;
                    let badge_view: View = if let Some((role_label, role_color)) = badge {
                        Border::new()
                            .grid_column(2)
                            .background(Brush::Solid(Color::argb(
                                36,
                                role_color.r,
                                role_color.g,
                                role_color.b,
                            )))
                            .corner_radius(4.0)
                            .padding(Thickness::new(5.0, 1.0, 5.0, 1.0))
                            .vertical_alignment(VerticalAlignment::Center)
                            .content(
                                StackPanel::new()
                                    .orientation(Orientation::Horizontal)
                                    .spacing(3.0)
                                    .children((
                                        Border::new()
                                            .vertical_alignment(VerticalAlignment::Center)
                                            .content(assets::zalo_icon(
                                                ZaloIcon::KeyFilled,
                                                role_color,
                                                11.0,
                                            )),
                                        label(
                                            role_label,
                                            10.0,
                                            Brush::Solid(role_color),
                                            FontWeight::SEMI_BOLD,
                                        )
                                        .vertical_alignment(VerticalAlignment::Center),
                                    )),
                            )
                            .into()
                    } else {
                        Border::new().grid_column(2).into()
                    };
                    inner.push(
                        Button::new()
                            .style(ButtonStyle::Subtle)
                            .resource_overrides(zalo_subtle_resources(palette))
                            .padding(Thickness::new(14.0, 5.0, 14.0, 5.0))
                            .min_height(0.0)
                            .horizontal_alignment(HorizontalAlignment::Stretch)
                            .horizontal_content_alignment(HorizontalAlignment::Stretch)
                            .on_click(
                                context.message(Message::OpenProfile(member_id, name.clone())),
                            )
                            .content(
                                Grid::new()
                                    .columns([GridLength::Auto, GridLength::STAR, GridLength::Auto])
                                    .column_spacing(8.0)
                                    .children((
                                        self.render_avatar(
                                            ava_key.as_deref(),
                                            &name,
                                            34.0,
                                            palette,
                                        ),
                                        label(&name, 14.0, palette.primary(), FontWeight::NORMAL)
                                            .grid_column(1)
                                            .max_lines(1)
                                            .text_trimming(TextTrimming::CharacterEllipsis)
                                            .vertical_alignment(VerticalAlignment::Center),
                                        badge_view,
                                    )),
                            )
                            .into(),
                    );
                }
            }
            children.push(
                StackPanel::new()
                    .spacing(0.0)
                    .margin(Thickness::new(0.0, 0.0, 0.0, 8.0))
                    .children(inner)
                    .into(),
            );
        }
        StackPanel::new().spacing(0.0).children(children).into()
    }

    fn render_board_section(
        &self,
        thread: &Thread,
        palette: &Palette,
        context: &mut ViewContext<Self>,
    ) -> View {
        let title = if thread.is_group {
            "Bảng tin nhóm"
        } else {
            "Bảng tin hội thoại"
        };
        let mut children: Vec<View> = vec![section_header(
            title,
            self.info_sidebar.board_expanded,
            Section::Board,
            palette,
            context,
        )];
        if self.info_sidebar.board_expanded {
            let pinned = self.pinned_message_items(thread, 72);
            let mut inner: Vec<View> = vec![
                Button::new()
                    .style(ButtonStyle::Subtle)
                    .resource_overrides(zalo_subtle_resources(palette))
                    .padding(Thickness::new(14.0, 7.0, 14.0, 7.0))
                    .min_height(0.0)
                    .horizontal_alignment(HorizontalAlignment::Stretch)
                    .horizontal_content_alignment(HorizontalAlignment::Stretch)
                    .on_click(
                        context.message(Message::WorkspaceSelected(social::Workspace::ChatTools)),
                    )
                    .content(
                        Grid::new()
                            .columns([GridLength::Auto, GridLength::STAR])
                            .column_spacing(10.0)
                            .children((
                                Border::new()
                                    .vertical_alignment(VerticalAlignment::Center)
                                    .content(assets::zalo_icon(
                                        ZaloIcon::Reminder,
                                        palette.text_secondary,
                                        20.0,
                                    )),
                                label(
                                    "Danh sách nhắc hẹn",
                                    14.5,
                                    palette.primary(),
                                    FontWeight::NORMAL,
                                )
                                .grid_column(1)
                                .max_lines(1)
                                .text_trimming(TextTrimming::CharacterEllipsis)
                                .vertical_alignment(VerticalAlignment::Center),
                            )),
                    )
                    .into(),
                Border::new()
                    .padding(Thickness::new(14.0, 7.0, 14.0, 7.0))
                    .content(
                        Grid::new()
                            .columns([GridLength::Auto, GridLength::STAR, GridLength::Auto])
                            .column_spacing(10.0)
                            .children((
                                Border::new()
                                    .vertical_alignment(VerticalAlignment::Center)
                                    .content(assets::zalo_icon(
                                        ZaloIcon::BoardNote,
                                        palette.text_secondary,
                                        20.0,
                                    )),
                                label(
                                    "Ghi chú, ghim, bình chọn",
                                    14.5,
                                    palette.primary(),
                                    FontWeight::NORMAL,
                                )
                                .grid_column(1)
                                .vertical_alignment(VerticalAlignment::Center),
                                if pinned.is_empty() {
                                    View::from(Border::new().grid_column(2))
                                } else {
                                    Border::new()
                                        .grid_column(2)
                                        .background(palette.quote_bg)
                                        .corner_radius(10.0)
                                        .padding(Thickness::new(7.0, 1.0, 7.0, 1.0))
                                        .vertical_alignment(VerticalAlignment::Center)
                                        .content(label(
                                            &pinned.len().to_string(),
                                            12.0,
                                            palette.primary(),
                                            FontWeight::SEMI_BOLD,
                                        ))
                                        .into()
                                },
                            )),
                    )
                    .into(),
            ];
            for item in pinned.into_iter().take(MAX_PINNED_PREVIEWS) {
                let row_inner = Grid::new()
                    .columns([GridLength::Auto, GridLength::STAR])
                    .column_spacing(6.0)
                    .children((
                        Border::new()
                            .vertical_alignment(VerticalAlignment::Center)
                            .content(assets::pin_icon(14.0)),
                        label(
                            &item.preview,
                            13.0,
                            palette.secondary(),
                            FontWeight::NORMAL,
                        )
                        .grid_column(1)
                        .max_lines(1)
                        .text_trimming(TextTrimming::CharacterEllipsis)
                        .vertical_alignment(VerticalAlignment::Center),
                    ));
                if let Some(msg_id) = item.message_id {
                    inner.push(
                        Border::new()
                            .margin(Thickness::new(14.0, 2.0, 14.0, 2.0))
                            .background(palette.quote_bg)
                            .corner_radius(6.0)
                            .pointer_cursor(InputSystemCursorShape::Hand)
                            .allow_focus_on_interaction(false)
                            .content(
                                Button::new()
                                    .style(ButtonStyle::Subtle)
                                    .resource_overrides(zalo_subtle_resources(palette))
                                    .padding(Thickness::new(8.0, 5.0, 8.0, 5.0))
                                    .min_width(0.0)
                                    .min_height(0.0)
                                    .horizontal_alignment(HorizontalAlignment::Stretch)
                                    .horizontal_content_alignment(HorizontalAlignment::Stretch)
                                    .automation_name("Cuộn tới tin nhắn đã ghim")
                                    .on_click(context.message(Message::RichMessage(
                                        rich_messages::Action::JumpToPinnedMessage(
                                            thread.id.clone(),
                                            msg_id,
                                        ),
                                    )))
                                    .content(row_inner)
                                    .tooltip("Nhấn để cuộn tới tin nhắn đã ghim"),
                            )
                            .into(),
                    );
                } else {
                    inner.push(
                        Border::new()
                            .margin(Thickness::new(14.0, 2.0, 14.0, 2.0))
                            .padding(Thickness::new(8.0, 5.0, 8.0, 5.0))
                            .background(palette.quote_bg)
                            .corner_radius(6.0)
                            .content(row_inner)
                            .into(),
                    );
                }
            }
            children.push(
                StackPanel::new()
                    .spacing(2.0)
                    .margin(Thickness::new(0.0, 0.0, 0.0, 8.0))
                    .children(inner)
                    .into(),
            );
        }
        StackPanel::new().spacing(0.0).children(children).into()
    }

    fn render_media_section(
        &self,
        thread: &Thread,
        palette: &Palette,
        context: &mut ViewContext<Self>,
    ) -> View {
        let mut children: Vec<View> = vec![section_header(
            "Ảnh/Video",
            self.info_sidebar.media_expanded,
            Section::Media,
            palette,
            context,
        )];
        if self.info_sidebar.media_expanded {
            let photos: Vec<(String, String)> = thread
                .messages
                .iter()
                .rev()
                .filter_map(|msg| {
                    let url = crate::gui::winui_bridge::photo_url(msg)?;
                    Some((msg.id.clone(), url))
                })
                .take(MAX_EXPANDED_MEDIA)
                .collect();
            if photos.is_empty() {
                children.push(
                    StackPanel::new()
                        .spacing(6.0)
                        .horizontal_alignment(HorizontalAlignment::Center)
                        .margin(Thickness::new(14.0, 6.0, 14.0, 14.0))
                        .children((
                            Border::new()
                                .horizontal_alignment(HorizontalAlignment::Center)
                                .content(assets::empty_media_icon(48.0)),
                            label(
                                "Chưa có Ảnh/Video được chia sẻ",
                                13.0,
                                palette.secondary(),
                                FontWeight::NORMAL,
                            )
                            .text_wrapping(TextWrapping::Wrap)
                            .text_alignment(TextAlignment::Center)
                            .horizontal_alignment(HorizontalAlignment::Center),
                        ))
                        .into(),
                );
            } else {
                let limit = if self.info_sidebar.show_all_media {
                    photos.len()
                } else {
                    photos.len().min(MAX_OVERVIEW_MEDIA)
                };
                let mut rows: Vec<View> = Vec::new();
                for chunk in photos[..limit].chunks(4) {
                    let mut cells: Vec<View> = Vec::new();
                    for (col, (msg_id, url)) in chunk.iter().enumerate() {
                        let key = crate::gui::thumb_cache_key(url);
                        let inner: View = if let Some(img) = self.images.get(&key) {
                            Image::new()
                                .source_data(img.clone())
                                .height(70.0)
                                .stretch(Stretch::UniformToFill)
                                .is_hit_test_visible(false)
                                .into()
                        } else {
                            Border::new()
                                .height(70.0)
                                .background(palette.quote_bg)
                                .content(
                                    Border::new()
                                        .horizontal_alignment(HorizontalAlignment::Center)
                                        .vertical_alignment(VerticalAlignment::Center)
                                        .content(assets::zalo_icon(
                                            ZaloIcon::Photo,
                                            palette.text_secondary,
                                            22.0,
                                        )),
                                )
                                .into()
                        };
                        let tile = Border::new()
                            .corner_radius(6.0)
                            .height(70.0)
                            .background(palette.quote_bg)
                            .content(inner);
                        let cell: View = if msg_id.is_empty() {
                            tile.grid_column(col as i32).into()
                        } else {
                            Button::new()
                                .grid_column(col as i32)
                                .style(ButtonStyle::Subtle)
                                .resource_overrides(zalo_subtle_resources(palette))
                                .padding(Thickness::uniform(0.0))
                                .min_width(0.0)
                                .min_height(0.0)
                                .horizontal_alignment(HorizontalAlignment::Stretch)
                                .horizontal_content_alignment(HorizontalAlignment::Stretch)
                                .automation_name("Xem ảnh")
                                .on_click(context.message(Message::OpenPhoto(msg_id.clone())))
                                .content(tile)
                                .into()
                        };
                        cells.push(cell);
                    }
                    rows.push(
                        Grid::new()
                            .columns([GridLength::STAR; 4])
                            .column_spacing(4.0)
                            .children(cells)
                            .into(),
                    );
                }
                let mut media_stack = vec![Border::new()
                    .padding(Thickness::new(14.0, 2.0, 14.0, 6.0))
                    .content(StackPanel::new().spacing(4.0).children(rows))
                    .into()];
                if photos.len() > MAX_OVERVIEW_MEDIA || self.info_sidebar.show_all_media {
                    let btn_label = if self.info_sidebar.show_all_media {
                        "Thu gọn"
                    } else {
                        "Xem tất cả"
                    };
                    media_stack.push(
                        Border::new()
                            .padding(Thickness::new(14.0, 2.0, 14.0, 12.0))
                            .content(
                                Border::new()
                                    .corner_radius(6.0)
                                    .background(palette.quote_bg)
                                    .content(
                                        Button::new()
                                            .style(ButtonStyle::Subtle)
                                            .resource_overrides(zalo_subtle_resources(palette))
                                            .background(Color::transparent())
                                            .horizontal_alignment(HorizontalAlignment::Stretch)
                                            .horizontal_content_alignment(
                                                HorizontalAlignment::Center,
                                            )
                                            .on_click(context.message(Message::InfoSidebar(
                                                Action::ToggleAllMedia,
                                            )))
                                            .content(label(
                                                btn_label,
                                                13.5,
                                                palette.primary(),
                                                FontWeight::SEMI_BOLD,
                                            )),
                                    ),
                            )
                            .into(),
                    );
                }
                children.push(
                    StackPanel::new()
                        .spacing(2.0)
                        .margin(Thickness::new(0.0, 0.0, 0.0, 4.0))
                        .children(media_stack)
                        .into(),
                );
            }
        }
        StackPanel::new().spacing(0.0).children(children).into()
    }

    fn render_files_section(
        &self,
        thread: &Thread,
        palette: &Palette,
        context: &mut ViewContext<Self>,
    ) -> View {
        let mut children: Vec<View> = vec![section_header(
            "File",
            self.info_sidebar.files_expanded,
            Section::Files,
            palette,
            context,
        )];
        if self.info_sidebar.files_expanded {
            let all_files: Vec<&ChatMessage> = thread
                .messages
                .iter()
                .rev()
                .filter(|msg| {
                    crate::gui::winui_bridge::photo_url(msg).is_none()
                        && crate::gui::winui_bridge::sticker_target(msg).is_none()
                        && crate::gui::winui_bridge::call_card(msg).is_none()
                        && !crate::gui::winui_bridge::is_voice_message(msg)
                        && crate::gui::winui_bridge::attachment_info(msg).is_some()
                })
                .take(30)
                .collect();
            let total_files = all_files.len();
            let file_limit = if self.info_sidebar.show_all_files {
                30
            } else {
                MAX_RECENT_FILES
            };
            let files: Vec<&ChatMessage> = all_files.into_iter().take(file_limit).collect();
            if files.is_empty() {
                children.push(
                    StackPanel::new()
                        .spacing(6.0)
                        .horizontal_alignment(HorizontalAlignment::Center)
                        .margin(Thickness::new(14.0, 6.0, 14.0, 14.0))
                        .children((
                            Border::new()
                                .horizontal_alignment(HorizontalAlignment::Center)
                                .content(assets::empty_files_icon(48.0)),
                            label(
                                "Chưa có File được chia sẻ",
                                13.0,
                                palette.secondary(),
                                FontWeight::NORMAL,
                            )
                            .text_wrapping(TextWrapping::Wrap)
                            .text_alignment(TextAlignment::Center)
                            .horizontal_alignment(HorizontalAlignment::Center),
                        ))
                        .into(),
                );
            } else {
                let mut rows: Vec<View> = Vec::new();
                for msg in files {
                    let Some((kind_label, file_name)) =
                        crate::gui::winui_bridge::attachment_info(msg)
                    else {
                        continue;
                    };
                    let kind_id =
                        crate::gui::winui_bridge::attachment_kind_id(msg).unwrap_or("generic");
                    let ext =
                        crate::chat::attachment_file_extension(&file_name).to_ascii_uppercase();
                    let size_text = crate::gui::winui_bridge::attachment_file_size(msg)
                        .unwrap_or_else(|| kind_label.to_owned());
                    let date_text = crate::clock::local_datetime(msg.ts)
                        .map(|dt| dt.format("%d/%m/%Y").to_string())
                        .unwrap_or_default();
                    let row_content = Grid::new()
                        .columns([GridLength::Auto, GridLength::STAR])
                        .column_spacing(10.0)
                        .children((
                            Border::new()
                                .vertical_alignment(VerticalAlignment::Center)
                                .content(assets::file_badge_icon(kind_id, &ext, 40.0)),
                            StackPanel::new()
                                .grid_column(1)
                                .spacing(2.0)
                                .vertical_alignment(VerticalAlignment::Center)
                                .children((
                                    label(
                                        &truncate_chars(&file_name, 52),
                                        13.5,
                                        palette.primary(),
                                        FontWeight::SEMI_BOLD,
                                    )
                                    .max_lines(1)
                                    .text_trimming(TextTrimming::CharacterEllipsis),
                                    Grid::new()
                                        .columns([GridLength::STAR, GridLength::Auto])
                                        .children((
                                            label(
                                                &size_text,
                                                12.5,
                                                palette.secondary(),
                                                FontWeight::NORMAL,
                                            ),
                                            label(
                                                &date_text,
                                                12.5,
                                                palette.secondary(),
                                                FontWeight::NORMAL,
                                            )
                                            .grid_column(1),
                                        )),
                                )),
                        ));
                    let row: View = if msg.id.is_empty() {
                        Border::new()
                            .padding(Thickness::new(14.0, 6.0, 14.0, 6.0))
                            .content(row_content)
                            .into()
                    } else {
                        Button::new()
                            .style(ButtonStyle::Subtle)
                            .resource_overrides(zalo_subtle_resources(palette))
                            .padding(Thickness::new(14.0, 6.0, 14.0, 6.0))
                            .min_height(0.0)
                            .horizontal_alignment(HorizontalAlignment::Stretch)
                            .horizontal_content_alignment(HorizontalAlignment::Stretch)
                            .automation_name("Tải file")
                            .on_click(context.message(Message::SaveMedia(msg.id.clone())))
                            .content(row_content)
                            .into()
                    };
                    rows.push(row);
                }
                children.push(
                    StackPanel::new()
                        .spacing(0.0)
                        .margin(Thickness::new(0.0, 0.0, 0.0, 8.0))
                        .children(rows)
                        .into(),
                );
                if total_files > MAX_RECENT_FILES {
                    let toggle_lbl = if self.info_sidebar.show_all_files {
                        "Thu gọn"
                    } else {
                        "Xem tất cả"
                    };
                    children.push(
                        Border::new()
                            .padding(Thickness::new(14.0, 0.0, 14.0, 10.0))
                            .content(
                                Button::new()
                                    .style(ButtonStyle::Subtle)
                                    .resource_overrides(zalo_subtle_resources(palette))
                                    .horizontal_alignment(HorizontalAlignment::Stretch)
                                    .on_click(
                                        context.message(Message::InfoSidebar(
                                            Action::ToggleAllFiles,
                                        )),
                                    )
                                    .content(label(
                                        toggle_lbl,
                                        13.0,
                                        palette.primary(),
                                        FontWeight::SEMI_BOLD,
                                    )),
                            )
                            .into(),
                    );
                }
            }
        }
        StackPanel::new().spacing(0.0).children(children).into()
    }

    fn render_links_section(
        &self,
        thread: &Thread,
        palette: &Palette,
        context: &mut ViewContext<Self>,
    ) -> View {
        let mut children: Vec<View> = vec![section_header(
            "Link",
            self.info_sidebar.links_expanded,
            Section::Links,
            palette,
            context,
        )];
        if self.info_sidebar.links_expanded {
            let all_links = extract_thread_links(thread);
            let total_links = all_links.len();
            let link_limit = if self.info_sidebar.show_all_links {
                30
            } else {
                MAX_RECENT_LINKS
            };
            let links: Vec<_> = all_links.into_iter().take(link_limit).collect();
            if links.is_empty() {
                children.push(
                    StackPanel::new()
                        .spacing(6.0)
                        .horizontal_alignment(HorizontalAlignment::Center)
                        .margin(Thickness::new(14.0, 6.0, 14.0, 14.0))
                        .children((
                            Border::new()
                                .horizontal_alignment(HorizontalAlignment::Center)
                                .content(assets::empty_links_icon(48.0)),
                            label(
                                "Chưa có Link được chia sẻ",
                                13.0,
                                palette.secondary(),
                                FontWeight::NORMAL,
                            )
                            .text_wrapping(TextWrapping::Wrap)
                            .text_alignment(TextAlignment::Center)
                            .horizontal_alignment(HorizontalAlignment::Center),
                        ))
                        .into(),
                );
            } else {
                let mut rows: Vec<View> = Vec::new();
                for (url, title, host) in links {
                    let row_body = Grid::new()
                        .columns([GridLength::Auto, GridLength::STAR])
                        .column_spacing(10.0)
                        .children((
                            Border::new()
                                .width(38.0)
                                .height(38.0)
                                .corner_radius(6.0)
                                .background(palette.quote_bg)
                                .vertical_alignment(VerticalAlignment::Center)
                                .content(
                                    Border::new()
                                        .horizontal_alignment(HorizontalAlignment::Center)
                                        .vertical_alignment(VerticalAlignment::Center)
                                        .content(assets::zalo_icon(
                                            ZaloIcon::Link,
                                            palette.link,
                                            19.0,
                                        )),
                                ),
                            StackPanel::new()
                                .grid_column(1)
                                .spacing(1.0)
                                .vertical_alignment(VerticalAlignment::Center)
                                .children((
                                    label(&title, 13.5, palette.primary(), FontWeight::MEDIUM)
                                        .max_lines(1)
                                        .text_trimming(TextTrimming::CharacterEllipsis),
                                    TextBlock::new()
                                        .text(host)
                                        .font_size(12.5)
                                        .foreground(Brush::Solid(palette.link))
                                        .max_lines(1)
                                        .text_trimming(TextTrimming::CharacterEllipsis),
                                )),
                        ));
                    if let Some(safe_url) = crate::winui::normalize_clickable_web_url(&url) {
                        rows.push(
                            Border::new()
                                .pointer_cursor(InputSystemCursorShape::Hand)
                                .allow_focus_on_interaction(false)
                                .content(
                                    Button::new()
                                        .style(ButtonStyle::Subtle)
                                        .resource_overrides(zalo_subtle_resources(palette))
                                        .padding(Thickness::new(14.0, 6.0, 14.0, 6.0))
                                        .min_height(0.0)
                                        .horizontal_alignment(HorizontalAlignment::Stretch)
                                        .horizontal_content_alignment(HorizontalAlignment::Stretch)
                                        .content(row_body)
                                        .on_click(context.message(Message::OpenExternalUrl(
                                            safe_url.clone(),
                                        )))
                                        .tooltip(safe_url),
                                )
                                .into(),
                        );
                    }
                }
                children.push(
                    StackPanel::new()
                        .spacing(0.0)
                        .margin(Thickness::new(0.0, 0.0, 0.0, 8.0))
                        .children(rows)
                        .into(),
                );
                if total_links > MAX_RECENT_LINKS {
                    let toggle_lbl = if self.info_sidebar.show_all_links {
                        "Thu gọn"
                    } else {
                        "Xem tất cả"
                    };
                    children.push(
                        Border::new()
                            .padding(Thickness::new(14.0, 0.0, 14.0, 10.0))
                            .content(
                                Button::new()
                                    .style(ButtonStyle::Subtle)
                                    .resource_overrides(zalo_subtle_resources(palette))
                                    .horizontal_alignment(HorizontalAlignment::Stretch)
                                    .on_click(
                                        context.message(Message::InfoSidebar(
                                            Action::ToggleAllLinks,
                                        )),
                                    )
                                    .content(label(
                                        toggle_lbl,
                                        13.0,
                                        palette.primary(),
                                        FontWeight::SEMI_BOLD,
                                    )),
                            )
                            .into(),
                    );
                }
            }
        }
        StackPanel::new().spacing(0.0).children(children).into()
    }

    fn render_misc_section(
        &self,
        thread: &Thread,
        palette: &Palette,
        context: &mut ViewContext<Self>,
    ) -> View {
        let tid = thread.id.as_str();
        let vanish_opts = super::group_workspace::vanish_label_and_secs();
        let vanish_idx = super::group_workspace::vanish_index(thread.vanish.as_ref());
        let vanish_labels: [&'static str; 6] = [
            vanish_opts[0].0,
            vanish_opts[1].0,
            vanish_opts[2].0,
            vanish_opts[3].0,
            vanish_opts[4].0,
            vanish_opts[5].0,
        ];
        let mut items: Vec<View> = vec![
            label(
                "Thiết lập khác",
                15.0,
                palette.primary(),
                FontWeight::SEMI_BOLD,
            )
            .margin(Thickness::new(14.0, 2.0, 14.0, 4.0))
            .into(),
            Border::new()
                .padding(Thickness::new(14.0, 4.0, 14.0, 8.0))
                .content(
                    Grid::new()
                        .columns([GridLength::STAR, GridLength::Auto])
                        .column_spacing(8.0)
                        .children((
                            label(
                                "Tin nhắn tự xóa",
                                13.5,
                                palette.primary(),
                                FontWeight::NORMAL,
                            )
                            .vertical_alignment(VerticalAlignment::Center),
                            Border::new()
                                .grid_column(1)
                                .content(super::views::settings_combo(
                                    "Tin nhắn tự xóa",
                                    vanish_labels,
                                    Some(vanish_idx),
                                    context.callback(|idx: Option<usize>| {
                                        let secs = super::group_workspace::vanish_label_and_secs()
                                            .get(idx.unwrap_or(0))
                                            .map(|&(_, d)| d)
                                            .unwrap_or(0);
                                        Message::InfoSidebar(Action::SetVanishDuration(secs))
                                    }),
                                )),
                        )),
                )
                .into(),
            Button::new()
                .style(ButtonStyle::Subtle)
                .resource_overrides(zalo_subtle_resources(palette))
                .padding(Thickness::new(14.0, 7.0, 14.0, 7.0))
                .min_height(0.0)
                .horizontal_alignment(HorizontalAlignment::Stretch)
                .horizontal_content_alignment(HorizontalAlignment::Stretch)
                .on_click(context.message(Message::InfoSidebar(Action::SyncThreadHistory)))
                .content(
                    Grid::new()
                        .columns([GridLength::Auto, GridLength::STAR])
                        .column_spacing(10.0)
                        .children((
                            Border::new()
                                .vertical_alignment(VerticalAlignment::Center)
                                .content(assets::zalo_icon(
                                    ZaloIcon::Sync,
                                    palette.text_secondary,
                                    20.0,
                                )),
                            label(
                                "Đồng bộ lịch sử hội thoại",
                                14.5,
                                palette.primary(),
                                FontWeight::NORMAL,
                            )
                            .grid_column(1)
                            .max_lines(1)
                            .text_trimming(TextTrimming::CharacterEllipsis)
                            .vertical_alignment(VerticalAlignment::Center),
                        )),
                )
                .into(),
            Button::new()
                .style(ButtonStyle::Subtle)
                .resource_overrides(zalo_subtle_resources(palette))
                .padding(Thickness::new(14.0, 7.0, 14.0, 7.0))
                .min_height(0.0)
                .horizontal_alignment(HorizontalAlignment::Stretch)
                .horizontal_content_alignment(HorizontalAlignment::Stretch)
                .on_click(context.message(Message::ThreadMarkUnread(tid.to_owned())))
                .content(
                    Grid::new()
                        .columns([GridLength::Auto, GridLength::STAR])
                        .column_spacing(10.0)
                        .children((
                            Border::new()
                                .vertical_alignment(VerticalAlignment::Center)
                                .content(assets::zalo_icon(
                                    ZaloIcon::UnreadMark,
                                    palette.text_secondary,
                                    20.0,
                                )),
                            label(
                                "Đánh dấu chưa đọc",
                                14.5,
                                palette.primary(),
                                FontWeight::NORMAL,
                            )
                            .grid_column(1)
                            .max_lines(1)
                            .text_trimming(TextTrimming::CharacterEllipsis)
                            .vertical_alignment(VerticalAlignment::Center),
                        )),
                )
                .into(),
            Button::new()
                .style(ButtonStyle::Subtle)
                .resource_overrides(zalo_subtle_resources(palette))
                .padding(Thickness::new(14.0, 7.0, 14.0, 7.0))
                .min_height(0.0)
                .horizontal_alignment(HorizontalAlignment::Stretch)
                .horizontal_content_alignment(HorizontalAlignment::Stretch)
                .on_click(context.message(Message::ThreadHide(tid.to_owned())))
                .content(
                    Grid::new()
                        .columns([GridLength::Auto, GridLength::STAR])
                        .column_spacing(10.0)
                        .children((
                            Border::new()
                                .vertical_alignment(VerticalAlignment::Center)
                                .content(assets::zalo_icon(
                                    ZaloIcon::EyeOff,
                                    palette.text_secondary,
                                    20.0,
                                )),
                            label(
                                "Ẩn hội thoại",
                                14.5,
                                palette.primary(),
                                FontWeight::NORMAL,
                            )
                            .grid_column(1)
                            .max_lines(1)
                            .text_trimming(TextTrimming::CharacterEllipsis)
                            .vertical_alignment(VerticalAlignment::Center),
                        )),
                )
                .into(),
            Button::new()
                .style(ButtonStyle::Subtle)
                .resource_overrides(zalo_subtle_resources(palette))
                .padding(Thickness::new(14.0, 7.0, 14.0, 7.0))
                .min_height(0.0)
                .horizontal_alignment(HorizontalAlignment::Stretch)
                .horizontal_content_alignment(HorizontalAlignment::Stretch)
                .on_click(context.message(Message::InfoSidebar(Action::ReportAbuse)))
                .content(
                    Grid::new()
                        .columns([GridLength::Auto, GridLength::STAR])
                        .column_spacing(10.0)
                        .children((
                            Border::new()
                                .vertical_alignment(VerticalAlignment::Center)
                                .content(assets::zalo_icon(
                                    ZaloIcon::Info,
                                    palette.text_secondary,
                                    20.0,
                                )),
                            label("Báo xấu", 14.5, palette.primary(), FontWeight::NORMAL)
                                .grid_column(1)
                                .max_lines(1)
                                .text_trimming(TextTrimming::CharacterEllipsis)
                                .vertical_alignment(VerticalAlignment::Center),
                        )),
                )
                .into(),
            Button::new()
                .style(ButtonStyle::Subtle)
                .resource_overrides(zalo_subtle_resources(palette))
                .padding(Thickness::new(14.0, 7.0, 14.0, 7.0))
                .min_height(0.0)
                .horizontal_alignment(HorizontalAlignment::Stretch)
                .horizontal_content_alignment(HorizontalAlignment::Stretch)
                .on_click(context.message(Message::SidebarOrg(
                    super::sidebar_org::Action::ConfirmDeleteThread(tid.to_owned()),
                )))
                .content(
                    Grid::new()
                        .columns([GridLength::Auto, GridLength::STAR])
                        .column_spacing(10.0)
                        .children((
                            Border::new()
                                .vertical_alignment(VerticalAlignment::Center)
                                .content(assets::zalo_icon(
                                    ZaloIcon::Trash,
                                    palette.danger,
                                    20.0,
                                )),
                            label(
                                "Xóa lịch sử trò chuyện",
                                14.5,
                                palette.danger_brush(),
                                FontWeight::NORMAL,
                            )
                            .grid_column(1)
                            .max_lines(1)
                            .text_trimming(TextTrimming::CharacterEllipsis)
                            .vertical_alignment(VerticalAlignment::Center),
                        )),
                )
                .into(),
        ];
        if thread.is_group {
            items.push(
                Button::new()
                    .style(ButtonStyle::Subtle)
                    .resource_overrides(zalo_subtle_resources(palette))
                    .padding(Thickness::new(14.0, 7.0, 14.0, 7.0))
                    .min_height(0.0)
                    .horizontal_alignment(HorizontalAlignment::Stretch)
                    .horizontal_content_alignment(HorizontalAlignment::Stretch)
                    .on_click(context.message(Message::SidebarOrg(
                        super::sidebar_org::Action::ConfirmLeaveGroup(tid.to_owned()),
                    )))
                    .content(
                        Grid::new()
                            .columns([GridLength::Auto, GridLength::STAR])
                            .column_spacing(10.0)
                            .children((
                                Border::new()
                                    .vertical_alignment(VerticalAlignment::Center)
                                    .content(assets::zalo_icon(
                                        ZaloIcon::Logout,
                                        palette.danger,
                                        20.0,
                                    )),
                                label(
                                    "Rời nhóm",
                                    14.5,
                                    palette.danger_brush(),
                                    FontWeight::NORMAL,
                                )
                                .grid_column(1)
                                .max_lines(1)
                                .text_trimming(TextTrimming::CharacterEllipsis)
                                .vertical_alignment(VerticalAlignment::Center),
                            )),
                    )
                    .into(),
            );
        }
        items.push(
            Border::new()
                .margin(Thickness::new(14.0, 8.0, 14.0, 0.0))
                .padding(Thickness::new(0.0, 8.0, 0.0, 0.0))
                .border_brush(palette.border_subtle_brush())
                .border_thickness(Thickness::new(0.0, 1.0, 0.0, 0.0))
                .content(
                    Grid::new()
                        .columns([GridLength::STAR, GridLength::Auto])
                        .column_spacing(8.0)
                        .children((
                            label(
                                &format!("{} tin đã tải · ID: {}", thread.messages.len(), tid),
                                11.5,
                                palette.secondary(),
                                FontWeight::NORMAL,
                            )
                            .vertical_alignment(VerticalAlignment::Center)
                            .max_lines(1)
                            .text_trimming(TextTrimming::CharacterEllipsis),
                            Button::new()
                                .grid_column(1)
                                .style(ButtonStyle::Subtle)
                                .resource_overrides(zalo_subtle_resources(palette))
                                .padding(Thickness::new(6.0, 2.0, 6.0, 2.0))
                                .on_click(
                                    context.message(Message::InfoSidebar(Action::CopyThreadId(
                                        tid.to_owned(),
                                    ))),
                                )
                                .content(assets::zalo_icon(
                                    ZaloIcon::Copy,
                                    palette.text_secondary,
                                    13.0,
                                ))
                                .tooltip("Sao chép ID hội thoại"),
                        )),
                )
                .into(),
        );
        Border::new()
            .padding(Thickness::new(0.0, 8.0, 0.0, 16.0))
            .content(StackPanel::new().spacing(2.0).children(items))
            .into()
    }
}
