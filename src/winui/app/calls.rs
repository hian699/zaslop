use super::assets::{self, ZaloIcon};
use super::views::{label, zalo_neutral_button, zalo_primary_button};
use super::*;
use windows_reactor::ResourceOverrides;

pub(in crate::winui) struct Incoming {
    pub(super) caller_id: String,
    pub(super) caller_name: String,
    pub(super) is_video: bool,
    pub(super) is_group: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Phase {
    Incoming,
    Dialing,
    Connecting,
    Connected,
    Ending,
}

pub(super) struct Call {
    partner_id: String,
    name: String,
    is_video: bool,
    is_group: bool,
    phase: Phase,
    microphone: bool,
    camera: bool,
    started_at: Option<Instant>,
    expanded_stage: bool,
    speaker_view: bool,
    quick_reply_open: bool,
    frames: HashMap<String, EncodedImage>,
    invitations: Invitations,
}

#[derive(Default)]
struct Invitations {
    open: bool,
    loading: bool,
    query: String,
    members: Vec<crate::chat::SidebarMember>,
    requested: HashSet<String>,
}

impl Call {
    fn new(partner_id: String, name: String, is_video: bool, is_group: bool, phase: Phase) -> Self {
        Self {
            partner_id,
            name,
            is_video,
            is_group,
            phase,
            microphone: true,
            camera: is_video && phase != Phase::Incoming,
            started_at: None,
            expanded_stage: false,
            speaker_view: false,
            quick_reply_open: false,
            frames: HashMap::new(),
            invitations: Invitations::default(),
        }
    }
}

pub(super) fn is_frame_key(key: &str) -> bool {
    key == "call_local_video" || key.starts_with("call_remote_video")
}

impl WinUiApp {
    pub(super) fn can_call(&self, thread: &Thread) -> bool {
        !thread.id.is_empty()
            && thread.id != "0"
            && thread.presentation.is_oa != Some(true)
            && !crate::chat::is_cloud_thread(thread, &self.user_uin)
    }

    pub(super) fn start_call(&mut self, id: &str, is_video: bool) {
        if self.app_locked || self.call.is_some() || !self.is_logged_in {
            return;
        }
        let Some(thread) = self.threads.iter().find(|t| t.id == id && self.can_call(t)) else {
            return;
        };
        let name = thread.name.clone();
        let is_group = thread.is_group;
        if Self::send_worker(WorkerCmd::StartCall {
            partner_id: id.to_owned(),
            partner_name: name.clone(),
            partner_avatar: thread.avatar.clone(),
            is_video,
            is_group,
        }) {
            let mut call = Call::new(id.to_owned(), name, is_video, is_group, Phase::Dialing);
            call.camera = is_video && camera_available();
            self.stop_voice();
            self.call = Some(call);
        } else {
            self.set_banner(BannerKind::Error, "Không thể bắt đầu cuộc gọi.");
        }
    }

    pub(super) fn incoming_call(&mut self, incoming: Incoming) {
        if !self.is_logged_in || self.account_switch_in_flight {
            Self::send_worker(WorkerCmd::AnswerCall {
                accept: false,
                cam_start_off: true,
            });
            return;
        }
        if self.call.is_some() {
            return;
        }
        let caller = self.threads.iter().find(|t| t.id == incoming.caller_id);
        if !incoming.is_group {
            let friend = self.social.friend_ids.contains(&incoming.caller_id)
                || caller.is_some_and(|thread| thread.presentation.is_friend == Some(true));
            let contacted = caller.is_some_and(|thread| {
                !thread.messages.is_empty() || !thread.presentation.last_message_id.is_empty()
            });
            let allowed = match self.settings.allow_call_from.as_str() {
                "Chỉ bạn bè" => friend,
                "Bạn bè và người lạ từng liên hệ" => friend || contacted,
                _ => true,
            };
            if !allowed {
                Self::send_worker(WorkerCmd::AnswerCall {
                    accept: false,
                    cam_start_off: true,
                });
                return;
            }
        }
        let name = caller
            .map(|t| t.name.clone())
            .unwrap_or(incoming.caller_name);
        let title = if incoming.is_video {
            "Cuộc gọi video đến"
        } else {
            "Cuộc gọi đến"
        };
        let caller_avatar = if self.app_locked {
            None
        } else {
            caller
                .and_then(|t| t.avatar.as_deref())
                .and_then(crate::gui::avatar_cache_key)
                .and_then(|key| {
                    let path = crate::account_manager::ensure_media_cache_dir()
                        .join(format!("{key}.png"));
                    path.is_file().then_some(path)
                })
        };
        let body = if self.app_locked {
            "Mở khóa để xem cuộc gọi."
        } else {
            &name
        };
        self.shell.notify_toast(toast::ToastRequest {
            thread_id: None,
            is_group: incoming.is_group,
            title,
            subtitle: None,
            body,
            avatar_path: caller_avatar.as_deref(),
            hero_image_path: None,
            allow_reply: false,
        });
        self.call = Some(Call::new(
            incoming.caller_id,
            name,
            incoming.is_video,
            incoming.is_group,
            Phase::Incoming,
        ));
        crate::single_instance::request_show();
    }

