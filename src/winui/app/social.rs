use super::assets::{self, ZaloIcon};
use super::views::{
    label, render_thread_avatar_view, workspace_header, zalo_danger_button, zalo_icon_button,
    zalo_neutral_button, zalo_primary_button, zalo_subtle_resources, ThreadAvatarStyle,
};
use super::*;
use crate::chat::FriendshipStatus;
use crate::feed::{FeedItem, FeedMedia, SocialUserProfile};

pub(super) type TimelineResult = Result<(Vec<SocialUserProfile>, Vec<FeedItem>), String>;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::winui) enum Workspace {
    #[default]
    Chat,
    Contacts,
    Timeline,
    ChatTools,
    Search,
    DevTools,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::winui) enum ContactsSubtab {
    #[default]
    Friends,
    Groups,
    FriendInvites,
    GroupInvites,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::winui) enum TimelineSubtab {
    #[default]
    Feed,
    Avatars,
    Diagnostics,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::winui) enum ContactRequest {
    Send,
    Accept,
    Reject,
    Cancel,
}

impl ContactRequest {
    fn available(status: FriendshipStatus) -> &'static [(Self, &'static str)] {
        match status {
            FriendshipStatus::Unknown | FriendshipStatus::Stranger => &[(Self::Send, "Kết bạn")],
            FriendshipStatus::IncomingPending => {
                &[(Self::Accept, "Đồng ý"), (Self::Reject, "Từ chối")]
            }
            FriendshipStatus::OutgoingPending => &[(Self::Cancel, "Hủy lời mời")],
            FriendshipStatus::Friend => &[],
        }
    }

    pub(super) fn command(self, user_id: String, user_name: String) -> WorkerCmd {
        match self {
            Self::Send => WorkerCmd::AddFriend { user_id, user_name },
            Self::Accept => WorkerCmd::AcceptFriend { user_id, user_name },
            Self::Reject => WorkerCmd::RejectFriend { user_id, user_name },
            Self::Cancel => WorkerCmd::UndoFriend { user_id, user_name },
        }
    }
}

#[derive(Default)]
pub(super) struct Social {
    pub(super) workspace: Workspace,
    pub(super) search: String,
    pub(super) friend_ids: HashSet<String>,
    phone: String,
    phone_loading: bool,
    phone_result: Option<Result<crate::chat::PhoneLookupResult, String>>,
    pub(super) pending_requests: HashSet<String>,
    timeline: Option<TimelineResult>,
    loading: bool,
    profile: Option<Profile>,
    avatars: Option<Result<Vec<FeedMedia>, String>>,
    avatars_loading: bool,
    contacts_tab: ContactsSubtab,
    timeline_tab: TimelineSubtab,
    timeline_friend_filter: Option<String>,
    lightbox: Option<(String, String)>,
}

impl Social {
    pub(super) fn is_profile_open(&self) -> bool {
        self.profile.is_some()
    }
}

struct Profile {
    id: String,
    title: String,
    details: Option<Result<SocialUserProfile, String>>,
}

impl WinUiApp {
    pub(super) fn open_profile(&mut self, id: String, title: String) {
        if self.app_locked || !self.is_logged_in || !crate::account_manager::is_safe_uin(&id) {
            return;
        }
        let requested = Self::send_worker(WorkerCmd::FetchSocialProfile {
            target_uid: id.clone(),
        });
        let own = id == self.user_uin;
        self.social.profile = Some(Profile {
            id,
            title,
            details: (!requested).then(|| Err("Không thể tải hồ sơ.".into())),
        });
        if own && self.social.avatars.is_none() {
            self.reload_social_avatars();
        } else if !own {
            let photos: Vec<(String, String)> = self
                .threads
                .iter()
                .find(|t| {
                    !t.is_group
                        && t.id == self.social.profile.as_ref().map_or("", |p| p.id.as_str())
                })
                .into_iter()
                .flat_map(|t| t.messages.iter().rev())
                .filter_map(|msg| {
                    let url = crate::gui::winui_bridge::photo_url(msg)?;
                    Some((crate::gui::thumb_cache_key(&url), url))
                })
                .take(4)
                .collect();
            for (key, url) in photos {
                self.request_image(key, url);
            }
            if let Some(profile_id) = self.social.profile.as_ref().map(|p| p.id.clone()) {
                let has_thread_avatar = self
                    .threads
                    .iter()
                    .find(|t| !t.is_group && t.id == profile_id)
                    .and_then(|t| t.avatar.as_deref())
                    .is_some_and(|u| !u.trim().is_empty());
                if !has_thread_avatar {
                    let member_avatar = self
                        .threads
                        .iter()
                        .flat_map(|t| t.presentation.members.iter())
                        .find(|m| m.id == profile_id)
                        .and_then(|m| m.avatar.clone());
                    self.request_avatar(member_avatar.as_deref());
                }
            }
        }
    }

    pub(super) fn close_profile(&mut self) {
        self.social.profile = None;
    }

    pub(super) fn finish_profile(&mut self, id: &str, result: Result<SocialUserProfile, String>) {
        if !self
            .social
            .profile
            .as_ref()
            .is_some_and(|profile| profile.id == id)
        {
            return;
        }
        if let Ok(profile) = &result {
            self.request_avatar(Some(&profile.avatar_url));
            let cover = profile.cover_url.trim();
            if is_web_url(cover) && !cover.ends_with("/default") {
                self.request_image(crate::gui::thumb_cache_key(cover), cover.to_owned());
            }
        }
        if let Some(profile) = &mut self.social.profile {
            profile.details = Some(result);
        }
    }

    pub(super) fn reload_social_avatars(&mut self) {
        if self.app_locked
            || self.social.avatars_loading
            || !self
                .social
                .profile
                .as_ref()
                .is_some_and(|profile| profile.id == self.user_uin)
        {
            return;
        }
        self.social.avatars_loading =
            Self::send_worker(WorkerCmd::FetchMySocialAvatars { page: 1, count: 20 });
        if !self.social.avatars_loading {
            self.social.avatars = Some(Err("Không thể tải kho ảnh Nhật ký.".into()));
        }
    }

    pub(super) fn finish_social_avatars(&mut self, result: Result<Vec<FeedMedia>, String>) {
        self.social.avatars_loading = false;
        if let Ok(media) = &result {
            for item in media.iter().take(20) {
                if let Some(url) = preview_url(item) {
                    self.request_image(crate::gui::thumb_cache_key(url), url.to_owned());
                }
            }
        }
        self.social.avatars = Some(result);
    }