    pub(super) fn call_is_connected(&self) -> bool {
        self.call
            .as_ref()
            .is_some_and(|c| c.phase == Phase::Connected)
    }

    pub(super) fn toggle_call_stage_expanded(&mut self) {
        if let Some(call) = &mut self.call {
            call.expanded_stage = !call.expanded_stage;
        }
    }

    pub(super) fn toggle_call_speaker_view(&mut self) {
        if let Some(call) = &mut self.call {
            call.speaker_view = !call.speaker_view;
        }
    }

    pub(super) fn toggle_call_quick_reply(&mut self) {
        if let Some(call) = &mut self.call {
            call.quick_reply_open = !call.quick_reply_open;
        }
    }

    pub(super) fn answer_call(&mut self, accept: bool) {
        self.answer_call_with_options(accept, true);
    }

    pub(super) fn answer_call_with_options(&mut self, accept: bool, cam_start_off: bool) {
        let Some(call) = self.call.as_mut().filter(|c| c.phase == Phase::Incoming) else {
            return;
        };
        if self.app_locked {
            return;
        }
        if Self::send_worker(WorkerCmd::AnswerCall {
            accept,
            cam_start_off,
        }) {
            if accept {
                call.phase = Phase::Connecting;
                call.camera = call.is_video && !cam_start_off;
                call.quick_reply_open = false;
                self.stop_voice();
            } else {
                self.call = None;
            }
        } else {
            self.set_banner(BannerKind::Error, "Không thể gửi phản hồi cuộc gọi.");
        }
    }

    pub(super) fn decline_call_with_message(&mut self, text: String) {
        let Some(call) = self.call.as_ref().filter(|c| c.phase == Phase::Incoming) else {
            return;
        };
        if self.app_locked {
            return;
        }
        let to_id = call.partner_id.clone();
        let is_group = call.is_group;
        let trimmed = text.trim().to_owned();
        if !trimmed.is_empty() {
            let _ = Self::send_worker(WorkerCmd::SendMessage {
                to_id,
                text: trimmed,
                is_group,
            });
        }
        self.answer_call_with_options(false, true);
    }

    pub(super) fn set_call_state(&mut self, state: &str) {
        if state == "free" {
            self.call = None;
            return;
        }
        let Some(call) = &mut self.call else { return };
        if matches!(call.phase, Phase::Incoming | Phase::Ending) {
            return;
        }
        call.phase = match state {
            "connected" | "incall" => {
                if call.started_at.is_none() {
                    call.started_at = Some(Instant::now());
                }
                if call.phase != Phase::Connected && call.is_video && !call.camera {
                    Self::send_worker(WorkerCmd::SetCallMediaState {
                        is_on_mic: call.microphone,
                        is_on_cam: false,
                    });
                }
                Phase::Connected
            }
            "calling" | "ringing" if call.phase == Phase::Dialing => Phase::Dialing,
            _ if call.phase == Phase::Connected => Phase::Connected,
            _ => Phase::Connecting,
        };
    }

    pub(super) fn call_rejected(&mut self, code: i64, reason: String) {
        if self.call.take().is_some() {
            let message = if self.app_locked {
                "Không thể kết nối cuộc gọi.".into()
            } else {
                format!("Không thể kết nối cuộc gọi ({code}): {reason}")
            };
            self.set_banner(BannerKind::Error, message);
        }
    }

    pub(super) fn end_call(&mut self) {
        let Some(call) = self.call.as_mut().filter(|c| c.phase != Phase::Ending) else {
            return;
        };
        if Self::send_worker(WorkerCmd::EndCall) {
            call.frames.clear();
            call.phase = Phase::Ending;
        } else {
            self.call = None;
            self.set_banner(
                BannerKind::Error,
                "Không thể gửi yêu cầu kết thúc cuộc gọi.",
            );
        }
    }