    pub(super) fn render_profile_overlay(
        &self,
        palette: &Palette,
        context: &mut ViewContext<Self>,
    ) -> Option<View> {
        let profile = self.social.profile.as_ref()?;
        let is_own = profile.id == self.user_uin;
        let details_ok = profile.details.as_ref().and_then(|r| r.as_ref().ok());
        let display_name = details_ok
            .map(|d| d.display_name.trim())
            .filter(|s| !s.is_empty())
            .or_else(|| {
                let t = profile.title.trim();
                (!t.is_empty()).then_some(t)
            })
            .unwrap_or("Tài khoản Zalo")
            .to_owned();
        let avatar_key = details_ok
            .and_then(|d| crate::gui::avatar_cache_key(&d.avatar_url))
            .or_else(|| {
                if is_own {
                    self.user_avatar_key()
                } else {
                    self.threads
                        .iter()
                        .find(|t| !t.is_group && t.id == profile.id)
                        .and_then(Self::thread_avatar_key)
                        .or_else(|| {
                            self.threads
                                .iter()
                                .flat_map(|t| t.presentation.members.iter())
                                .find(|m| m.id == profile.id)
                                .and_then(|m| m.avatar.as_deref())
                                .and_then(crate::gui::avatar_cache_key)
                        })
                }
            });
        let cover_img = details_ok
            .map(|d| d.cover_url.trim())
            .filter(|url| is_web_url(url) && !url.ends_with("/default"))
            .and_then(|url| self.images.get(&crate::gui::thumb_cache_key(url)));

        let header = Border::new()
            .grid_row(0)
            .height(48.0)
            .border_brush(palette.border_subtle_brush())
            .border_thickness(Thickness::new(0.0, 0.0, 0.0, 1.0))
            .padding(Thickness::new(16.0, 0.0, 10.0, 0.0))
            .content(
                Grid::new()
                    .columns([GridLength::STAR, GridLength::Auto])
                    .children((
                        label(
                            "Thông tin tài khoản",
                            15.5,
                            palette.primary(),
                            FontWeight::SEMI_BOLD,
                        )
                        .vertical_alignment(VerticalAlignment::Center),
                        zalo_icon_button(ZaloIcon::Close, 14.0, palette.text_primary, palette)
                            .grid_column(1)
                            .width(32.0)
                            .height(32.0)
                            .padding(0.0)
                            .vertical_alignment(VerticalAlignment::Center)
                            .automation_name("Đóng")
                            .on_click(context.message(Message::CloseProfile))
                            .tooltip("Đóng (Esc)"),
                    )),
            );

        let cover_bg = if palette.is_dark {
            Color::rgb(28, 45, 68)
        } else {
            Color::rgb(209, 229, 255)
        };
        let cover_view: View = if let Some(img) = cover_img {
            Border::new()
                .height(152.0)
                .corner_radius(CornerRadius::new(0.0, 0.0, 0.0, 0.0))
                .vertical_alignment(VerticalAlignment::Top)
                .horizontal_alignment(HorizontalAlignment::Stretch)
                .background(Brush::Solid(cover_bg))
                .content(
                    Image::new()
                        .source_data(img.clone())
                        .height(152.0)
                        .horizontal_alignment(HorizontalAlignment::Stretch)
                        .stretch(Stretch::UniformToFill),
                )
                .into()
        } else {
            Border::new()
                .height(152.0)
                .vertical_alignment(VerticalAlignment::Top)
                .horizontal_alignment(HorizontalAlignment::Stretch)
                .background(Brush::Solid(cover_bg))
                .into()
        };

        let mut name_stack: Vec<View> = vec![label(
            &display_name,
            16.5,
            palette.primary(),
            FontWeight::SEMI_BOLD,
        )
        .max_lines(2)
        .text_wrapping(TextWrapping::Wrap)
        .text_trimming(TextTrimming::CharacterEllipsis)
        .into()];
        if let Some(bio) = details_ok
            .map(|d| d.status.trim())
            .filter(|s| !s.is_empty())
        {
            name_stack.push(
                label(bio, 12.5, palette.secondary(), FontWeight::NORMAL)
                    .text_wrapping(TextWrapping::Wrap)
                    .max_lines(3)
                    .into(),
            );
        }
        let hero = Grid::new().children((
            cover_view,
            Grid::new()
                .columns([GridLength::Auto, GridLength::STAR])
                .column_spacing(14.0)
                .margin(Thickness::new(16.0, 114.0, 16.0, 14.0))
                .children((
                    Grid::new()
                        .width(76.0)
                        .height(76.0)
                        .vertical_alignment(VerticalAlignment::Top)
                        .children((
                            Border::new()
                                .width(76.0)
                                .height(76.0)
                                .corner_radius(38.0)
                                .background(palette.header()),
                            self.render_avatar(
                                avatar_key.as_deref(),
                                &display_name,
                                70.0,
                                palette,
                            )
                            .horizontal_alignment(HorizontalAlignment::Center)
                            .vertical_alignment(VerticalAlignment::Center),
                        )),
                    StackPanel::new()
                        .grid_column(1)
                        .spacing(3.0)
                        .margin(Thickness::new(0.0, 44.0, 0.0, 0.0))
                        .children(name_stack),
                )),
        ));

        let section_divider = || -> View {
            Border::new()
                .height(6.0)
                .background(palette.bg())
                .horizontal_alignment(HorizontalAlignment::Stretch)
                .into()
        };

        let mut sections: Vec<View> = vec![hero.into()];

        if !is_own {
            let can_call_contact = self
                .threads
                .iter()
                .find(|t| !t.is_group && t.id == profile.id)
                .map_or(
                    !profile.id.is_empty() && profile.id != "0" && profile.id != self.user_uin,
                    |t| self.can_call(t),
                );
            sections.push(
                Border::new()
                    .padding(Thickness::new(16.0, 0.0, 16.0, 14.0))
                    .content(
                        Grid::new()
                            .columns([GridLength::STAR, GridLength::STAR])
                            .column_spacing(10.0)
                            .children((
                                zalo_neutral_button("Gọi điện", palette)
                                    .horizontal_alignment(HorizontalAlignment::Stretch)
                                    .is_enabled(can_call_contact && self.call.is_none())
                                    .on_click(
                                        context.message(Message::ProfileCall(profile.id.clone())),
                                    ),
                                zalo_primary_button("Nhắn tin", palette)
                                    .grid_column(1)
                                    .horizontal_alignment(HorizontalAlignment::Stretch)
                                    .on_click(context.message(Message::ProfileChat(
                                        profile.id.clone(),
                                        display_name.clone(),
                                    ))),
                            )),
                    )
                    .into(),
            );
        }

        sections.push(section_divider());

        let mut info_rows: Vec<View> = vec![label(
            "Thông tin cá nhân",
            14.0,
            palette.primary(),
            FontWeight::SEMI_BOLD,
        )
        .into()];
        match &profile.details {
            None => info_rows.push(
                ProgressBar::new()
                    .is_indeterminate(true)
                    .automation_name("Đang tải hồ sơ")
                    .into(),
            ),
            Some(Err(error)) => info_rows.push(
                label(error, 12.5, palette.secondary(), FontWeight::NORMAL)
                    .text_wrapping(TextWrapping::Wrap)
                    .into(),
            ),
            Some(Ok(details)) => {
                let gender_text = match details.gender {
                    1 => "Nữ",
                    0 => "Nam",
                    _ => "Chưa cập nhật",
                };
                let dob_text = if details.sdob.trim().is_empty() {
                    "••/••/••••"
                } else {
                    details.sdob.trim()
                };
                let phone_text = if is_own && !self.user_phone.trim().is_empty() {
                    self.user_phone.trim()
                } else {
                    "••••••••••"
                };
                let info_row = |field: &str, value: &str| -> View {
                    Grid::new()
                        .columns([GridLength::Pixel(104.0), GridLength::STAR])
                        .column_spacing(8.0)
                        .children((
                            label(field, 13.0, palette.secondary(), FontWeight::NORMAL),
                            label(value, 13.0, palette.primary(), FontWeight::NORMAL)
                                .grid_column(1)
                                .text_wrapping(TextWrapping::Wrap)
                                .is_text_selection_enabled(true),
                        ))
                        .into()
                };
                info_rows.push(info_row("Giới tính", gender_text));
                info_rows.push(info_row("Ngày sinh", dob_text));
                info_rows.push(info_row("Điện thoại", phone_text));
                if is_own {
                    info_rows.push(
                        label(
                            "Chỉ bạn bè có lưu số của bạn trong danh bạ máy xem được số này",
                            11.5,
                            palette.secondary(),
                            FontWeight::NORMAL,
                        )
                        .text_wrapping(TextWrapping::Wrap)
                        .margin(Thickness::new(0.0, 2.0, 0.0, 0.0))
                        .into(),
                    );
                }
            }
        }
        sections.push(
            Border::new()
                .padding(Thickness::new(16.0, 14.0, 16.0, 14.0))
                .content(StackPanel::new().spacing(10.0).children(info_rows))
                .into(),
        );

        sections.push(section_divider());

        let mut photo_section: Vec<View> = Vec::new();
        if is_own {
            photo_section.push(
                Grid::new()
                    .columns([GridLength::STAR, GridLength::Auto])
                    .children((
                        label(
                            "Kho ảnh Nhật ký",
                            14.0,
                            palette.primary(),
                            FontWeight::SEMI_BOLD,
                        )
                        .vertical_alignment(VerticalAlignment::Center),
                        zalo_icon_button(ZaloIcon::Sync, 14.0, palette.text_secondary, palette)
                            .grid_column(1)
                            .width(28.0)
                            .height(28.0)
                            .padding(0.0)
                            .is_enabled(!self.social.avatars_loading)
                            .automation_name("Làm mới kho ảnh")
                            .on_click(context.message(Message::ReloadSocialAvatars))
                            .tooltip("Làm mới kho ảnh"),
                    ))
                    .into(),
            );
            if self.social.avatars_loading {
                photo_section.push(
                    ProgressBar::new()
                        .is_indeterminate(true)
                        .automation_name("Đang tải kho ảnh")
                        .into(),
                );
            }
            match &self.social.avatars {
                Some(Ok(photos)) if !photos.is_empty() => {
                    let mut grid_rows: Vec<View> = Vec::new();
                    for chunk in photos.iter().take(8).collect::<Vec<_>>().chunks(4) {
                        let cells: Vec<View> = chunk
                            .iter()
                            .enumerate()
                            .map(|(col, photo)| {
                                let img = preview_url(photo).and_then(|url| {
                                    self.images.get(&crate::gui::thumb_cache_key(url))
                                });
                                let inner: View = if let Some(bytes) = img {
                                    Image::new()
                                        .source_data(bytes.clone())
                                        .height(72.0)
                                        .stretch(Stretch::UniformToFill)
                                        .into()
                                } else {
                                    Border::new()
                                        .height(72.0)
                                        .background(palette.quote_bg)
                                        .content(assets::zalo_icon(
                                            ZaloIcon::Photo,
                                            palette.text_secondary,
                                            18.0,
                                        ))
                                        .into()
                                };
                                Border::new()
                                    .grid_column(col as i32)
                                    .height(72.0)
                                    .corner_radius(6.0)
                                    .background(palette.quote_bg)
                                    .content(inner)
                                    .into()
                            })
                            .collect();
                        grid_rows.push(
                            Grid::new()
                                .columns([GridLength::STAR; 4])
                                .column_spacing(6.0)
                                .children(cells)
                                .into(),
                        );
                    }
                    photo_section.push(StackPanel::new().spacing(6.0).children(grid_rows).into());
                }
                Some(Err(error)) => photo_section.push(
                    label(error, 12.5, palette.secondary(), FontWeight::NORMAL)
                        .text_wrapping(TextWrapping::Wrap)
                        .into(),
                ),
                Some(Ok(_)) => photo_section.push(
                    label(
                        "Chưa có ảnh để hiển thị.",
                        12.5,
                        palette.secondary(),
                        FontWeight::NORMAL,
                    )
                    .horizontal_alignment(HorizontalAlignment::Center)
                    .margin(Thickness::new(0.0, 12.0, 0.0, 8.0))
                    .into(),
                ),
                None => {}
            }
        } else {
            photo_section
                .push(label("Hình ảnh", 14.0, palette.primary(), FontWeight::SEMI_BOLD).into());
            let shared_photos: Vec<(String, String)> = self
                .threads
                .iter()
                .find(|t| !t.is_group && t.id == profile.id)
                .into_iter()
                .flat_map(|t| t.messages.iter().rev())
                .filter_map(|msg| {
                    let url = crate::gui::winui_bridge::photo_url(msg)?;
                    Some((msg.id.clone(), url))
                })
                .take(4)
                .collect();
            if shared_photos.is_empty() {
                photo_section.push(
                    label(
                        "Chưa có ảnh nào được chia sẻ",
                        12.5,
                        palette.secondary(),
                        FontWeight::NORMAL,
                    )
                    .horizontal_alignment(HorizontalAlignment::Center)
                    .margin(Thickness::new(0.0, 14.0, 0.0, 8.0))
                    .into(),
                );
            } else {
                let cells: Vec<View> = shared_photos
                    .into_iter()
                    .enumerate()
                    .map(|(col, (msg_id, url))| {
                        let key = crate::gui::thumb_cache_key(&url);
                        let inner: View = if let Some(img) = self.images.get(&key) {
                            Image::new()
                                .source_data(img.clone())
                                .height(72.0)
                                .stretch(Stretch::UniformToFill)
                                .into()
                        } else {
                            Border::new()
                                .height(72.0)
                                .background(palette.quote_bg)
                                .content(assets::zalo_icon(
                                    ZaloIcon::Photo,
                                    palette.text_secondary,
                                    18.0,
                                ))
                                .into()
                        };
                        let tile = Border::new()
                            .height(72.0)
                            .corner_radius(6.0)
                            .background(palette.quote_bg)
                            .content(inner);
                        if msg_id.is_empty() {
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
                                .on_click(context.message(Message::OpenPhoto(msg_id)))
                                .content(tile)
                                .into()
                        }
                    })
                    .collect();
                photo_section.push(
                    Grid::new()
                        .columns([GridLength::STAR; 4])
                        .column_spacing(6.0)
                        .children(cells)
                        .into(),
                );
            }
        }
        sections.push(
            Border::new()
                .padding(Thickness::new(16.0, 14.0, 16.0, 14.0))
                .content(StackPanel::new().spacing(10.0).children(photo_section))
                .into(),
        );

        sections.push(section_divider());

        if is_own {
            sections.push(
                Border::new()
                    .border_brush(palette.border_subtle_brush())
                    .border_thickness(Thickness::new(0.0, 1.0, 0.0, 0.0))
                    .padding(Thickness::new(12.0, 10.0, 12.0, 14.0))
                    .content(
                        zalo_neutral_button("Mở cài đặt tài khoản", palette)
                            .horizontal_alignment(HorizontalAlignment::Stretch)
                            .on_click(context.message(Message::ProfileOpenSettings)),
                    )
                    .into(),
            );
        } else {
            let mutual_groups = self
                .threads
                .iter()
                .filter(|t| t.is_group && t.presentation.members.iter().any(|m| m.id == profile.id))
                .count();
            sections.push(
                StackPanel::new()
                    .spacing(0.0)
                    .margin(Thickness::new(0.0, 4.0, 0.0, 8.0))
                    .children((
                        Border::new()
                            .padding(Thickness::new(16.0, 10.0, 16.0, 10.0))
                            .content(
                                StackPanel::new()
                                    .orientation(Orientation::Horizontal)
                                    .spacing(12.0)
                                    .children((
                                        Border::new()
                                            .vertical_alignment(VerticalAlignment::Center)
                                            .content(assets::zalo_icon(
                                                ZaloIcon::Group,
                                                palette.text_secondary,
                                                16.0,
                                            )),
                                        label(
                                            &format!("Nhóm chung ({mutual_groups})"),
                                            13.0,
                                            palette.primary(),
                                            FontWeight::NORMAL,
                                        )
                                        .vertical_alignment(VerticalAlignment::Center),
                                    )),
                            ),
                        Button::new()
                            .style(ButtonStyle::Subtle)
                            .resource_overrides(zalo_subtle_resources(palette))
                            .horizontal_alignment(HorizontalAlignment::Stretch)
                            .horizontal_content_alignment(HorizontalAlignment::Left)
                            .padding(Thickness::new(16.0, 10.0, 16.0, 10.0))
                            .automation_name("Sao chép Zalo ID")
                            .on_click(context.message(Message::ProfileCopyId(profile.id.clone())))
                            .content(
                                StackPanel::new()
                                    .orientation(Orientation::Horizontal)
                                    .spacing(12.0)
                                    .children((
                                        Border::new()
                                            .vertical_alignment(VerticalAlignment::Center)
                                            .content(assets::zalo_icon(
                                                ZaloIcon::Copy,
                                                palette.text_secondary,
                                                16.0,
                                            )),
                                        label(
                                            "Sao chép Zalo ID",
                                            13.0,
                                            palette.primary(),
                                            FontWeight::NORMAL,
                                        )
                                        .vertical_alignment(VerticalAlignment::Center),
                                    )),
                            ),
                    ))
                    .into(),
            );
        }

        let max_h = (self.window_height - 64.0).clamp(180.0, 680.0);
        let modal_w = (self.window_width - 32.0).clamp(280.0, 400.0);
        let modal = Border::new()
            .width(modal_w)
            .max_height(max_h)
            .horizontal_alignment(HorizontalAlignment::Center)
            .vertical_alignment(VerticalAlignment::Center)
            .background(palette.header())
            .border_brush(palette.border_brush())
            .border_thickness(1.0)
            .corner_radius(8.0)
            .content(
                Grid::new()
                    .rows([GridLength::Auto, GridLength::STAR])
                    .children((
                        header,
                        ScrollViewer::new()
                            .grid_row(1)
                            .vertical_scroll_bar_visibility(ScrollBarVisibility::Auto)
                            .horizontal_scroll_bar_visibility(ScrollBarVisibility::Disabled)
                            .content(StackPanel::new().spacing(0.0).children(sections)),
                    )),
            );

        Some(
            Grid::new()
                .horizontal_alignment(HorizontalAlignment::Stretch)
                .vertical_alignment(VerticalAlignment::Stretch)
                .children((
                    Border::new()
                        .background(Brush::Solid(Color::argb(150, 0, 0, 0)))
                        .horizontal_alignment(HorizontalAlignment::Stretch)
                        .vertical_alignment(VerticalAlignment::Stretch)
                        .on_pointer_pressed(
                            context.callback(|_: PointerEventInfo| Message::CloseProfile),
                        ),
                    modal,
                ))
                .into(),
        )
    }

    pub(super) fn is_current_account(&self, account: &str, epoch: u64) -> bool {
        self.is_logged_in
            && !account.is_empty()
            && account == self.user_uin
            && epoch == self.active_account_epoch
            && epoch == crate::account_manager::account_epoch()
    }

    pub(super) fn select_workspace(&mut self, workspace: Workspace) {
        if workspace != self.social.workspace {
            self.invalidate_attachment_input();
            self.clear_reaction_burst();
        }
        self.hovered_message_actions = None;
        self.focused_message_actions = None;
        self.elevated_transcript_row = None;
        self.active_message_popup_host = None;
        self.social.workspace = workspace;
        if workspace == Workspace::Timeline && self.social.timeline.is_none() {
            self.reload_timeline();
        }
        if workspace == Workspace::ChatTools {
            self.refresh_chat_tools();
        }
    }

    pub(super) fn reload_timeline(&mut self) {
        if self.app_locked || !self.is_logged_in || self.social.loading {
            return;
        }
        let request = crate::gui::winui_bridge::timeline_request(&self.threads, &self.user_uin);
        if Self::send_worker(request) {
            self.social.loading = true;
        } else {
            self.social.timeline = Some(Err("Không thể tải nhật ký.".into()));
        }
    }

    pub(super) fn change_contact_phone(&mut self, phone: String) {
        if !self.social.phone_loading && self.social.phone != phone {
            self.social.phone = phone;
            self.social.phone_result = None;
        }
    }