    pub(super) fn reset_call(&mut self) {
        if let Some(call) = self.call.take() {
            if call.phase == Phase::Incoming {
                Self::send_worker(WorkerCmd::AnswerCall {
                    accept: false,
                    cam_start_off: true,
                });
            } else if call.phase != Phase::Ending {
                Self::send_worker(WorkerCmd::EndCall);
            }
        }
    }

    pub(super) fn clear_call_frames(&mut self) {
        if let Some(call) = &mut self.call {
            call.frames.clear();
            call.invitations.open = false;
            call.invitations.query.clear();
        }
    }

    pub(super) fn toggle_call_invites(&mut self) {
        let Some(call) = self
            .call
            .as_mut()
            .filter(|call| !self.app_locked && call.is_group && call.phase == Phase::Connected)
        else {
            return;
        };
        let invitations = &mut call.invitations;
        invitations.open = !invitations.open;
        if !invitations.open || invitations.loading || !invitations.members.is_empty() {
            return;
        }
        if let Some(thread) = self
            .threads
            .iter()
            .find(|thread| thread.is_group && thread.id == call.partner_id)
        {
            invitations.members.clone_from(&thread.presentation.members);
        }
        invitations.loading = Self::send_worker(WorkerCmd::FetchGroupMembers {
            group_id: call.partner_id.clone(),
        });
    }

    pub(super) fn filter_call_invites(&mut self, query: String) {
        if let Some(call) = &mut self.call {
            if !self.app_locked && call.invitations.open {
                call.invitations.query = query;
            }
        }
    }

    pub(super) fn set_call_group_members(
        &mut self,
        id: &str,
        members: Vec<crate::chat::SidebarMember>,
    ) {
        if let Some(call) = self
            .call
            .as_mut()
            .filter(|call| call.partner_id == id && call.invitations.loading)
        {
            call.invitations.loading = false;
            if !members.is_empty() {
                call.invitations.members = members;
            }
        }
    }

    pub(super) fn invite_group_member(&mut self, id: String) {
        let Some(call) = self.call.as_mut().filter(|call| {
            !self.app_locked
                && call.is_group
                && call.phase == Phase::Connected
                && call.invitations.open
        }) else {
            return;
        };
        let invitations = &mut call.invitations;
        if id == self.user_uin
            || id == "0"
            || !crate::account_manager::is_safe_uin(&id)
            || invitations.requested.contains(&id)
            || !invitations.members.iter().any(|member| member.id == id)
        {
            return;
        }
        if Self::send_worker(WorkerCmd::InviteGroupCallMembers {
            user_ids: vec![id.clone()],
        }) {
            invitations.requested.insert(id);
        } else {
            self.set_banner(BannerKind::Error, "Không thể gửi yêu cầu mời vào cuộc gọi.");
        }
    }

    pub(super) fn toggle_call_media(&mut self, camera: bool) {
        if self.app_locked {
            return;
        }
        let Some(call) = self.call.as_mut().filter(|c| c.phase == Phase::Connected) else {
            return;
        };
        let (mic, cam) = if camera {
            if !call.is_video || (!call.camera && !camera_available()) {
                self.set_banner(
                    BannerKind::Warning,
                    "Chưa tìm thấy camera hoặc FFmpeg. Kiểm tra thiết bị rồi thử lại.",
                );
                return;
            }
            (call.microphone, !call.camera)
        } else {
            (!call.microphone, call.camera)
        };
        if Self::send_worker(WorkerCmd::SetCallMediaState {
            is_on_mic: mic,
            is_on_cam: cam,
        }) {
            call.microphone = mic;
            call.camera = cam;
            if !cam {
                call.frames.remove("call_local_video");
            }
        } else {
            self.set_banner(BannerKind::Error, "Không thể cập nhật thiết bị cuộc gọi.");
        }
    }

    pub(super) fn update_call_frames(&mut self, frames: HashMap<String, EncodedImage>) {
        if self.app_locked {
            return;
        }
        let Some(call) = self
            .call
            .as_mut()
            .filter(|c| c.is_video && c.phase == Phase::Connected)
        else {
            return;
        };
        for (key, image) in frames {
            if key == "call_local_video" && !call.camera {
                continue;
            }
            call.frames.insert(key, image);
        }
    }