    pub(super) fn find_contact_by_phone(&mut self) {
        if self.app_locked || !self.is_logged_in || self.social.phone_loading {
            return;
        }
        let phone = self.social.phone.trim();
        if crate::chat::normalize_phone_for_lookup(phone).len() < 8 {
            self.social.phone_result =
                Some(Err("Nhập số điện thoại hợp lệ để tìm tài khoản.".into()));
            return;
        }
        self.social.phone_result = None;
        if Self::send_worker(WorkerCmd::LookupPhone {
            phone: phone.to_owned(),
        }) {
            self.social.phone_loading = true;
        } else {
            self.social.phone_result = Some(Err("Không thể gửi yêu cầu tìm tài khoản.".into()));
        }
    }

    pub(super) fn finish_phone_lookup(
        &mut self,
        result: Result<crate::chat::PhoneLookupResult, String>,
    ) {
        if !self.social.phone_loading {
            return;
        }
        self.social.phone_loading = false;
        if let Ok(profile) = &result {
            self.request_avatar(Some(&profile.avatar));
        }
        self.social.phone_result = Some(result);
    }

    pub(super) fn request_contact_action(&mut self, action: ContactRequest, id: &str) {
        let Some(Ok(profile)) = &self.social.phone_result else {
            return;
        };
        if self.app_locked
            || !self.is_logged_in
            || profile.user_id != id
            || id == self.user_uin
            || id == "0"
            || !crate::account_manager::is_safe_uin(id)
            || self.social.pending_requests.contains(id)
            || !ContactRequest::available(profile.friendship)
                .iter()
                .any(|&(available, _)| available == action)
        {
            return;
        }
        if Self::send_worker(action.command(id.to_owned(), profile.display_name.clone())) {
            self.social.pending_requests.insert(id.to_owned());
        } else {
            self.set_banner(BannerKind::Error, "Không thể gửi yêu cầu kết bạn.");
        }
    }

    pub(super) fn finish_contact_action(
        &mut self,
        id: &str,
        result: Result<FriendshipStatus, String>,
        feedback: String,
    ) {
        if !self.social.pending_requests.remove(id) {
            return;
        }
        if let Ok(status) = result {
            if let Some(Ok(profile)) = &mut self.social.phone_result {
                if profile.user_id == id {
                    profile.friendship = status;
                }
            }
            if status == FriendshipStatus::Friend {
                self.social.friend_ids.insert(id.to_owned());
            }
            for thread in self
                .threads
                .iter_mut()
                .filter(|thread| thread.id == id && !thread.is_group)
            {
                thread.presentation.is_friend = Some(status == FriendshipStatus::Friend);
            }
        }
        if !self.app_locked {
            self.set_banner(
                if result.is_ok() {
                    BannerKind::Success
                } else {
                    BannerKind::Error
                },
                feedback,
            );
        }
    }

    pub(super) fn chat_with_found_contact(&mut self) {
        if self.app_locked || !self.is_logged_in {
            return;
        }
        let Some(Ok(profile)) = &self.social.phone_result else {
            return;
        };
        let id = profile.user_id.clone();
        if id == self.user_uin || id == "0" || !crate::account_manager::is_safe_uin(&id) {
            return;
        }
        if !self.threads.iter().any(|thread| thread.id == id) {
            self.threads.push(Thread {
                id: id.clone(),
                name: profile.display_name.clone(),
                avatar: (!profile.avatar.is_empty()).then(|| profile.avatar.clone()),
                presentation: crate::chat::SidebarPresentation {
                    is_friend: Some(profile.friendship == crate::chat::FriendshipStatus::Friend),
                    ..Default::default()
                },
                ..Default::default()
            });
        }
        self.social.workspace = Workspace::Chat;
        self.open_thread(id);
    }

    pub(super) fn finish_timeline(&mut self, result: TimelineResult) {
        self.social.loading = false;
        if let Ok((_, items)) = &result {
            for item in items.iter().take(40) {
                self.request_avatar(Some(&item.author.avatar_url));
                for media in item.media_list.iter().take(6) {
                    if let Some(url) = preview_url(media) {
                        self.request_image(crate::gui::thumb_cache_key(url), url.to_owned());
                    }
                }
            }
        }
        self.social.timeline = Some(result);
    }

    pub(super) fn select_contacts_subtab(&mut self, tab: ContactsSubtab) {
        self.social.contacts_tab = tab;
    }

    pub(super) fn select_timeline_subtab(&mut self, tab: TimelineSubtab) {
        self.social.timeline_tab = tab;
        if tab == TimelineSubtab::Avatars && self.social.avatars.is_none() && !self.social.avatars_loading
        {
            self.social.avatars_loading =
                Self::send_worker(WorkerCmd::FetchMySocialAvatars { page: 1, count: 24 });
            if !self.social.avatars_loading {
                self.social.avatars = Some(Err("Không thể tải kho ảnh Nhật ký.".into()));
            }
        }
    }

    pub(super) fn set_timeline_friend_filter(&mut self, uid: Option<String>) {
        self.social.timeline_friend_filter = uid;
    }

    pub(super) fn open_timeline_lightbox(&mut self, url: String, caption: String) {
        if is_web_url(&url) {
            self.request_image(crate::gui::thumb_cache_key(&url), url.clone());
            self.social.lightbox = Some((url, caption));
        }
    }

    pub(super) fn close_timeline_lightbox(&mut self) {
        self.social.lightbox = None;
    }

    pub(super) fn render_timeline_lightbox(
        &self,
        palette: &Palette,
        context: &mut ViewContext<Self>,
    ) -> Option<View> {
        let (url, caption) = self.social.lightbox.as_ref()?;
        let img = self.images.get(&crate::gui::thumb_cache_key(url));
        let modal_w = (self.window_width - 48.0).clamp(320.0, 960.0);
        let modal_h = (self.window_height - 64.0).clamp(240.0, 720.0);
        let media_view: View = match img {
            Some(data) => Image::new()
                .source_data(data.clone())
                .stretch(Stretch::Uniform)
                .into(),
            None => label(
                "Đang tải ảnh...",
                13.5,
                palette.secondary(),
                FontWeight::NORMAL,
            )
            .horizontal_alignment(HorizontalAlignment::Center)
            .vertical_alignment(VerticalAlignment::Center)
            .into(),
        };
        Some(
            Grid::new()
                .horizontal_alignment(HorizontalAlignment::Stretch)
                .vertical_alignment(VerticalAlignment::Stretch)
                .children((
                    Border::new()
                        .background(Brush::Solid(Color::argb(190, 0, 0, 0)))
                        .on_pointer_pressed(
                            context.callback(|_: PointerEventInfo| Message::CloseTimelineLightbox),
                        ),
                    Border::new()
                        .width(modal_w)
                        .height(modal_h)
                        .horizontal_alignment(HorizontalAlignment::Center)
                        .vertical_alignment(VerticalAlignment::Center)
                        .background(palette.header())
                        .border_brush(palette.border_brush())
                        .border_thickness(1.0)
                        .corner_radius(10.0)
                        .content(
                            Grid::new()
                                .rows([GridLength::Auto, GridLength::STAR])
                                .children((
                                    Border::new()
                                        .grid_row(0)
                                        .padding(Thickness::new(14.0, 10.0, 10.0, 10.0))
                                        .border_brush(palette.border_subtle_brush())
                                        .border_thickness(Thickness::new(0.0, 0.0, 0.0, 1.0))
                                        .content(
                                            Grid::new()
                                                .columns([
                                                    GridLength::STAR,
                                                    GridLength::Auto,
                                                    GridLength::Auto,
                                                ])
                                                .column_spacing(8.0)
                                                .children((
                                                    label(
                                                        caption,
                                                        13.5,
                                                        palette.primary(),
                                                        FontWeight::SEMI_BOLD,
                                                    )
                                                    .vertical_alignment(VerticalAlignment::Center)
                                                    .max_lines(1)
                                                    .text_trimming(TextTrimming::CharacterEllipsis),
                                                    zalo_neutral_button("Mở trình duyệt", palette)
                                                        .grid_column(1)
                                                        .on_click(context.message(
                                                            Message::OpenExternalUrl(url.clone()),
                                                        )),
                                                    zalo_icon_button(
                                                        ZaloIcon::Close,
                                                        14.0,
                                                        palette.text_secondary,
                                                        palette,
                                                    )
                                                    .grid_column(2)
                                                    .on_click(context.message(
                                                        Message::CloseTimelineLightbox,
                                                    )),
                                                )),
                                        ),
                                    Border::new()
                                        .grid_row(1)
                                        .padding(Thickness::uniform(12.0))
                                        .background(Brush::Solid(Color::rgb(12, 14, 16)))
                                        .content(media_view),
                                )),
                        ),
                ))
                .into(),
        )
    }

    pub(super) fn render_contacts(
        &self,
        palette: &Palette,
        context: &mut ViewContext<Self>,
    ) -> View {
        let query = self.social.search.trim().to_lowercase();
        let tab = self.social.contacts_tab;
        let tab_btn = |t: ContactsSubtab, title: &str, ctx: &mut ViewContext<Self>| -> View {
            let active = tab == t;
            Border::new()
                .corner_radius(6.0)
                .background(if active {
                    palette.accent_tonal_bg
                } else {
                    palette.btn_neutral_bg
                })
                .content(
                    Button::new()
                        .style(ButtonStyle::Subtle)
                        .resource_overrides(zalo_subtle_resources(palette))
                        .padding(Thickness::new(10.0, 5.0, 10.0, 5.0))
                        .on_click(ctx.message(Message::ContactsSubtab(t)))
                        .content(label(
                            title,
                            12.5,
                            Brush::Solid(if active {
                                palette.accent_tonal_text
                            } else {
                                palette.text_primary
                            }),
                            if active {
                                FontWeight::SEMI_BOLD
                            } else {
                                FontWeight::MEDIUM
                            },
                        )),
                )
                .into()
        };
        let subtab_bar = ScrollView::new()
            .content_orientation(ScrollingContentOrientation::Horizontal)
            .horizontal_scroll_bar_visibility(ScrollingScrollBarVisibility::Hidden)
            .vertical_scroll_bar_visibility(ScrollingScrollBarVisibility::Hidden)
            .content(
                StackPanel::new()
                    .orientation(Orientation::Horizontal)
                    .spacing(6.0)
                    .children([
                        tab_btn(ContactsSubtab::Friends, "Bạn bè", context),
                        tab_btn(ContactsSubtab::Groups, "Nhóm", context),
                        tab_btn(ContactsSubtab::FriendInvites, "Lời mời kết bạn", context),
                        tab_btn(ContactsSubtab::GroupInvites, "Lời mời vào nhóm", context),
                    ]),
            );
        let header = workspace_header("Danh bạ", None, palette);
        let mut rows: Vec<View> = vec![
            subtab_bar.into(),
            TextBox::new()
                .text(&self.social.search)
                .placeholder_text("Tìm bạn bè hoặc nhóm")
                .on_text_changed(
                    context
                        .callback(|text: Rc<str>| Message::ContactSearchChanged(text.to_string())),
                )
                .into(),
            Grid::new()
                .columns([GridLength::STAR, GridLength::Auto])
                .column_spacing(8.0)
                .children((
                    TextBox::new()
                        .automation_name("Số điện thoại liên hệ")
                        .placeholder_text("Số điện thoại")
                        .text(&self.social.phone)
                        .is_enabled(!self.social.phone_loading)
                        .on_text_changed(context.callback(|text: Rc<str>| {
                            Message::PhoneLookupChanged(text.to_string())
                        })),
                    zalo_primary_button("Tìm tài khoản", palette)
                        .grid_column(1)
                        .is_enabled(
                            !self.social.phone.trim().is_empty() && !self.social.phone_loading,
                        )
                        .on_click(context.message(Message::FindContactByPhone)),
                ))
                .into(),
        ];
        if self.social.phone_loading {
            rows.push(
                ProgressBar::new()
                    .is_indeterminate(true)
                    .automation_name("Đang tìm tài khoản")
                    .into(),
            );
        }
        match &self.social.phone_result {
            Some(Ok(profile)) => {
                let key = crate::gui::avatar_cache_key(&profile.avatar);
                let eligible = profile.user_id != self.user_uin
                    && profile.user_id != "0"
                    && crate::account_manager::is_safe_uin(&profile.user_id);
                let mut actions: Vec<View> = vec![zalo_primary_button("Nhắn tin", palette)
                    .is_enabled(eligible)
                    .on_click(context.message(Message::ChatWithFoundContact))
                    .into()];
                if crate::account_manager::is_safe_uin(&profile.user_id) && profile.user_id != "0" {
                    actions.push(
                        zalo_neutral_button("Hồ sơ", palette)
                            .on_click(context.message(Message::OpenProfile(
                                profile.user_id.clone(),
                                profile.display_name.clone(),
                            )))
                            .into(),
                    );
                }
                if eligible {
                    actions.extend(ContactRequest::available(profile.friendship).iter().map(
                        |&(action, title)| {
                            let btn = match action {
                                ContactRequest::Send | ContactRequest::Accept => {
                                    zalo_primary_button(title, palette)
                                }
                                ContactRequest::Cancel => zalo_neutral_button(title, palette),
                                ContactRequest::Reject => zalo_danger_button(title, palette, true),
                            };
                            btn.is_enabled(!self.social.pending_requests.contains(&profile.user_id))
                                .on_click(context.message(Message::ContactRequest(
                                    action,
                                    profile.user_id.clone(),
                                )))
                                .into()
                        },
                    ));
                }
                rows.push(
                    Border::new()
                        .background(palette.header())
                        .border_brush(palette.border_subtle_brush())
                        .border_thickness(1.0)
                        .corner_radius(8.0)
                        .padding(Thickness::uniform(12.0))
                        .content(
                            StackPanel::new().spacing(8.0).children((
                                Grid::new()
                                    .columns([GridLength::Auto, GridLength::STAR])
                                    .column_spacing(10.0)
                                    .children((
                                        self.render_avatar(
                                            key.as_deref(),
                                            &profile.display_name,
                                            36.0,
                                            palette,
                                        ),
                                        label(
                                            &profile.display_name,
                                            14.0,
                                            palette.primary(),
                                            FontWeight::SEMI_BOLD,
                                        )
                                        .grid_column(1)
                                        .vertical_alignment(VerticalAlignment::Center)
                                        .text_trimming(TextTrimming::CharacterEllipsis)
                                        .max_lines(1),
                                    )),
                                ScrollViewer::new()
                                    .horizontal_scroll_bar_visibility(ScrollBarVisibility::Auto)
                                    .vertical_scroll_bar_visibility(ScrollBarVisibility::Disabled)
                                    .content(
                                        StackPanel::new()
                                            .spacing(6.0)
                                            .orientation(Orientation::Horizontal)
                                            .children(actions),
                                    ),
                            )),
                        )
                        .into(),
                );
            }
            Some(Err(error)) => rows.push(
                label(error, 13.0, palette.secondary(), FontWeight::NORMAL)
                    .text_wrapping(TextWrapping::Wrap)
                    .into(),
            ),
            None => {}
        }
        match tab {
            ContactsSubtab::Friends => {
                let mut friends: Vec<_> = self
                    .threads
                    .iter()
                    .filter(|thread| {
                        !thread.is_group
                            && !thread.presentation.hidden
                            && !self.settings.hidden_threads.contains(&thread.id)
                            && (thread.presentation.is_friend == Some(true)
                                || self.social.friend_ids.contains(&thread.id))
                            && (query.is_empty() || thread.name.to_lowercase().contains(&query))
                    })
                    .collect();
                friends.sort_by_cached_key(|thread| thread.name.to_lowercase());
                if friends.is_empty() {
                    rows.push(
                        StackPanel::new()
                            .spacing(8.0)
                            .horizontal_alignment(HorizontalAlignment::Center)
                            .margin(Thickness::new(0.0, 24.0, 0.0, 0.0))
                            .children((
                                Border::new()
                                    .horizontal_alignment(HorizontalAlignment::Center)
                                    .content(super::assets::contacts_empty_illustration(88.0)),
                                label(
                                    "Không tìm thấy bạn bè phù hợp.",
                                    13.0,
                                    palette.secondary(),
                                    FontWeight::NORMAL,
                                )
                                .horizontal_alignment(HorizontalAlignment::Center),
                            ))
                            .into(),
                    );
                } else {
                    let mut last_letter: Option<String> = None;
                    for (count, thread) in friends.into_iter().enumerate() {
                        if count >= 250 {
                            rows.push(
                                label(
                                    "Hiển thị tối đa 250 bạn bè — nhập tên để lọc thêm.",
                                    12.0,
                                    palette.secondary(),
                                    FontWeight::NORMAL,
                                )
                                .into(),
                            );
                            break;
                        }
                        let ch = thread
                            .name
                            .chars()
                            .next()
                            .map(|c| {
                                if c.is_alphabetic() {
                                    c.to_uppercase().to_string()
                                } else {
                                    "#".to_owned()
                                }
                            })
                            .unwrap_or_else(|| "#".to_owned());
                        if last_letter.as_deref() != Some(ch.as_str()) {
                            last_letter = Some(ch.clone());
                            rows.push(
                                label(&ch, 13.0, Brush::Solid(palette.link), FontWeight::BOLD)
                                    .margin(Thickness::new(6.0, 6.0, 0.0, 0.0))
                                    .into(),
                            );
                        }
                        let key = Self::thread_avatar_key(thread);
                        let is_cloud = crate::chat::is_cloud_thread(thread, &self.user_uin);
                        let is_oa = crate::chat::is_oa_or_system_thread(thread);
                        let is_system_zalo = is_oa
                            && (thread.id == "0"
                                || thread.name.trim().eq_ignore_ascii_case("zalo")
                                || thread.name.trim().eq_ignore_ascii_case("zalo oa"));
                        rows.push(
                            Button::new()
                                .automation_name(&thread.name)
                                .style(ButtonStyle::Subtle)
                                .resource_overrides(zalo_subtle_resources(palette))
                                .horizontal_alignment(HorizontalAlignment::Stretch)
                                .horizontal_content_alignment(HorizontalAlignment::Stretch)
                                .padding(Thickness::new(10.0, 6.0, 10.0, 6.0))
                                .on_click(context.message(Message::SelectThread(thread.id.clone())))
                                .content(
                                    Grid::new()
                                        .columns([GridLength::Auto, GridLength::STAR])
                                        .column_spacing(10.0)
                                        .children((
                                            render_thread_avatar_view(
                                                key.as_deref().and_then(|k| self.images.get(k)),
                                                &thread.name,
                                                36.0,
                                                ThreadAvatarStyle {
                                                    is_cloud,
                                                    is_group: false,
                                                    is_system_zalo,
                                                    is_oa,
                                                },
                                                palette,
                                            ),
                                            label(
                                                &thread.name,
                                                14.0,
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
                        );
                    }
                }
            }
            ContactsSubtab::Groups => {
                let mut groups: Vec<_> = self
                    .threads
                    .iter()
                    .filter(|thread| {
                        thread.is_group
                            && !thread.presentation.hidden
                            && !self.settings.hidden_threads.contains(&thread.id)
                            && (query.is_empty() || thread.name.to_lowercase().contains(&query))
                    })
                    .collect();
                groups.sort_by_cached_key(|thread| thread.name.to_lowercase());
                if groups.is_empty() {
                    rows.push(
                        label(
                            "Không tìm thấy nhóm phù hợp.",
                            13.0,
                            palette.secondary(),
                            FontWeight::NORMAL,
                        )
                        .into(),
                    );
                } else {
                    for thread in groups.into_iter().take(200) {
                        let key = Self::thread_avatar_key(thread);
                        let member_info = thread
                            .presentation
                            .member_count
                            .map(|c| format!("{c} thành viên"))
                            .unwrap_or_else(|| "Nhóm".to_owned());
                        rows.push(
                            Button::new()
                                .automation_name(&thread.name)
                                .style(ButtonStyle::Subtle)
                                .resource_overrides(zalo_subtle_resources(palette))
                                .horizontal_alignment(HorizontalAlignment::Stretch)
                                .horizontal_content_alignment(HorizontalAlignment::Stretch)
                                .padding(Thickness::new(10.0, 6.0, 10.0, 6.0))
                                .on_click(context.message(Message::SelectThread(thread.id.clone())))
                                .content(
                                    Grid::new()
                                        .columns([GridLength::Auto, GridLength::STAR])
                                        .column_spacing(10.0)
                                        .children((
                                            render_thread_avatar_view(
                                                key.as_deref().and_then(|k| self.images.get(k)),
                                                &thread.name,
                                                36.0,
                                                ThreadAvatarStyle {
                                                    is_cloud: false,
                                                    is_group: true,
                                                    is_system_zalo: false,
                                                    is_oa: false,
                                                },
                                                palette,
                                            ),
                                            StackPanel::new()
                                                .grid_column(1)
                                                .vertical_alignment(VerticalAlignment::Center)
                                                .children((
                                                    label(
                                                        &thread.name,
                                                        14.0,
                                                        palette.primary(),
                                                        FontWeight::NORMAL,
                                                    )
                                                    .max_lines(1)
                                                    .text_trimming(TextTrimming::CharacterEllipsis),
                                                    label(
                                                        &member_info,
                                                        11.5,
                                                        palette.secondary(),
                                                        FontWeight::NORMAL,
                                                    ),
                                                )),
                                        )),
                                )
                                .into(),
                        );
                    }
                }
            }
            ContactsSubtab::FriendInvites => {
                let pending: Vec<_> = self
                    .threads
                    .iter()
                    .filter(|t| !t.is_group && t.presentation.is_friend == Some(false))
                    .take(50)
                    .collect();
                if pending.is_empty() && self.social.pending_requests.is_empty() {
                    rows.push(
                        Border::new()
                            .background(palette.header())
                            .border_brush(palette.border_subtle_brush())
                            .border_thickness(1.0)
                            .corner_radius(8.0)
                            .padding(Thickness::uniform(16.0))
                            .content(
                                label(
                                    "Chưa có lời mời kết bạn nào đang chờ xử lý. Bạn có thể tìm bằng số điện thoại phía trên.",
                                    13.0,
                                    palette.secondary(),
                                    FontWeight::NORMAL,
                                )
                                .text_wrapping(TextWrapping::Wrap),
                            )
                            .into(),
                    );
                } else {
                    for thread in pending {
                        rows.push(
                            Border::new()
                                .background(palette.header())
                                .border_brush(palette.border_subtle_brush())
                                .border_thickness(1.0)
                                .corner_radius(8.0)
                                .padding(Thickness::new(12.0, 8.0, 12.0, 8.0))
                                .content(
                                    Grid::new()
                                        .columns([GridLength::STAR, GridLength::Auto])
                                        .column_spacing(8.0)
                                        .children((
                                            label(
                                                &thread.name,
                                                13.5,
                                                palette.primary(),
                                                FontWeight::MEDIUM,
                                            )
                                            .vertical_alignment(VerticalAlignment::Center)
                                            .max_lines(1)
                                            .text_trimming(TextTrimming::CharacterEllipsis),
                                            zalo_neutral_button("Mở chat", palette)
                                                .grid_column(1)
                                                .on_click(
                                                    context.message(Message::SelectThread(
                                                        thread.id.clone(),
                                                    )),
                                                ),
                                        )),
                                )
                                .into(),
                        );
                    }
                }
            }
            ContactsSubtab::GroupInvites => {
                rows.push(
                    Border::new()
                        .background(palette.header())
                        .border_brush(palette.border_subtle_brush())
                        .border_thickness(1.0)
                        .corner_radius(8.0)
                        .padding(Thickness::uniform(16.0))
                        .content(
                            label(
                                "Chưa có lời mời vào nhóm đang chờ duyệt.",
                                13.0,
                                palette.secondary(),
                                FontWeight::NORMAL,
                            )
                            .text_wrapping(TextWrapping::Wrap),
                        )
                        .into(),
                );
            }
        }
        let col_width =
            crate::winui::workspace_content_column_width(self.main_pane_width(), 760.0);
        Grid::new()
            .rows([GridLength::Auto, GridLength::STAR])
            .children((
                header,
                Border::new()
                    .grid_row(1)
                    .content(super::views::workspace_scroll(rows, 12.0, col_width)),
            ))
            .into()
    }

    pub(super) fn render_timeline(
        &self,
        palette: &Palette,
        context: &mut ViewContext<Self>,
    ) -> View {
        let refresh_btn = zalo_icon_button(ZaloIcon::Sync, 16.0, palette.text_secondary, palette)
            .width(34.0)
            .height(34.0)
            .min_width(0.0)
            .min_height(0.0)
            .padding(Thickness::uniform(0.0))
            .is_enabled(!self.social.loading)
            .automation_name("Làm mới nhật ký")
            .on_click(context.message(Message::ReloadTimeline))
            .tooltip("Làm mới nhật ký");
        let header = workspace_header("Nhật ký", Some(refresh_btn), palette);
        let tab = self.social.timeline_tab;
        let tbtn = |t: TimelineSubtab, title: &str, ctx: &mut ViewContext<Self>| -> View {
            let active = tab == t;
            Border::new()
                .corner_radius(6.0)
                .background(if active {
                    palette.accent_tonal_bg
                } else {
                    palette.btn_neutral_bg
                })
                .content(
                    Button::new()
                        .style(ButtonStyle::Subtle)
                        .resource_overrides(zalo_subtle_resources(palette))
                        .padding(Thickness::new(10.0, 5.0, 10.0, 5.0))
                        .on_click(ctx.message(Message::TimelineSubtab(t)))
                        .content(label(
                            title,
                            12.5,
                            Brush::Solid(if active {
                                palette.accent_tonal_text
                            } else {
                                palette.text_primary
                            }),
                            if active {
                                FontWeight::SEMI_BOLD
                            } else {
                                FontWeight::MEDIUM
                            },
                        )),
                )
                .into()
        };
        let mut entries: Vec<View> = vec![StackPanel::new()
            .orientation(Orientation::Horizontal)
            .spacing(6.0)
            .children([
                tbtn(TimelineSubtab::Feed, "Bảng tin", context),
                tbtn(TimelineSubtab::Avatars, "Ảnh đại diện", context),
                tbtn(TimelineSubtab::Diagnostics, "Chẩn đoán giao thức", context),
            ])
            .into()];
        match tab {
            TimelineSubtab::Feed => {
                if let Some(Ok((profiles, _))) = &self.social.timeline {
                    if !profiles.is_empty() {
                        let mut chips: Vec<View> = vec![Border::new()
                            .corner_radius(12.0)
                            .background(if self.social.timeline_friend_filter.is_none() {
                                palette.accent_tonal_bg
                            } else {
                                palette.btn_neutral_bg
                            })
                            .content(
                                Button::new()
                                    .style(ButtonStyle::Subtle)
                                    .resource_overrides(zalo_subtle_resources(palette))
                                    .padding(Thickness::new(10.0, 4.0, 10.0, 4.0))
                                    .on_click(context.message(Message::TimelineFriendFilter(None)))
                                    .content(label(
                                        "Tất cả",
                                        12.0,
                                        Brush::Solid(if self.social.timeline_friend_filter.is_none() {
                                            palette.accent_tonal_text
                                        } else {
                                            palette.text_primary
                                        }),
                                        FontWeight::MEDIUM,
                                    )),
                            )
                            .into()];
                        for p in profiles.iter().take(12) {
                            let active = self.social.timeline_friend_filter.as_deref()
                                == Some(p.uid.as_str());
                            chips.push(
                                Border::new()
                                    .corner_radius(12.0)
                                    .background(if active {
                                        palette.accent_tonal_bg
                                    } else {
                                        palette.btn_neutral_bg
                                    })
                                    .content(
                                        Button::new()
                                            .style(ButtonStyle::Subtle)
                                            .resource_overrides(zalo_subtle_resources(palette))
                                            .padding(Thickness::new(10.0, 4.0, 10.0, 4.0))
                                            .on_click(context.message(Message::TimelineFriendFilter(
                                                Some(p.uid.clone()),
                                            )))
                                            .content(label(
                                                &p.display_name,
                                                12.0,
                                                Brush::Solid(if active {
                                                    palette.accent_tonal_text
                                                } else {
                                                    palette.text_primary
                                                }),
                                                FontWeight::MEDIUM,
                                            )),
                                    )
                                    .into(),
                            );
                        }
                        entries.push(
                            ScrollView::new()
                                .content_orientation(ScrollingContentOrientation::Horizontal)
                                .horizontal_scroll_bar_visibility(
                                    ScrollingScrollBarVisibility::Hidden,
                                )
                                .vertical_scroll_bar_visibility(
                                    ScrollingScrollBarVisibility::Hidden,
                                )
                                .content(
                                    StackPanel::new()
                                        .orientation(Orientation::Horizontal)
                                        .spacing(6.0)
                                        .children(chips),
                                )
                                .into(),
                        );
                    }
                }
                if self.social.loading {
                    entries.push(
                        ProgressBar::new()
                            .is_indeterminate(true)
                            .automation_name("Đang tải nhật ký")
                            .into(),
                    );
                }
                match &self.social.timeline {
                    Some(Ok((_, items))) if !items.is_empty() => {
                        let filtered = items.iter().filter(|item| {
                            self.social
                                .timeline_friend_filter
                                .as_deref()
                                .is_none_or(|f| item.author.uid == f)
                        });
                        entries.extend(
                            filtered
                                .take(40)
                                .map(|item| self.render_feed_item(item, palette, context)),
                        );
                    }
                    Some(Err(error)) => entries.push(
                        label(error, 13.0, palette.secondary(), FontWeight::NORMAL)
                            .text_wrapping(TextWrapping::Wrap)
                            .into(),
                    ),
                    _ if !self.social.loading => entries.push(
                        StackPanel::new()
                            .spacing(8.0)
                            .horizontal_alignment(HorizontalAlignment::Center)
                            .margin(Thickness::new(0.0, 24.0, 0.0, 0.0))
                            .children((
                                Border::new()
                                    .horizontal_alignment(HorizontalAlignment::Center)
                                    .content(super::assets::timeline_empty_illustration(88.0)),
                                label(
                                    "Chưa có bài viết để hiển thị.",
                                    13.0,
                                    palette.secondary(),
                                    FontWeight::NORMAL,
                                )
                                .horizontal_alignment(HorizontalAlignment::Center),
                            ))
                            .into(),
                    ),
                    _ => {}
                }
            }
            TimelineSubtab::Avatars => {
                if self.social.avatars_loading {
                    entries.push(
                        ProgressBar::new()
                            .is_indeterminate(true)
                            .automation_name("Đang tải ảnh đại diện")
                            .into(),
                    );
                }
                match &self.social.avatars {
                    Some(Ok(list)) if !list.is_empty() => {
                        let mut grid_rows: Vec<View> = Vec::new();
                        for chunk in list.iter().take(24).collect::<Vec<_>>().chunks(4) {
                            let cells: Vec<View> = chunk
                                .iter()
                                .enumerate()
                                .map(|(col, media)| {
                                    let img = preview_url(media).and_then(|u| {
                                        self.images.get(&crate::gui::thumb_cache_key(u))
                                    });
                                    let open_url = if is_web_url(&media.url) {
                                        media.url.clone()
                                    } else {
                                        media.thumbnail.clone()
                                    };
                                    let content: View = match img {
                                        Some(bytes) => Image::new()
                                            .source_data(bytes.clone())
                                            .height(120.0)
                                            .stretch(Stretch::UniformToFill)
                                            .into(),
                                        None => Border::new()
                                            .height(120.0)
                                            .background(palette.quote_bg)
                                            .content(assets::zalo_icon(
                                                ZaloIcon::Photo,
                                                palette.text_secondary,
                                                24.0,
                                            ))
                                            .into(),
                                    };
                                    Border::new()
                                        .grid_column(col as i32)
                                        .corner_radius(6.0)
                                        .content(
                                            Button::new()
                                                .style(ButtonStyle::Subtle)
                                                .resource_overrides(zalo_subtle_resources(palette))
                                                .padding(Thickness::uniform(0.0))
                                                .horizontal_alignment(HorizontalAlignment::Stretch)
                                                .on_click(context.message(
                                                    Message::OpenTimelineLightbox(
                                                        open_url,
                                                        "Ảnh đại diện".to_owned(),
                                                    ),
                                                ))
                                                .content(content),
                                        )
                                        .into()
                                })
                                .collect();
                            grid_rows.push(
                                Grid::new()
                                    .columns([GridLength::STAR; 4])
                                    .column_spacing(6.0)
                                    .children(cells)
                                    .into(),
                            );
                        }
                        entries.push(StackPanel::new().spacing(6.0).children(grid_rows).into());
                    }
                    Some(Err(err)) => {
                        entries.push(
                            label(err, 13.0, palette.secondary(), FontWeight::NORMAL)
                                .text_wrapping(TextWrapping::Wrap)
                                .into(),
                        );
                    }
                    _ if !self.social.avatars_loading => {
                        entries.push(
                            label(
                                "Chưa có ảnh đại diện Nhật ký nào.",
                                13.0,
                                palette.secondary(),
                                FontWeight::NORMAL,
                            )
                            .into(),
                        );
                    }
                    _ => {}
                }
            }
            TimelineSubtab::Diagnostics => {
                let feed_count = self
                    .social
                    .timeline
                    .as_ref()
                    .and_then(|r| r.as_ref().ok())
                    .map(|(_, items)| items.len())
                    .unwrap_or(0);
                let friend_count = self.social.friend_ids.len();
                entries.push(
                    Border::new()
                        .background(palette.header())
                        .border_brush(palette.border_brush())
                        .border_thickness(1.0)
                        .corner_radius(8.0)
                        .padding(Thickness::uniform(14.0))
                        .content(StackPanel::new().spacing(6.0).children((
                            label(
                                "Chẩn đoán giao thức Nhật ký",
                                14.0,
                                palette.primary(),
                                FontWeight::SEMI_BOLD,
                            ),
                            label(
                                &format!(
                                    "Kết nối worker: {}",
                                    if self.worker_disconnected {
                                        "Mất kết nối"
                                    } else {
                                        "Hoạt động"
                                    }
                                ),
                                12.5,
                                palette.secondary(),
                                FontWeight::NORMAL,
                            ),
                            label(
                                &format!("Số bạn bè đã đồng bộ: {friend_count}"),
                                12.5,
                                palette.secondary(),
                                FontWeight::NORMAL,
                            ),
                            label(
                                &format!("Số bài viết trong bộ nhớ đệm: {feed_count}"),
                                12.5,
                                palette.secondary(),
                                FontWeight::NORMAL,
                            ),
                            label(
                                &format!("Tổng hội thoại đã nạp: {}", self.threads.len()),
                                12.5,
                                palette.secondary(),
                                FontWeight::NORMAL,
                            ),
                        )))
                        .into(),
                );
            }
        }
        let col_width =
            crate::winui::workspace_content_column_width(self.main_pane_width(), 680.0);
        Grid::new()
            .rows([GridLength::Auto, GridLength::STAR])
            .children((
                header,
                Border::new()
                    .grid_row(1)
                    .content(super::views::workspace_scroll(entries, 12.0, col_width)),
            ))
            .into()
    }

    fn render_feed_item(
        &self,
        item: &FeedItem,
        palette: &Palette,
        context: &mut ViewContext<Self>,
    ) -> View {
        let avatar = crate::gui::avatar_cache_key(&item.author.avatar_url);
        let profile_btn: View = if crate::account_manager::is_safe_uin(&item.author.uid) {
            zalo_neutral_button("Xem hồ sơ", palette)
                .padding(Thickness::new(10.0, 4.0, 10.0, 4.0))
                .on_click(context.message(Message::OpenProfile(
                    item.author.uid.clone(),
                    item.author.display_name.clone(),
                )))
                .into()
        } else {
            Border::new().width(0.0).into()
        };
        let mut card = vec![Grid::new()
            .columns([GridLength::Auto, GridLength::STAR, GridLength::Auto])
            .column_spacing(10.0)
            .children((
                Border::new()
                    .vertical_alignment(VerticalAlignment::Center)
                    .content(self.render_avatar(
                        avatar.as_deref(),
                        &item.author.display_name,
                        38.0,
                        palette,
                    )),
                StackPanel::new()
                    .grid_column(1)
                    .vertical_alignment(VerticalAlignment::Center)
                    .children((
                        label(
                            &item.author.display_name,
                            14.5,
                            palette.primary(),
                            FontWeight::SEMI_BOLD,
                        )
                        .text_trimming(TextTrimming::CharacterEllipsis)
                        .max_lines(1),
                        label(
                            &item.date_str,
                            12.0,
                            palette.secondary(),
                            FontWeight::NORMAL,
                        ),
                    )),
                Border::new()
                    .grid_column(2)
                    .vertical_alignment(VerticalAlignment::Center)
                    .content(profile_btn),
            ))
            .into()];
        if !item.content.trim().is_empty() {
            card.push(
                label(&item.content, 14.0, palette.primary(), FontWeight::NORMAL)
                    .text_wrapping(TextWrapping::Wrap)
                    .is_text_selection_enabled(true)
                    .into(),
            );
        }
        card.extend(
            item.media_list
                .iter()
                .take(6)
                .map(|media| self.render_feed_media(media, 240.0, context)),
        );
        card.push(
            label(
                &format!(
                    "{} lượt thích · {} bình luận",
                    item.reaction.like_count, item.reaction.comment_count
                ),
                12.0,
                palette.secondary(),
                FontWeight::NORMAL,
            )
            .into(),
        );
        for comment in item.comments.iter().take(20) {
            card.push(
                label(
                    &format!("{}: {}", comment.author_name, comment.content),
                    13.0,
                    palette.primary(),
                    FontWeight::NORMAL,
                )
                .text_wrapping(TextWrapping::Wrap)
                .into(),
            );
        }
        Border::new()
            .horizontal_alignment(HorizontalAlignment::Stretch)
            .background(palette.header())
            .border_brush(palette.border_brush())
            .border_thickness(Thickness::uniform(1.0))
            .corner_radius(8.0)
            .padding(Thickness::uniform(14.0))
            .content(StackPanel::new().spacing(8.0).children(card))
            .into()
    }

    fn render_feed_media(
        &self,
        media: &FeedMedia,
        max_height: f64,
        context: &mut ViewContext<Self>,
    ) -> View {
        let image =
            preview_url(media).and_then(|url| self.images.get(&crate::gui::thumb_cache_key(url)));
        let description = if media.media_type == "video" {
            "Mở video"
        } else {
            "Mở ảnh"
        };
        let content: View = match image {
            Some(bytes) => Image::new()
                .source_data(bytes.clone())
                .max_height(max_height)
                .stretch(Stretch::Uniform)
                .into(),
            None => TextBlock::new().text(description).into(),
        };
        if crate::winui::normalize_clickable_web_url(&media.url).is_none() {
            return content;
        }
        let msg_view = if media.media_type == "video" {
            Message::OpenExternalUrl(media.url.clone())
        } else {
            let open_url = if is_web_url(&media.url) {
                media.url.clone()
            } else {
                media.thumbnail.clone()
            };
            Message::OpenTimelineLightbox(open_url, description.to_owned())
        };
        Border::new()
            .pointer_cursor(InputSystemCursorShape::Hand)
            .allow_focus_on_interaction(false)
            .content(
                Button::new()
                    .style(ButtonStyle::Subtle)
                    .resource_overrides(ResourceOverrides::new()
                        .set("ButtonBackground", Color::transparent())
                        .set("ButtonBackgroundPointerOver", Color::transparent())
                        .set("ButtonBackgroundPressed", Color::transparent())
                        .set("ButtonBorderBrush", Color::transparent())
                        .set("ButtonBorderBrushPointerOver", Color::transparent())
                        .set("ButtonBorderBrushPressed", Color::transparent())
                        .set("SubtleFillColorSecondary", Color::transparent())
                        .set("SubtleFillColorTertiary", Color::transparent()))
                    .padding(Thickness::uniform(0.0))
                    .min_width(0.0)
                    .min_height(0.0)
                    .horizontal_alignment(HorizontalAlignment::Left)
                    .horizontal_content_alignment(HorizontalAlignment::Left)
                    .content(content)
                    .automation_name(description)
                    .on_click(context.message(msg_view))
                    .tooltip(media.url.as_str()),
            )
            .into()
    }
}

fn preview_url(media: &crate::feed::FeedMedia) -> Option<&str> {
    if is_web_url(&media.thumbnail) {
        Some(&media.thumbnail)
    } else if media.media_type == "image" && is_web_url(&media.url) {
        Some(&media.url)
    } else {
        None
    }
}

fn is_web_url(url: &str) -> bool {
    url.starts_with("https://") || url.starts_with("http://")
}