    pub(super) fn render_call(
        &self,
        palette: &Palette,
        context: &mut ViewContext<Self>,
    ) -> Option<Border> {
        let call = self
            .call
            .as_ref()
            .filter(|_| !self.app_locked && !self.account_switch_in_flight)?;
        let kind = match (call.is_group, call.is_video) {
            (true, true) => "Cuộc gọi video nhóm",
            (true, false) => "Cuộc gọi thoại nhóm",
            (false, true) => "Cuộc gọi video",
            (false, false) => "Cuộc gọi thoại",
        };
        let state = match call.phase {
            Phase::Incoming => "Cuộc gọi đến".to_owned(),
            Phase::Dialing => "Đang đổ chuông…".to_owned(),
            Phase::Connecting => "Đang kết nối…".to_owned(),
            Phase::Connected => {
                if let Some(started) = call.started_at {
                    let secs = started.elapsed().as_secs();
                    format!("Đang gọi · {:02}:{:02}", secs / 60, secs % 60)
                } else {
                    "Đang gọi".to_owned()
                }
            }
            Phase::Ending => "Đang kết thúc…".to_owned(),
        };
        let call_circle = |icon: ZaloIcon,
                           icon_color: Color,
                           bg: Color,
                           hover_bg: Color,
                           tooltip_text: &str,
                           message: Message,
                           context: &mut ViewContext<Self>|
         -> View {
            Button::new()
                .style(ButtonStyle::Default)
                .width(36.0)
                .height(36.0)
                .min_width(0.0)
                .min_height(0.0)
                .padding(Thickness::uniform(0.0))
                .resource_overrides(
                    ResourceOverrides::new()
                        .set("ButtonBackground", bg)
                        .set("ButtonBackgroundPointerOver", hover_bg)
                        .set("ButtonBackgroundPressed", hover_bg)
                        .set("ButtonBorderBrush", Color::transparent())
                        .set("ButtonBorderBrushPointerOver", Color::transparent())
                        .set("ButtonBorderBrushPressed", Color::transparent())
                        .set("ControlCornerRadius", CornerRadius::uniform(18.0)),
                )
                .automation_name(tooltip_text)
                .on_click(context.message(message))
                .content(assets::zalo_icon(icon, icon_color, 17.0))
                .tooltip(tooltip_text)
        };
        let white = Color::rgb(255, 255, 255);
        let green = Color::rgb(55, 179, 97);
        let green_hover = Color::rgb(45, 156, 82);
        let red = Color::rgb(195, 24, 24);
        let red_hover = Color::rgb(154, 19, 19);
        let mut controls: Vec<View> = Vec::new();
        if call.phase == Phase::Incoming {
            controls.push(call_circle(
                ZaloIcon::CallEnd,
                white,
                red,
                red_hover,
                "Từ chối",
                Message::AnswerCall(false),
                context,
            ));
            controls.push(
                zalo_neutral_button("Nhắn tin", palette)
                    .padding(Thickness::new(8.0, 4.0, 8.0, 4.0))
                    .on_click(context.message(Message::ToggleCallQuickReply))
                    .tooltip("Từ chối kèm tin nhắn nhanh"),
            );
            if call.is_video {
                controls.push(
                    zalo_neutral_button("Tắt cam", palette)
                        .padding(Thickness::new(8.0, 4.0, 8.0, 4.0))
                        .on_click(context.message(Message::AnswerCallWithOptions(true, true)))
                        .tooltip("Trả lời (Tắt cam)"),
                );
                controls.push(
                    zalo_primary_button("Video", palette)
                        .padding(Thickness::new(10.0, 4.0, 10.0, 4.0))
                        .on_click(context.message(Message::AnswerCallWithOptions(true, false)))
                        .tooltip("Trả lời (Video)"),
                );
            } else {
                controls.push(call_circle(
                    ZaloIcon::CallAnswer,
                    white,
                    green,
                    green_hover,
                    "Trả lời",
                    Message::AnswerCallWithOptions(true, true),
                    context,
                ));
            }
        } else if call.phase != Phase::Ending {
            if call.phase == Phase::Connected {
                controls.push(
                    zalo_neutral_button("Mở rộng", palette)
                        .padding(Thickness::new(8.0, 4.0, 8.0, 4.0))
                        .on_click(context.message(Message::ToggleCallStageExpanded))
                        .tooltip("Mở rộng sân khấu cuộc gọi"),
                );
                let (mic_icon, mic_bg, mic_hover, mic_fg, mic_tip) = if call.microphone {
                    (
                        ZaloIcon::MicFilled,
                        palette.btn_neutral_bg,
                        palette.btn_neutral_hover,
                        palette.text_primary,
                        "Tắt mic",
                    )
                } else {
                    (
                        ZaloIcon::MicOff,
                        palette.danger_tonal_bg,
                        palette.danger_tonal_hover,
                        palette.danger,
                        "Bật mic",
                    )
                };
                controls.push(call_circle(
                    mic_icon,
                    mic_fg,
                    mic_bg,
                    mic_hover,
                    mic_tip,
                    Message::ToggleMicrophone,
                    context,
                ));
                if call.is_video {
                    let (cam_icon, cam_bg, cam_hover, cam_fg, cam_tip) = if call.camera {
                        (
                            ZaloIcon::CamOn,
                            palette.btn_neutral_bg,
                            palette.btn_neutral_hover,
                            palette.text_primary,
                            "Tắt camera",
                        )
                    } else {
                        (
                            ZaloIcon::CamOff,
                            palette.danger_tonal_bg,
                            palette.danger_tonal_hover,
                            palette.danger,
                            "Bật camera",
                        )
                    };
                    controls.push(call_circle(
                        cam_icon,
                        cam_fg,
                        cam_bg,
                        cam_hover,
                        cam_tip,
                        Message::ToggleCamera,
                        context,
                    ));
                }
                if call.is_group {
                    let (inv_bg, inv_fg, inv_tip) = if call.invitations.open {
                        (
                            palette.accent_tonal_bg,
                            palette.accent_tonal_text,
                            "Đóng danh sách mời",
                        )
                    } else {
                        (
                            palette.btn_neutral_bg,
                            palette.text_primary,
                            "Mời thành viên",
                        )
                    };
                    controls.push(call_circle(
                        ZaloIcon::AddUser,
                        inv_fg,
                        inv_bg,
                        palette.btn_neutral_hover,
                        inv_tip,
                        Message::ShowCallInvites,
                        context,
                    ));
                }
            }
            controls.push(call_circle(
                ZaloIcon::CallEnd,
                white,
                red,
                red_hover,
                "Kết thúc cuộc gọi",
                Message::EndCall,
                context,
            ));
        }
        let caller_avatar_key = self
            .threads
            .iter()
            .find(|t| t.id == call.partner_id)
            .and_then(Self::thread_avatar_key);
        let mut frames: Vec<_> = call.frames.iter().collect();
        frames.sort_unstable_by_key(|(key, _)| *key);
        let frames: Vec<View> = frames
            .into_iter()
            .map(|(key, image)| {
                Border::new()
                    .corner_radius(8.0)
                    .background(Brush::Solid(Color::rgb(20, 20, 20)))
                    .content(
                        Image::new()
                            .source_data(image.clone())
                            .stretch(Stretch::Uniform)
                            .automation_name(if key == "call_local_video" {
                                "Camera của bạn"
                            } else {
                                "Camera người tham gia"
                            })
                            .height(136.0)
                            .max_width(216.0),
                    )
                    .into()
            })
            .collect();
        let mut sections: Vec<View> = vec![Grid::new()
            .columns([GridLength::Auto, GridLength::STAR, GridLength::Auto])
            .column_spacing(12.0)
            .children((
                Border::new()
                    .vertical_alignment(VerticalAlignment::Center)
                    .content(self.render_avatar(
                        caller_avatar_key.as_deref(),
                        &call.name,
                        38.0,
                        palette,
                    )),
                StackPanel::new()
                    .grid_column(1)
                    .spacing(2.0)
                    .vertical_alignment(VerticalAlignment::Center)
                    .children((
                        label(&call.name, 14.5, palette.primary(), FontWeight::SEMI_BOLD)
                            .text_trimming(TextTrimming::CharacterEllipsis)
                            .max_lines(1),
                        Grid::new()
                            .columns([GridLength::Auto, GridLength::STAR])
                            .column_spacing(5.0)
                            .children((
                                Border::new()
                                    .vertical_alignment(VerticalAlignment::Center)
                                    .content(assets::call_icon(
                                        call.is_video,
                                        call.phase == Phase::Incoming,
                                        false,
                                        15.0,
                                    )),
                                label(
                                    &format!("{kind} · {state}"),
                                    12.0,
                                    palette.secondary(),
                                    FontWeight::NORMAL,
                                )
                                .grid_column(1)
                                .text_trimming(TextTrimming::CharacterEllipsis)
                                .max_lines(1)
                                .vertical_alignment(VerticalAlignment::Center),
                            )),
                    )),
                StackPanel::new()
                    .grid_column(2)
                    .orientation(Orientation::Horizontal)
                    .spacing(8.0)
                    .vertical_alignment(VerticalAlignment::Center)
                    .children(controls),
            ))
            .into()];
        if !frames.is_empty() {
            sections.push(
                ScrollViewer::new()
                    .horizontal_scroll_bar_visibility(ScrollBarVisibility::Auto)
                    .vertical_scroll_bar_visibility(ScrollBarVisibility::Disabled)
                    .content(
                        StackPanel::new()
                            .orientation(Orientation::Horizontal)
                            .spacing(8.0)
                            .children(frames),
                    )
                    .into(),
            );
        }
        if call.phase == Phase::Incoming && call.quick_reply_open {
            let defaults = [
                "Mình đang bận, lát gọi lại nhé!",
                "Mình sẽ nhắn lại ngay.",
                "Hiện không tiện nghe máy.",
            ];
            let mut reply_btns: Vec<View> = Vec::new();
            if self.settings.quick_reply_items.is_empty() {
                for item in defaults {
                    reply_btns.push(
                        zalo_neutral_button(item, palette)
                            .padding(Thickness::new(10.0, 4.0, 10.0, 4.0))
                            .on_click(
                                context.message(Message::DeclineCallWithMessage(item.to_owned())),
                            )
                            .into(),
                    );
                }
            } else {
                for item in self.settings.quick_reply_items.iter().take(6) {
                    reply_btns.push(
                        zalo_neutral_button(item, palette)
                            .padding(Thickness::new(10.0, 4.0, 10.0, 4.0))
                            .on_click(
                                context.message(Message::DeclineCallWithMessage(item.clone())),
                            )
                            .into(),
                    );
                }
            }
            sections.push(
                ScrollView::new()
                    .content_orientation(ScrollingContentOrientation::Horizontal)
                    .horizontal_scroll_bar_visibility(ScrollingScrollBarVisibility::Auto)
                    .vertical_scroll_bar_visibility(ScrollingScrollBarVisibility::Hidden)
                    .content(
                        StackPanel::new()
                            .orientation(Orientation::Horizontal)
                            .spacing(6.0)
                            .children(reply_btns),
                    )
                    .into(),
            );
        }
        if call.phase == Phase::Connected && call.invitations.open {
            sections.push(self.render_call_invites(&call.invitations, palette, context));
        }
        Some(
            Border::new()
                .background(palette.header())
                .border_brush(palette.border_brush())
                .border_thickness(Thickness::new(0.0, 0.0, 0.0, 1.0))
                .padding(Thickness::new(16.0, 10.0, 16.0, 10.0))
                .content(StackPanel::new().spacing(8.0).children(sections)),
        )
    }

    pub(super) fn render_call_stage_overlay(
        &self,
        palette: &Palette,
        context: &mut ViewContext<Self>,
    ) -> Option<View> {
        let call = self
            .call
            .as_ref()
            .filter(|c| c.expanded_stage && !self.app_locked && !self.account_switch_in_flight)?;
        let elapsed_text = call
            .started_at
            .map(|st| {
                let s = st.elapsed().as_secs();
                format!("{:02}:{:02}", s / 60, s % 60)
            })
            .unwrap_or_else(|| "00:00".to_owned());
        let caller_avatar_key = self
            .threads
            .iter()
            .find(|t| t.id == call.partner_id)
            .and_then(Self::thread_avatar_key);
        let mut sorted_frames: Vec<_> = call.frames.iter().collect();
        sorted_frames.sort_unstable_by_key(|(k, _)| *k);
        let stage_body: View = if sorted_frames.is_empty() {
            StackPanel::new()
                .spacing(12.0)
                .horizontal_alignment(HorizontalAlignment::Center)
                .vertical_alignment(VerticalAlignment::Center)
                .children((
                    Border::new()
                        .horizontal_alignment(HorizontalAlignment::Center)
                        .content(self.render_avatar(
                            caller_avatar_key.as_deref(),
                            &call.name,
                            96.0,
                            palette,
                        )),
                    label(&call.name, 20.0, palette.primary(), FontWeight::SEMI_BOLD)
                        .horizontal_alignment(HorizontalAlignment::Center),
                    label(
                        &elapsed_text,
                        15.0,
                        palette.secondary(),
                        FontWeight::NORMAL,
                    )
                    .horizontal_alignment(HorizontalAlignment::Center),
                ))
                .into()
        } else if call.speaker_view {
            let main_img = sorted_frames
                .iter()
                .find(|(k, _)| k.as_str() != "call_local_video")
                .or_else(|| sorted_frames.first())
                .map(|(_, img)| (*img).clone());
            let thumbs: Vec<View> = sorted_frames
                .iter()
                .map(|(_, img)| {
                    Border::new()
                        .width(120.0)
                        .height(80.0)
                        .corner_radius(6.0)
                        .background(Brush::Solid(Color::rgb(20, 20, 20)))
                        .content(
                            Image::new()
                                .source_data((*img).clone())
                                .stretch(Stretch::Uniform),
                        )
                        .into()
                })
                .collect();
            Grid::new()
                .rows([GridLength::STAR, GridLength::Auto])
                .row_spacing(8.0)
                .children((
                    Border::new()
                        .corner_radius(8.0)
                        .background(Brush::Solid(Color::rgb(18, 18, 18)))
                        .content(match main_img {
                            Some(img) => View::from(
                                Image::new()
                                    .source_data(img)
                                    .stretch(Stretch::Uniform),
                            ),
                            None => Border::new().into(),
                        }),
                    ScrollView::new()
                        .grid_row(1)
                        .content_orientation(ScrollingContentOrientation::Horizontal)
                        .horizontal_scroll_bar_visibility(ScrollingScrollBarVisibility::Auto)
                        .vertical_scroll_bar_visibility(ScrollingScrollBarVisibility::Hidden)
                        .content(
                            StackPanel::new()
                                .orientation(Orientation::Horizontal)
                                .spacing(6.0)
                                .children(thumbs),
                        ),
                ))
                .into()
        } else {
            let mut rows: Vec<View> = Vec::new();
            for chunk in sorted_frames.chunks(2) {
                let cells: Vec<View> = chunk
                    .iter()
                    .enumerate()
                    .map(|(idx, (_, img))| {
                        Border::new()
                            .grid_column(idx as i32)
                            .corner_radius(8.0)
                            .background(Brush::Solid(Color::rgb(18, 18, 18)))
                            .min_height(180.0)
                            .content(
                                Image::new()
                                    .source_data((*img).clone())
                                    .stretch(Stretch::Uniform),
                            )
                            .into()
                    })
                    .collect();
                rows.push(
                    Grid::new()
                        .columns([GridLength::STAR, GridLength::STAR])
                        .column_spacing(8.0)
                        .children(cells)
                        .into(),
                );
            }
            ScrollView::new()
                .content_orientation(ScrollingContentOrientation::Vertical)
                .horizontal_scroll_bar_visibility(ScrollingScrollBarVisibility::Hidden)
                .content(StackPanel::new().spacing(8.0).children(rows))
                .into()
        };
        let header = Border::new()
            .grid_row(0)
            .padding(Thickness::new(16.0, 12.0, 16.0, 12.0))
            .border_brush(palette.border_subtle_brush())
            .border_thickness(Thickness::new(0.0, 0.0, 0.0, 1.0))
            .content(
                Grid::new()
                    .columns([GridLength::STAR, GridLength::Auto])
                    .column_spacing(10.0)
                    .children((
                        label(
                            &format!("{} · {}", call.name, elapsed_text),
                            15.5,
                            palette.primary(),
                            FontWeight::SEMI_BOLD,
                        )
                        .vertical_alignment(VerticalAlignment::Center)
                        .max_lines(1)
                        .text_trimming(TextTrimming::CharacterEllipsis),
                        StackPanel::new()
                            .grid_column(1)
                            .orientation(Orientation::Horizontal)
                            .spacing(6.0)
                            .children((
                                zalo_neutral_button(
                                    if call.speaker_view {
                                        "Lưới"
                                    } else {
                                        "Người nói"
                                    },
                                    palette,
                                )
                                .on_click(context.message(Message::ToggleCallSpeakerView)),
                                zalo_neutral_button("Thu nhỏ", palette)
                                    .on_click(context.message(Message::ToggleCallStageExpanded)),
                            )),
                    )),
            );
        let footer = Border::new()
            .grid_row(2)
            .padding(Thickness::new(16.0, 12.0, 16.0, 12.0))
            .border_brush(palette.border_subtle_brush())
            .border_thickness(Thickness::new(0.0, 1.0, 0.0, 0.0))
            .content(
                StackPanel::new()
                    .orientation(Orientation::Horizontal)
                    .horizontal_alignment(HorizontalAlignment::Center)
                    .spacing(10.0)
                    .children((
                        zalo_neutral_button(
                            if call.microphone {
                                "Tắt mic"
                            } else {
                                "Bật mic"
                            },
                            palette,
                        )
                        .on_click(context.message(Message::ToggleMicrophone)),
                        if call.is_video {
                            View::from(
                                zalo_neutral_button(
                                    if call.camera {
                                        "Tắt cam"
                                    } else {
                                        "Bật cam"
                                    },
                                    palette,
                                )
                                .on_click(context.message(Message::ToggleCamera)),
                            )
                        } else {
                            Border::new().width(0.0).into()
                        },
                        super::views::zalo_danger_button("Kết thúc", palette, false)
                            .on_click(context.message(Message::EndCall)),
                    )),
            );
        let modal_w = (self.window_width - 48.0).clamp(360.0, 920.0);
        let modal_h = (self.window_height - 64.0).clamp(280.0, 660.0);
        Some(
            Grid::new()
                .horizontal_alignment(HorizontalAlignment::Stretch)
                .vertical_alignment(VerticalAlignment::Stretch)
                .children((
                    Border::new()
                        .background(Brush::Solid(Color::argb(175, 0, 0, 0)))
                        .horizontal_alignment(HorizontalAlignment::Stretch)
                        .vertical_alignment(VerticalAlignment::Stretch),
                    Border::new()
                        .width(modal_w)
                        .height(modal_h)
                        .horizontal_alignment(HorizontalAlignment::Center)
                        .vertical_alignment(VerticalAlignment::Center)
                        .background(palette.window_bg)
                        .border_brush(palette.border_brush())
                        .border_thickness(1.0)
                        .corner_radius(10.0)
                        .content(
                            Grid::new()
                                .rows([GridLength::Auto, GridLength::STAR, GridLength::Auto])
                                .children((
                                    header,
                                    Border::new()
                                        .grid_row(1)
                                        .padding(Thickness::uniform(12.0))
                                        .content(stage_body),
                                    footer,
                                )),
                        ),
                ))
                .into(),
        )
    }

    fn render_call_invites(
        &self,
        invitations: &Invitations,
        palette: &Palette,
        context: &mut ViewContext<Self>,
    ) -> View {
        let query = invitations.query.trim().to_lowercase();
        let mut rows: Vec<View> = invitations
            .members
            .iter()
            .filter(|member| {
                member.id != self.user_uin
                    && member.id != "0"
                    && crate::account_manager::is_safe_uin(&member.id)
                    && (query.is_empty() || member.name.to_lowercase().contains(&query))
            })
            .map(|member| {
                let requested = invitations.requested.contains(&member.id);
                let name = if member.name.trim().is_empty() {
                    member.id.as_str()
                } else {
                    member.name.as_str()
                };
                Grid::new()
                    .columns([GridLength::STAR, GridLength::Auto])
                    .column_spacing(10.0)
                    .children((
                        super::views::label(name, 13.0, palette.primary(), FontWeight::NORMAL)
                            .vertical_alignment(VerticalAlignment::Center)
                            .text_trimming(TextTrimming::CharacterEllipsis)
                            .max_lines(1),
                        if requested {
                            zalo_neutral_button("Đã yêu cầu mời", palette)
                        } else {
                            zalo_primary_button("Mời", palette)
                        }
                        .grid_column(1)
                        .vertical_alignment(VerticalAlignment::Center)
                        .automation_name(format!("Mời {name}"))
                        .is_enabled(!requested)
                        .on_click(
                            context.message(Message::InviteGroupMember(member.id.clone())),
                        ),
                    ))
                    .into()
            })
            .collect();
        if rows.is_empty() {
            rows.push(
                super::views::label(
                    if invitations.loading {
                        "Đang tải thành viên…"
                    } else {
                        "Không tìm thấy thành viên để mời."
                    },
                    13.0,
                    palette.secondary(),
                    FontWeight::NORMAL,
                )
                .into(),
            );
        }
        StackPanel::new()
            .spacing(6.0)
            .children((
                TextBox::new()
                    .placeholder_text("Tìm tên thành viên")
                    .automation_name("Tìm thành viên để mời")
                    .text(&invitations.query)
                    .on_text_changed(
                        context.callback(|query: Rc<str>| {
                            Message::FilterCallInvites(query.to_string())
                        }),
                    ),
                ScrollViewer::new()
                    .max_height(112.0)
                    .vertical_scroll_bar_visibility(ScrollBarVisibility::Auto)
                    .horizontal_scroll_bar_visibility(ScrollBarVisibility::Disabled)
                    .content(StackPanel::new().spacing(4.0).children(rows)),
            ))
            .into()
    }
}

fn camera_available() -> bool {
    crate::media::is_ffmpeg_available()
        && !crate::media::list_media_devices_nonblocking(false)
            .1
            .is_empty()
}
