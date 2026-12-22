use super::assets::{self, ZaloIcon};
use super::popup_menu::PopupEntry;
use super::*;
use crate::gui::winui_bridge as bridge;
use std::cell::RefCell;

const TITLEBAR_HEIGHT: f64 = 32.0;
const BOTTOM_BAR_HEIGHT: f64 = 60.0;
const TOOLBAR_BUTTON_SIZE: f64 = 40.0;
const TOOLBAR_ICON_SIZE: f64 = 22.0;
const FLOATING_NAV_BUTTON_SIZE: f64 = 44.0;
const FLOATING_NAV_ICON_SIZE: f64 = 22.0;
const REACTION_PICKER_BTN_SIZE: f64 = 34.0;
const REACTION_PICKER_GAP: f64 = 4.0;
const DEFAULT_REACTION: (&str, &str) = ("👍", "like");
const SIDEBAR_WIDTH: f64 = 136.0;
const DEFAULT_SIZE: (f64, f64) = (1120.0, 760.0);
const MIN_SIZE: (f64, f64) = (640.0, 440.0);
const THUMB_WINDOW_RADIUS: usize = 40;
const THUMB_SIZE: f64 = 96.0;
const MAX_FORWARD_TARGETS: usize = 30;
const FALLBACK_TITLE: &str = "Ảnh và video";

const BG_CANVAS: Color = Color::rgb(18, 18, 18);
const BG_CHROME: Color = Color::rgb(35, 35, 38);
const BG_SIDEBAR: Color = Color::rgb(26, 27, 30);
const BORDER_SUBTLE: Color = Color::argb(28, 255, 255, 255);
const WHITE: Color = Color::rgb(244, 246, 250);
const MUTED: Color = Color::rgb(156, 163, 175);

#[derive(Clone, PartialEq, Eq)]
pub(in crate::winui) enum Action {
    Step(isize),
    Select(usize),
    Copy,
    Save,
    Forward(String),
    React(&'static str),
    PinToggle,
    StarToggle,
    OpenDownloadFolder,
    ShowDetails,
    Print,
    Lock,
}

struct Item {
    id: String,
    thumbnail: Option<String>,
    video: bool,
}

#[derive(Clone, PartialEq)]
struct Thumbnail {
    index: usize,
    date_label: String,
    caption: Option<String>,
    image: Option<EncodedImage>,
    video: bool,
}

#[derive(Clone, PartialEq)]
struct Frame {
    thread_title: String,
    item_id: String,
    index: usize,
    count: usize,
    sender_name: String,
    sender_avatar: Option<EncodedImage>,
    time_label: String,
    caption: Option<String>,
    photo: Option<media::PhotoFrame>,
    video: Option<video::VideoFrame>,
    thumbnails: Vec<Thumbnail>,
    can_save: bool,
    is_pinned: bool,
    is_starred: bool,
    can_react: bool,
    reaction_counts: Vec<(String, u64)>,
    reaction_total: u64,
    reaction_tooltip: Option<String>,
    own_reaction_code: Option<&'static str>,
    own_reaction_key: Option<&'static str>,
    can_clear_reaction: bool,
    animations_enabled: bool,
    animation_speed: f64,
    forward_targets: Vec<(String, String)>,
    banner: Option<(BannerKind, String)>,
}

struct Link {
    token: Arc<()>,
    parent: LocalSender<Message>,
    activity: Rc<Cell<Instant>>,
    child: RefCell<Option<LocalSender<WindowMessage>>>,
    frame: RefCell<Option<Frame>>,
}

#[derive(Clone)]
struct Input(Rc<Link>);

impl PartialEq for Input {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

pub(super) struct Session {
    link: Rc<Link>,
    thread_id: String,
    items: Vec<Item>,
    index: usize,
}

impl Drop for Session {
    fn drop(&mut self) {
        self.link.frame.borrow_mut().take();
        if let Some(sender) = self.link.child.borrow_mut().take() {
            let _ = sender.send(WindowMessage::Refresh);
        }
    }
}

impl Session {
    fn thumbnail_range(&self) -> std::ops::Range<usize> {
        let max_visible = THUMB_WINDOW_RADIUS * 2 + 1;
        let len = self.items.len().min(max_visible);
        let start = self
            .index
            .saturating_sub(THUMB_WINDOW_RADIUS)
            .min(self.items.len().saturating_sub(len));
        start..start + len
    }

    pub(super) fn matches(&self, token: &Arc<()>) -> bool {
        Arc::ptr_eq(&self.link.token, token)
    }
}

fn is_recalled(msg: &ChatMessage) -> bool {
    crate::winui::recalled_message_label(msg.kind, &msg.text).is_some()
}

fn collect_media_items(thread: &Thread) -> Vec<Item> {
    thread
        .messages
        .iter()
        .filter_map(|msg| {
            if msg.id.is_empty() || is_recalled(msg) {
                return None;
            }
            let is_video = video::playback_url(msg).is_some();
            let thumbnail = if is_video {
                bridge::video_thumb_url(msg)
            } else {
                Some(bridge::photo_url(msg)?)
            };
            Some(Item {
                id: msg.id.clone(),
                thumbnail,
                video: is_video,
            })
        })
        .collect()
}

fn item_caption(msg: &ChatMessage, is_video: bool) -> Option<String> {
    if is_video {
        bridge::video_caption(msg)
    } else {
        bridge::photo_caption(msg)
    }
    .map(|text| text.trim().to_owned())
    .filter(|text| !text.is_empty())
}

fn rotate_encoded_png(
    bytes: &[u8],
    quarter_turns: u8,
) -> Option<(EncodedImage, (u32, u32))> {
    let decoded = image::load_from_memory(bytes).ok()?;
    let rotated = match quarter_turns % 4 {
        1 => decoded.rotate90(),
        2 => decoded.rotate180(),
        3 => decoded.rotate270(),
        _ => decoded,
    };
    let dims = (rotated.width(), rotated.height());
    let mut cursor = std::io::Cursor::new(Vec::new());
    rotated.write_to(&mut cursor, image::ImageFormat::Png).ok()?;
    Some((EncodedImage::new(cursor.into_inner()), dims))
}

impl WinUiApp {
    pub(super) fn open_media_window(&mut self, id: &str, context: &ComponentContext<Self>) {
        if self.app_locked || !self.is_logged_in || self.account_switch_in_flight {
            return;
        }
        let found_thread = self
            .selected_thread()
            .filter(|thread| {
                thread
                    .messages
                    .iter()
                    .any(|msg| msg.id == id && !is_recalled(msg))
            })
            .or_else(|| {
                self.threads.iter().find(|thread| {
                    thread
                        .messages
                        .iter()
                        .any(|msg| msg.id == id && !is_recalled(msg))
                })
            });
        let Some(thread) = found_thread else {
            self.set_banner(BannerKind::Error, "Không tìm thấy ảnh hoặc video để mở.");
            return;
        };
        let thread_id = thread.id.clone();
        let thread_title = self.thread_display_name(thread).to_owned();
        let items = collect_media_items(thread);
        let Some(index) = items.iter().position(|item| item.id == id) else {
            self.set_banner(BannerKind::Error, "Không tìm thấy ảnh hoặc video để mở.");
            return;
        };
        if let Some(session) = self.media.window.as_mut() {
            session.thread_id = thread_id;
            session.items = items;
            self.select_media_item(index);
            self.sync_media_window();
            if let Some(sender) = self
                .media
                .window
                .as_ref()
                .and_then(|session| session.link.child.borrow().clone())
            {
                let _ = sender.send(WindowMessage::Activate);
            }
            return;
        }
        let link = Rc::new(Link {
            token: Arc::new(()),
            parent: context.sender(),
            activity: Rc::clone(&self.last_activity),
            child: RefCell::new(None),
            frame: RefCell::new(None),
        });
        self.media.window = Some(Session {
            link: Rc::clone(&link),
            thread_id,
            items,
            index,
        });
        self.select_media_item(index);
        self.sync_media_window();
        if !context.open_window_with_policy::<MediaWindow>(
            Input(link),
            WindowPolicy::new()
                .title(if thread_title.trim().is_empty() {
                    FALLBACK_TITLE
                } else {
                    thread_title.as_str()
                })
                .theme(WindowTheme::Dark)
                .client_size(DEFAULT_SIZE.0, DEFAULT_SIZE.1)
                .minimum_client_size(MIN_SIZE.0, MIN_SIZE.1),
        ) {
            self.close_media_window();
            self.set_banner(BannerKind::Error, "Không thể mở cửa sổ xem ảnh và video.");
        }
    }

    pub(super) fn close_media_window(&mut self) {
        self.media.window = None;
    }

    pub(super) fn retry_media_window_photo_fallback(&mut self) {
        let target = self.media.window.as_ref().and_then(|session| {
            let item = session.items.get(session.index)?;
            (!item.video).then(|| (session.thread_id.clone(), item.id.clone()))
        });
        let Some((thread_id, item_id)) = target else {
            return;
        };
        let msg = self
            .threads
            .iter()
            .find(|thread| thread.id == thread_id)
            .and_then(|thread| thread.messages.iter().find(|msg| msg.id == item_id))
            .cloned();
        if let Some(msg) = msg {
            self.request_photo_for_message(&msg);
        }
    }

    fn select_media_item(&mut self, index: usize) {
        let (thread_id, active_msg_id, is_video, thumb_urls) = {
            let Some(session) = self
                .media
                .window
                .as_mut()
                .filter(|session| index < session.items.len())
            else {
                return;
            };
            session.index = index;
            let item = &session.items[index];
            let thumb_urls: Vec<String> = session.items[session.thumbnail_range()]
                .iter()
                .filter_map(|item| item.thumbnail.clone())
                .collect();
            (
                session.thread_id.clone(),
                item.id.clone(),
                item.video,
                thumb_urls,
            )
        };
        let (photo_msg, avatar_req) = {
            let Some(thread) = self.threads.iter().find(|thread| thread.id == thread_id) else {
                return;
            };
            let Some(msg) = thread.messages.iter().find(|msg| msg.id == active_msg_id) else {
                return;
            };
            let photo_msg = (!is_video).then(|| msg.clone());
            let avatar_url = if msg.is_outgoing {
                self.user_avatar.clone()
            } else if thread.is_group {
                self.resolve_member_display_name(thread, msg).1
            } else {
                thread.avatar.clone()
            };
            let avatar_req = avatar_url.and_then(|url| {
                let key = crate::gui::avatar_cache_key(&url)?;
                Some((key, url))
            });
            (photo_msg, avatar_req)
        };
        if let Some(msg) = photo_msg {
            self.request_photo_for_message(&msg);
        }
        if let Some((key, url)) = avatar_req {
            if !self.images.contains_key(&key) && !self.failed_images.contains(&key) {
                self.request_image(key, url);
            }
        }
        for url in thumb_urls {
            let key = crate::gui::thumb_cache_key(&url);
            if !self.images.contains_key(&key) && !self.failed_images.contains(&key) {
                self.request_image(key, url);
            }
        }
    }

    pub(super) fn media_window_action(
        &mut self,
        token: &Arc<()>,
        action: Action,
        context: &ComponentContext<Self>,
    ) {
        if self.app_locked
            || !self.is_current_account(&self.user_uin, self.active_account_epoch)
            || self.account_switch_in_flight
        {
            return;
        }
        let (thread_id, item_id, current_index) = {
            let Some(session) = self.media.window.as_ref().filter(|s| s.matches(token)) else {
                return;
            };
            let Some(item) = session.items.get(session.index) else {
                return;
            };
            (session.thread_id.clone(), item.id.clone(), session.index)
        };
        match action {
            Action::Step(offset) => {
                if let Some(index) = current_index.checked_add_signed(offset) {
                    self.select_media_item(index);
                }
            }
            Action::Select(index) => {
                if index != current_index {
                    self.select_media_item(index);
                }
            }
            Action::Copy => self.copy_thread_photo(&thread_id, &item_id, context),
            Action::Save => self.save_thread_media(&thread_id, &item_id),
            Action::Forward(destination) => {
                let Some(msg) = self
                    .threads
                    .iter()
                    .find(|thread| thread.id == thread_id)
                    .and_then(|thread| thread.messages.iter().find(|msg| msg.id == item_id))
                    .cloned()
                else {
                    return;
                };
                let Some(target) = self.threads.iter().find(|thread| {
                    thread.id == destination
                        && !thread.presentation.hidden
                        && thread.presentation.is_oa != Some(true)
                        && !self.settings.hidden_threads.contains(&thread.id)
                }) else {
                    return;
                };
                if !Self::send_worker(WorkerCmd::Forward {
                    target_id: target.id.clone(),
                    target_is_group: target.is_group,
                    target_name: target.name.clone(),
                    msg,
                }) {
                    self.set_banner(
                        BannerKind::Error,
                        "Không thể gửi yêu cầu chuyển tiếp tin nhắn.",
                    );
                }
            }
            Action::React(code) => {
                let Some((is_group, msg_clone)) = self
                    .threads
                    .iter()
                    .find(|thread| thread.id == thread_id)
                    .and_then(|thread| {
                        let msg = thread.messages.iter().find(|msg| msg.id == item_id)?;
                        Some((thread.is_group, msg.clone()))
                    })
                else {
                    return;
                };
                if !message_actions::can_react(&msg_clone) {
                    return;
                }
                let is_clear = crate::chat::is_clear_reaction(code);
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
                    epoch: self.active_account_epoch,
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
                }
            }
            Action::PinToggle => {
                let Some((is_group, msg)) = self
                    .threads
                    .iter()
                    .find(|thread| thread.id == thread_id)
                    .and_then(|thread| {
                        let msg = thread.messages.iter().find(|msg| msg.id == item_id)?;
                        Some((thread.is_group, msg.clone()))
                    })
                else {
                    return;
                };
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
                    self.set_banner(
                        BannerKind::Info,
                        if pin {
                            "Đang ghim tin nhắn..."
                        } else {
                            "Đang bỏ ghim tin nhắn..."
                        },
                    );
                } else {
                    self.set_banner(BannerKind::Error, "Không thể gửi yêu cầu ghim tin nhắn.");
                }
            }
            Action::StarToggle => {
                let mut next_starred = None;
                if let Some(thread) = self
                    .threads
                    .iter_mut()
                    .find(|thread| thread.id == thread_id)
                {
                    if let Some(msg) = thread.messages.iter_mut().find(|msg| msg.id == item_id) {
                        msg.is_starred = !msg.is_starred;
                        next_starred = Some(msg.is_starred);
                    }
                }
                let Some(starred) = next_starred else {
                    return;
                };
                let db = crate::store::db_path_for_account(&self.user_uin);
                if let Ok(mut store) = crate::store::MessageStore::open(&db) {
                    if starred {
                        let _ = store.save_message_item(&item_id, &thread_id, now_unix());
                    } else {
                        let _ = store.unsave_message_item(&item_id);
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
            Action::OpenDownloadFolder => self.open_download_folder(),
            Action::ShowDetails => {
                let Some(msg) = self
                    .threads
                    .iter()
                    .find(|thread| thread.id == thread_id)
                    .and_then(|thread| thread.messages.iter().find(|msg| msg.id == item_id))
                else {
                    return;
                };
                let sender = if msg.sender.trim().is_empty() {
                    if msg.is_outgoing {
                        "Bạn"
                    } else {
                        "Không rõ"
                    }
                } else {
                    msg.sender.trim()
                };
                let time = crate::winui::format_media_viewer_time(msg.ts, msg.time.trim());
                let time_text = if time.is_empty() {
                    "không rõ thời gian"
                } else {
                    time.as_str()
                };
                self.set_banner(
                    BannerKind::Info,
                    format!("Tin nhắn từ {sender} lúc {time_text} · Mã: {}", msg.id),
                );
            }
            Action::Lock => self.lock_now(),
            Action::Print => {
                if let Some(msg) = self
                    .threads
                    .iter()
                    .find(|thread| thread.id == thread_id)
                    .and_then(|thread| thread.messages.iter().find(|msg| msg.id == item_id))
                {
                    if let Some(url) = crate::gui::winui_bridge::photo_download_url(msg)
                        .or_else(|| crate::gui::winui_bridge::photo_url(msg))
                    {
                        let fallback_url = crate::gui::winui_bridge::photo_url(msg);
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
            }
        }
    }

    pub(super) fn sync_media_window(&mut self) {
        let Some((thread_id, active_id, prev_index)) = self.media.window.as_ref().map(|s| {
            let active_id = s
                .items
                .get(s.index)
                .map(|i| i.id.clone())
                .unwrap_or_default();
            (s.thread_id.clone(), active_id, s.index)
        }) else {
            return;
        };
        if self.app_locked
            || !self.is_logged_in
            || self.account_switch_in_flight
            || !self.is_current_account(&self.user_uin, self.active_account_epoch)
        {
            self.close_media_window();
            return;
        }
        let Some(refreshed_items) = self
            .threads
            .iter()
            .find(|thread| thread.id == thread_id)
            .map(collect_media_items)
        else {
            self.close_media_window();
            return;
        };
        if refreshed_items.is_empty() {
            self.close_media_window();
            return;
        }
        let next_index = refreshed_items
            .iter()
            .position(|item| item.id == active_id)
            .unwrap_or_else(|| prev_index.min(refreshed_items.len().saturating_sub(1)));
        let active_changed = refreshed_items[next_index].id != active_id;
        let thumb_range = if let Some(session) = self.media.window.as_mut() {
            session.items = refreshed_items;
            session.index = next_index;
            session.thumbnail_range()
        } else {
            return;
        };
        if active_changed {
            self.select_media_item(next_index);
        }
        let forward_targets: Vec<(String, String)> = self
            .forward_destinations()
            .into_iter()
            .take(MAX_FORWARD_TARGETS)
            .collect();
        let Some(thread) = self.threads.iter().find(|thread| thread.id == thread_id) else {
            self.close_media_window();
            return;
        };
        let Some(session) = self.media.window.as_ref() else {
            return;
        };
        let item = &session.items[session.index];
        let Some(msg) = thread
            .messages
            .iter()
            .find(|msg| msg.id == item.id && !is_recalled(msg))
        else {
            self.close_media_window();
            return;
        };
        let thread_title = self.thread_display_name(thread).to_owned();
        let (sender_name, sender_avatar) = if msg.is_outgoing {
            let name = if self.user_name.trim().is_empty() {
                "Bạn".to_owned()
            } else {
                self.user_name.trim().to_owned()
            };
            let avatar = self
                .user_avatar_key()
                .and_then(|key| self.images.get(&key))
                .cloned();
            (name, avatar)
        } else if thread.is_group {
            let (name, avatar_url) = self.resolve_member_display_name(thread, msg);
            let avatar = avatar_url
                .as_deref()
                .and_then(crate::gui::avatar_cache_key)
                .and_then(|key| self.images.get(&key))
                .cloned();
            let display = if name.trim().is_empty() {
                thread_title.clone()
            } else {
                name
            };
            (display, avatar)
        } else {
            let name = if msg.sender.trim().is_empty() {
                thread_title.clone()
            } else {
                msg.sender.trim().to_owned()
            };
            let avatar = WinUiApp::thread_avatar_key(thread)
                .and_then(|key| self.images.get(&key))
                .cloned();
            (name, avatar)
        };
        let photo = (!item.video).then(|| self.build_photo_frame(msg));
        let video = item
            .video
            .then(|| video::video_frame(&self.user_uin, msg))
            .flatten();
        if photo.is_none() && video.is_none() {
            self.close_media_window();
            return;
        }
        let reaction_counts: Vec<(String, u64)> = if !msg.reaction_summaries.is_empty() {
            msg.reaction_summaries
                .iter()
                .filter(|summary| summary.count > 0)
                .map(|summary| {
                    let emoji = if summary.emoji.trim().is_empty() {
                        "•"
                    } else {
                        summary.emoji.trim()
                    };
                    (emoji.to_owned(), summary.count)
                })
                .collect()
        } else {
            let mut grouped: Vec<(String, u64)> = Vec::new();
            for raw in &msg.reactions {
                let key = raw.trim();
                if key.is_empty() {
                    continue;
                }
                if let Some((_, count)) = grouped.iter_mut().find(|(emoji, _)| emoji == key) {
                    *count = count.saturating_add(1);
                } else {
                    grouped.push((key.to_owned(), 1));
                }
            }
            grouped
        };
        let reaction_total: u64 = reaction_counts.iter().map(|(_, count)| *count).sum();
        let reaction_tooltip =
            crate::winui::format_reaction_tooltip(&msg.reaction_summaries, &msg.reactions, |uid| {
                self.resolve_reactor_name(thread, uid)
            });
        let selected_own = self.selected_own_reaction(&thread_id, msg);
        let own_reaction_code = selected_own.map(|(code, _, _)| code);
        let own_reaction_key = selected_own.map(|(_, key, _)| key);
        let can_clear_reaction = self.can_clear_reaction(&thread_id, msg);
        let thumbnails: Vec<Thumbnail> = thumb_range
            .map(|idx| {
                let thumb_item = &session.items[idx];
                let thumb_msg = thread
                    .messages
                    .iter()
                    .find(|candidate| candidate.id == thumb_item.id);
                let date_label = thumb_msg
                    .map(|m| crate::winui::format_media_date_header(m.ts))
                    .unwrap_or_default();
                let caption = thumb_msg
                    .and_then(|m| item_caption(m, thumb_item.video))
                    .map(|text| truncate_chars(&text, 28));
                let image = thumb_item
                    .thumbnail
                    .as_deref()
                    .map(crate::gui::thumb_cache_key)
                    .and_then(|key| self.images.get(&key))
                    .cloned();
                Thumbnail {
                    index: idx,
                    date_label,
                    caption,
                    image,
                    video: thumb_item.video,
                }
            })
            .collect();
        let frame = Frame {
            thread_title,
            item_id: msg.id.clone(),
            index: session.index,
            count: session.items.len(),
            sender_name,
            sender_avatar,
            time_label: crate::winui::format_media_viewer_time(msg.ts, &msg.time),
            caption: item_caption(msg, item.video),
            photo,
            video,
            thumbnails,
            can_save: media::download_target(msg)
                .is_some_and(|(url, _)| !self.media.saving.contains(&url)),
            is_pinned: msg.is_pinned,
            is_starred: msg.is_starred,
            can_react: message_actions::can_react(msg),
            reaction_counts: reaction_counts.into_iter().take(3).collect(),
            reaction_total,
            reaction_tooltip,
            own_reaction_code,
            own_reaction_key,
            can_clear_reaction,
            animations_enabled: self.settings.animations_enabled,
            animation_speed: f64::from(self.settings.normalized_animation_speed()),
            forward_targets,
            banner: self.banner.as_ref().map(|b| (b.kind, b.text.clone())),
        };
        let mut current = session.link.frame.borrow_mut();
        if current.as_ref() != Some(&frame) {
            *current = Some(frame);
            if let Some(sender) = session.link.child.borrow().as_ref() {
                let _ = sender.send(WindowMessage::Refresh);
            }
        }
    }
}

#[derive(Clone)]
enum WindowMessage {
    Refresh,
    Activate,
    HwndReady(usize),
    Size(WindowSize),
    Close,
    WheelZoom {
        delta: i16,
        cursor_x: f64,
        cursor_y: f64,
    },
    SetZoom(f64),
    RotateRight,
    RotationReady {
        gen: u64,
        source_key: String,
        quarter_turns: u8,
        result: Option<(EncodedImage, (u32, u32))>,
    },
    ResetView,
    ToggleDoubleTapZoom,
    PointerDown {
        window_x: f64,
        window_y: f64,
    },
    PointerMove {
        window_x: f64,
        window_y: f64,
    },
    PointerUp,
    ToggleSidebar,
    ToggleCaption,
    SidebarMetrics(ScrollViewMetrics),
    SidebarScrolled {
        seq: u64,
        ok: bool,
    },
    SetReactionPickerOpen(bool),
    AdvanceReactionPicker(u64),
    QuickReact {
        code: &'static str,
        key: &'static str,
        origin_index: Option<usize>,
    },
    ClearReaction,
    AdvanceReactionBurst(u64),
    VideoStateChanged,
    VideoNeedLocalFallback {
        msg_id: String,
        url: String,
        target: PathBuf,
    },
    VideoLocalReady {
        msg_id: String,
        result: Result<PathBuf, String>,
    },
    VideoTogglePlay,
    VideoSeek(f64),
    VideoToggleMute,
    VideoOpenExternal,
}

#[derive(Clone, Copy)]
enum MediaBurstPhase {
    Mount,
    Launch,
    Fade,
}

struct MediaReactionBurst {
    emoji_key: &'static str,
    origin_index: Option<usize>,
    phase: MediaBurstPhase,
    speed: f64,
    has_clear: bool,
}

impl MediaReactionBurst {
    fn duration(&self, ms: u64) -> Duration {
        Duration::from_secs_f64(ms as f64 / (1_000.0 * self.speed))
    }

    fn render(&self) -> Canvas {
        let (x, y) = match self.origin_index {
            None => (-TOOLBAR_BUTTON_SIZE * 0.5, TOOLBAR_BUTTON_SIZE * 0.5),
            Some(index) => {
                let (left, top) = crate::winui::media_viewer_reaction_picker_offset(self.has_clear);
                (
                    left + 1.0
                        + 8.0
                        + REACTION_PICKER_BTN_SIZE * 0.5
                        + index as f64 * (REACTION_PICKER_BTN_SIZE + REACTION_PICKER_GAP),
                    top + 1.0 + 4.0 + REACTION_PICKER_BTN_SIZE * 0.5,
                )
            }
        };
        let spread = if x > -44.0 { -1.0 } else { 1.0 };
        let particles = [
            (26.0, 3.0, -32.0, 0.0, -15.0),
            (12.0, -20.0, -23.0, -6.0, -9.0),
            (13.0, 24.0, -20.0, 8.0, -8.0),
            (9.0, -34.0, -9.0, -8.0, 1.0),
            (8.0, 38.0, -6.0, 8.0, 2.0),
            (8.0, 16.0, -46.0, 5.0, -9.0),
            (7.0, -11.0, -43.0, -3.0, -11.0),
        ];
        let duration = match self.phase {
            MediaBurstPhase::Fade => self.duration(210),
            MediaBurstPhase::Mount | MediaBurstPhase::Launch => self.duration(150),
        };
        let children: Vec<View> = particles
            .into_iter()
            .filter_map(|(size, dx, dy, drift_x, drift_y)| {
                let icon = assets::reaction_emoji_by_key(self.emoji_key, size)?;
                let (tx, ty, scale, opacity) = match self.phase {
                    MediaBurstPhase::Mount => (0.0, 0.0, 0.55, 0.9),
                    MediaBurstPhase::Launch => (dx * spread, dy, 1.0, 1.0),
                    MediaBurstPhase::Fade => ((dx + drift_x) * spread, dy + drift_y, 0.66, 0.0),
                };
                Some(
                    Border::new()
                        .canvas_left(x - size * 0.5)
                        .canvas_top(y - size * 0.5)
                        .width(size)
                        .height(size)
                        .translation(tx, ty)
                        .scale(scale, scale)
                        .opacity(opacity)
                        .translation_transition(duration)
                        .scale_transition(duration)
                        .opacity_transition(duration)
                        .content(icon)
                        .into(),
                )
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

struct MediaWindow {
    link: Rc<Link>,
    hwnd: Rc<Cell<usize>>,
    size: WindowSize,
    active_item_id: String,
    zoom: f64,
    pan: (f64, f64),
    rotation: u8,
    rotation_gen: u64,
    rotated: Option<(String, u8, EncodedImage, (u32, u32))>,
    drag: Option<(f64, f64, f64, f64)>,
    sidebar_open: bool,
    caption_collapsed: bool,
    reaction_picker_open: bool,
    reaction_picker_revealed: usize,
    reaction_picker_anim_id: u64,
    reaction_picker_timer: Option<ComponentTimer>,
    reaction_burst: Option<MediaReactionBurst>,
    reaction_burst_id: u64,
    reaction_burst_timer: Option<ComponentTimer>,
    sidebar_scroll_ref: ElementRef<ScrollView>,
    _sidebar_observation: ElementObservation,
    sidebar_metrics: Option<ScrollViewMetrics>,
    sidebar_scroll_seq: u64,
    wheel_active: Rc<Cell<bool>>,
    canvas_bounds_dips: Rc<Cell<(f64, f64, f64, f64)>>,
    window_size_dips: Rc<Cell<(f64, f64)>>,
    video: Option<video::VideoViewer>,
    pending_scroll_to_active: bool,
}

impl Drop for MediaWindow {
    fn drop(&mut self) {
        shell::uninstall_media_window_shell(self.hwnd.get());
        self.link.child.borrow_mut().take();
        let _ = self
            .link
            .parent
            .send(Message::MediaWindowClosed(Arc::clone(&self.link.token)));
    }
}

impl MediaWindow {
    fn canvas_size(&self) -> (f64, f64) {
        let sidebar_w = if self.sidebar_open { SIDEBAR_WIDTH } else { 0.0 };
        let w = (self.size.width - sidebar_w).max(160.0);
        let h = (self.size.height - TITLEBAR_HEIGHT - BOTTOM_BAR_HEIGHT).max(120.0);
        (w, h)
    }

    fn current_photo_dims(&self, photo: &media::PhotoFrame) -> (Option<(u32, u32)>, u8) {
        if self.rotation != 0 {
            if let Some((_, _, _, dims)) = self
                .rotated
                .as_ref()
                .filter(|(key, turns, _, _)| key == &photo.source_key && *turns == self.rotation)
            {
                return (Some(*dims), 0);
            }
        }
        (photo.natural_size, 0)
    }

    fn sync_wheel_bounds(&self) {
        let is_photo = self
            .link
            .frame
            .borrow()
            .as_ref()
            .is_some_and(|frame| frame.photo.is_some());
        let (canvas_w, canvas_h) = self.canvas_size();
        let bounds = (0.0, TITLEBAR_HEIGHT, canvas_w, TITLEBAR_HEIGHT + canvas_h);
        let win_size = (self.size.width, self.size.height);
        self.wheel_active.set(is_photo);
        self.canvas_bounds_dips.set(bounds);
        self.window_size_dips.set(win_size);
        shell::sync_media_wheel_screen_bounds(self.hwnd.get(), is_photo, bounds, win_size);
    }

    fn reset_view_state(&mut self) {
        self.zoom = 100.0;
        self.pan = (0.0, 0.0);
        self.rotation = 0;
        self.rotation_gen = self.rotation_gen.wrapping_add(1);
        self.rotated = None;
        self.drag = None;
    }

    fn close_reaction_picker(&mut self) {
        self.reaction_picker_open = false;
        self.reaction_picker_revealed = 0;
        self.reaction_picker_anim_id = self.reaction_picker_anim_id.wrapping_add(1);
        self.reaction_picker_timer = None;
    }

    fn schedule_reaction_picker_step(&mut self, speed: f64, context: &ComponentContext<Self>) {
        let id = self.reaction_picker_anim_id;
        let delay =
            crate::winui::reaction_picker_stagger_delay(self.reaction_picker_revealed, speed);
        self.reaction_picker_timer =
            Some(context.set_timeout(delay, WindowMessage::AdvanceReactionPicker(id)));
    }

    fn clear_reaction_burst(&mut self) {
        self.reaction_burst = None;
        self.reaction_burst_timer = None;
    }

    fn ensure_rotation_task(&mut self, context: &ComponentContext<Self>) {
        if self.rotation == 0 {
            self.rotated = None;
            return;
        }
        let target = self.link.frame.borrow().as_ref().and_then(|frame| {
            let photo = frame.photo.as_ref()?;
            let image = photo.image.as_ref()?;
            let already = self
                .rotated
                .as_ref()
                .is_some_and(|(key, turns, _, _)| key == &photo.source_key && *turns == self.rotation);
            if already {
                return None;
            }
            Some((photo.source_key.clone(), image.clone(), self.rotation))
        });
        let Some((source_key, image, quarter_turns)) = target else {
            return;
        };
        self.rotation_gen = self.rotation_gen.wrapping_add(1);
        let gen = self.rotation_gen;
        let _task = context.spawn_background(move |_| {
            let result = rotate_encoded_png(image.as_bytes(), quarter_turns);
            WindowMessage::RotationReady {
                gen,
                source_key,
                quarter_turns,
                result,
            }
        });
    }

    fn scroll_sidebar_to_active(&mut self, context: &ComponentContext<Self>) {
        if !self.sidebar_open || !self.pending_scroll_to_active {
            return;
        }
        let Some(metrics) = self.sidebar_metrics else {
            return;
        };
        if metrics.viewport_height <= 1.0 || metrics.extent_height <= 1.0 {
            return;
        }
        let counts = self.link.frame.borrow().as_ref().and_then(|frame| {
            let mut headers_before = 0usize;
            let mut items_before = 0usize;
            let mut prev_date: Option<&str> = None;
            let total_items = frame.thumbnails.len();
            for thumb in &frame.thumbnails {
                if !thumb.date_label.is_empty() && prev_date != Some(thumb.date_label.as_str()) {
                    headers_before = headers_before.saturating_add(1);
                    prev_date = Some(thumb.date_label.as_str());
                }
                if thumb.index == frame.index {
                    return Some((headers_before, items_before, total_items));
                }
                items_before = items_before.saturating_add(1);
            }
            None
        });
        let Some((headers_before, items_before, total_items)) = counts else {
            return;
        };
        let target_y = crate::winui::compute_media_sidebar_scroll_offset(
            headers_before,
            items_before,
            total_items,
            THUMB_SIZE + 4.0,
            metrics.viewport_height,
            metrics.extent_height,
        );
        let max_offset = (metrics.extent_height - metrics.viewport_height).max(0.0);
        if max_offset <= 0.5 || (metrics.vertical_offset - target_y).abs() <= 2.0 {
            self.pending_scroll_to_active = false;
            return;
        }
        self.sidebar_scroll_seq = self.sidebar_scroll_seq.wrapping_add(1);
        let seq = self.sidebar_scroll_seq;
        let sender = context.sender();
        let _ = self
            .sidebar_scroll_ref
            .request_scroll_to(0.0, target_y, false, move |result| {
                let _ = sender.send(WindowMessage::SidebarScrolled {
                    seq,
                    ok: result.is_ok(),
                });
            });
    }

    fn sync_from_frame(&mut self, context: &ComponentContext<Self>) {
        let (next_item_id, video_frame) = {
            let frame = self.link.frame.borrow();
            let Some(frame) = frame.as_ref() else {
                return;
            };
            (frame.item_id.clone(), frame.video.clone())
        };
        if next_item_id != self.active_item_id {
            self.active_item_id = next_item_id;
            self.reset_view_state();
            self.close_reaction_picker();
            self.clear_reaction_burst();
            self.caption_collapsed = false;
            self.pending_scroll_to_active = true;
            self.sidebar_scroll_seq = self.sidebar_scroll_seq.wrapping_add(1);
        }
        if self.video.as_ref().map(video::VideoViewer::frame) != video_frame.as_ref() {
            let sender = context.sender();
            self.video = video_frame.map(|vf| {
                video::VideoViewer::new(vf, move |signal| match signal {
                    video::VideoUiSignal::None => {}
                    video::VideoUiSignal::Changed => {
                        let _ = sender.send(WindowMessage::VideoStateChanged);
                    }
                    video::VideoUiSignal::NeedLocalFallback {
                        msg_id,
                        url,
                        target,
                    } => {
                        let _ = sender.send(WindowMessage::VideoNeedLocalFallback {
                            msg_id,
                            url,
                            target,
                        });
                    }
                })
            });
        }
        if self.rotation != 0 {
            self.ensure_rotation_task(context);
        }
        self.sync_wheel_bounds();
        if self.pending_scroll_to_active {
            self.scroll_sidebar_to_active(context);
        }
    }

    fn parent_action(&self, action: Action) -> Callback<()> {
        let link = Rc::clone(&self.link);
        Callback::new(move |()| {
            let _ = link
                .parent
                .send(Message::MediaWindowAction(Arc::clone(&link.token), action.clone()));
        })
    }

    fn render_title_bar(&self, frame: &Frame) -> Border {
        let title = if frame.thread_title.trim().is_empty() {
            FALLBACK_TITLE
        } else {
            frame.thread_title.as_str()
        };
        Border::new()
            .grid_row(0)
            .height(TITLEBAR_HEIGHT)
            .background(Brush::Solid(BG_CHROME))
            .border_brush(Brush::Solid(BORDER_SUBTLE))
            .border_thickness(Thickness::new(0.0, 0.0, 0.0, 1.0))
            .content(Grid::new().children((
                TitleBar::new().height(TITLEBAR_HEIGHT),
                Border::new()
                    .is_hit_test_visible(false)
                    .padding(Thickness::new(144.0, 0.0, 144.0, 0.0))
                    .horizontal_alignment(HorizontalAlignment::Stretch)
                    .vertical_alignment(VerticalAlignment::Stretch)
                    .content(
                        TextBlock::new()
                            .text(title)
                            .font_size(13.5)
                            .font_weight(FontWeight::SEMI_BOLD)
                            .foreground(Brush::Solid(WHITE))
                            .horizontal_alignment(HorizontalAlignment::Center)
                            .vertical_alignment(VerticalAlignment::Center)
                            .text_trimming(TextTrimming::CharacterEllipsis)
                            .max_lines(1),
                    ),
            )))
    }

    fn render_thumbnail_sidebar(&self, frame: &Frame) -> Border {
        let mut active_date: Option<&str> = None;
        for thumb in &frame.thumbnails {
            if thumb.index == frame.index && !thumb.date_label.is_empty() {
                active_date = Some(thumb.date_label.as_str());
                break;
            }
        }
        let mut items: Vec<View> = Vec::new();
        let mut prev_date: Option<&str> = None;
        for thumb in &frame.thumbnails {
            if !thumb.date_label.is_empty() && prev_date != Some(thumb.date_label.as_str()) {
                let is_active_group = active_date == Some(thumb.date_label.as_str());
                items.push(
                    TextBlock::new()
                        .text(thumb.date_label.as_str())
                        .font_size(12.5)
                        .font_weight(if is_active_group {
                            FontWeight::SEMI_BOLD
                        } else {
                            FontWeight::NORMAL
                        })
                        .foreground(Brush::Solid(if is_active_group { WHITE } else { MUTED }))
                        .horizontal_alignment(HorizontalAlignment::Center)
                        .margin(Thickness::new(0.0, 10.0, 0.0, 4.0))
                        .into(),
                );
                prev_date = Some(thumb.date_label.as_str());
            }
            let selected = thumb.index == frame.index;
            let picture: View = thumb.image.clone().map_or_else(
                || {
                    Border::new()
                        .horizontal_alignment(HorizontalAlignment::Center)
                        .vertical_alignment(VerticalAlignment::Center)
                        .content(assets::zalo_icon(ZaloIcon::Photo, MUTED, 22.0))
                        .into()
                },
                |image| {
                    Image::new()
                        .source_data(image)
                        .width(THUMB_SIZE)
                        .height(THUMB_SIZE)
                        .stretch(Stretch::UniformToFill)
                        .is_hit_test_visible(false)
                        .into()
                },
            );
            let mut tile_layers: Vec<View> = vec![Border::new()
                .width(THUMB_SIZE)
                .height(THUMB_SIZE)
                .corner_radius(5.0)
                .background(Brush::Solid(Color::rgb(39, 42, 47)))
                .content(picture)
                .into()];
            if thumb.video {
                tile_layers.push(
                    Border::new()
                        .horizontal_alignment(HorizontalAlignment::Center)
                        .vertical_alignment(VerticalAlignment::Center)
                        .is_hit_test_visible(false)
                        .content(assets::zalo_icon(ZaloIcon::PlayCircle, WHITE, 26.0))
                        .into(),
                );
            }
            if let Some(cap) = thumb.caption.as_deref() {
                tile_layers.push(
                    Border::new()
                        .vertical_alignment(VerticalAlignment::Bottom)
                        .horizontal_alignment(HorizontalAlignment::Stretch)
                        .background(Brush::Solid(Color::argb(185, 16, 18, 22)))
                        .padding(Thickness::new(4.0, 2.0, 4.0, 2.0))
                        .is_hit_test_visible(false)
                        .content(
                            TextBlock::new()
                                .text(cap)
                                .font_size(11.0)
                                .foreground(Brush::Solid(WHITE))
                                .text_trimming(TextTrimming::CharacterEllipsis)
                                .max_lines(1),
                        )
                        .into(),
                );
            }
            let kind = if thumb.video { "Video" } else { "Ảnh" };
            let btn = Button::new()
                .style(ButtonStyle::Subtle)
                .resource_overrides(button_resources())
                .width(THUMB_SIZE + 4.0)
                .height(THUMB_SIZE + 4.0)
                .min_width(0.0)
                .min_height(0.0)
                .padding(Thickness::uniform(0.0))
                .horizontal_alignment(HorizontalAlignment::Center)
                .automation_name(format!(
                    "{kind} {}{}",
                    thumb.index + 1,
                    if selected { ", đang xem" } else { "" }
                ))
                .on_click(self.parent_action(Action::Select(thumb.index)))
                .content(
                    Border::new()
                        .width(THUMB_SIZE + 4.0)
                        .height(THUMB_SIZE + 4.0)
                        .padding(Thickness::uniform(1.0))
                        .corner_radius(6.0)
                        .border_thickness(2.0)
                        .border_brush(Brush::Solid(if selected {
                            WHITE
                        } else {
                            Color::transparent()
                        }))
                        .content(Grid::new().children(tile_layers)),
                );
            items.push(btn.into());
        }
        Border::new()
            .grid_column(1)
            .width(SIDEBAR_WIDTH)
            .background(Brush::Solid(BG_SIDEBAR))
            .border_brush(Brush::Solid(BORDER_SUBTLE))
            .border_thickness(Thickness::new(1.0, 0.0, 0.0, 0.0))
            .content(
                ScrollView::new()
                    .element_ref(&self.sidebar_scroll_ref)
                    .horizontal_scroll_bar_visibility(ScrollingScrollBarVisibility::Hidden)
                    .vertical_scroll_bar_visibility(ScrollingScrollBarVisibility::Auto)
                    .content(
                        Border::new()
                            .padding(Thickness::new(10.0, 6.0, 10.0, 14.0))
                            .horizontal_alignment(HorizontalAlignment::Stretch)
                            .content(
                                StackPanel::new()
                                    .spacing(6.0)
                                    .horizontal_alignment(HorizontalAlignment::Center)
                                    .children(items),
                            ),
                    ),
            )
    }

    fn render_canvas(&self, frame: &Frame, context: &mut ViewContext<Self>) -> Border {
        let (canvas_w, canvas_h) = self.canvas_size();
        let mut layers: Vec<View> = Vec::new();
        if let Some(photo) = frame.photo.as_ref() {
            let (display_img, dims, turns) = if self.rotation != 0 {
                if let Some((_, _, rot_img, rot_dims)) = self.rotated.as_ref().filter(
                    |(key, t, _, _)| key == &photo.source_key && *t == self.rotation,
                ) {
                    (Some(rot_img.clone()), Some(*rot_dims), 0u8)
                } else {
                    (photo.image.clone(), photo.natural_size, 0u8)
                }
            } else {
                (photo.image.clone(), photo.natural_size, 0u8)
            };
            if let Some(base_img) = display_img {
                let (layout_w, layout_h) = crate::winui::compute_media_viewer_layout_size(
                    dims, turns, canvas_w, canvas_h,
                );
                let (display_w, display_h) = crate::winui::compute_media_viewer_display_size(
                    dims,
                    turns,
                    canvas_w,
                    canvas_h,
                    self.zoom,
                );
                let render_scale = (display_w / layout_w.max(1.0)).clamp(0.02, 20.0);
                let pan = crate::winui::clamp_media_viewer_pan(
                    self.pan,
                    (canvas_w, canvas_h),
                    (display_w, display_h),
                );
                let can_pan = display_w > canvas_w + 1.0 || display_h > canvas_h + 1.0;
                let img = Image::new()
                    .source_data(base_img)
                    .automation_name("Ảnh trong trình xem")
                    .stretch(Stretch::Uniform)
                    .width(layout_w)
                    .height(layout_h)
                    .is_hit_test_visible(false);
                let scaled_img = Border::new()
                    .width(layout_w)
                    .height(layout_h)
                    .canvas_left((canvas_w - layout_w) * 0.5)
                    .canvas_top((canvas_h - layout_h) * 0.5)
                    .scale(render_scale, render_scale)
                    .translation(pan.0, pan.1)
                    .is_hit_test_visible(false)
                    .content(img);
                let canvas = Canvas::new()
                    .width(canvas_w)
                    .height(canvas_h)
                    .children((scaled_img,));
                let clipped = ScrollViewer::new()
                    .horizontal_scroll_bar_visibility(ScrollBarVisibility::Disabled)
                    .vertical_scroll_bar_visibility(ScrollBarVisibility::Disabled)
                    .horizontal_alignment(HorizontalAlignment::Stretch)
                    .vertical_alignment(VerticalAlignment::Stretch)
                    .content(canvas);
                let press_sender = context.sender();
                let move_sender = context.sender();
                let up_sender = context.sender();
                let cancel_sender = context.sender();
                let lost_sender = context.sender();
                let enter_hwnd = Rc::clone(&self.hwnd);
                let pointer_layer = Border::new()
                    .background(Brush::Solid(Color::transparent()))
                    .horizontal_alignment(HorizontalAlignment::Stretch)
                    .vertical_alignment(VerticalAlignment::Stretch)
                    .capture_pointer_on_press(true)
                    .pointer_cursor(if can_pan {
                        InputSystemCursorShape::SizeAll
                    } else {
                        InputSystemCursorShape::Arrow
                    })
                    .on_pointer_entered(RoutedCallback::new(move |_: PointerEventInfo| {
                        shell::ensure_media_window_wheel_ready(enter_hwnd.get());
                        false
                    }))
                    .on_pointer_pressed(RoutedCallback::new(move |info: PointerEventInfo| {
                        if info.is_left_button_pressed {
                            let _ = press_sender.send(WindowMessage::PointerDown {
                                window_x: info.window_x,
                                window_y: info.window_y,
                            });
                            return true;
                        }
                        false
                    }))
                    .on_pointer_moved(RoutedCallback::new(move |info: PointerEventInfo| {
                        if info.is_left_button_pressed {
                            let _ = move_sender.send(WindowMessage::PointerMove {
                                window_x: info.window_x,
                                window_y: info.window_y,
                            });
                            return true;
                        }
                        false
                    }))
                    .on_pointer_released(RoutedCallback::new(move |_: PointerEventInfo| {
                        let _ = up_sender.send(WindowMessage::PointerUp);
                        false
                    }))
                    .on_pointer_capture_lost(move || {
                        let _ = lost_sender.send(WindowMessage::PointerUp);
                    })
                    .on_pointer_canceled(move || {
                        let _ = cancel_sender.send(WindowMessage::PointerUp);
                    })
                    .on_double_tapped(context.message(WindowMessage::ToggleDoubleTapZoom));
                layers.push(clipped.into());
                layers.push(pointer_layer.into());
            } else if photo.loading {
                layers.push(
                    StackPanel::new()
                        .spacing(12.0)
                        .horizontal_alignment(HorizontalAlignment::Center)
                        .vertical_alignment(VerticalAlignment::Center)
                        .children((
                            ProgressRing::new()
                                .width(32.0)
                                .height(32.0)
                                .is_active(true),
                            TextBlock::new()
                                .text("Đang tải ảnh...")
                                .font_size(13.0)
                                .foreground(Brush::Solid(MUTED))
                                .horizontal_alignment(HorizontalAlignment::Center),
                        ))
                        .into(),
                );
            } else {
                layers.push(
                    StackPanel::new()
                        .spacing(10.0)
                        .horizontal_alignment(HorizontalAlignment::Center)
                        .vertical_alignment(VerticalAlignment::Center)
                        .children((
                            Border::new()
                                .horizontal_alignment(HorizontalAlignment::Center)
                                .content(assets::image_error_icon(56.0)),
                            TextBlock::new()
                                .text("Không thể tải ảnh này.")
                                .font_size(13.5)
                                .foreground(Brush::Solid(MUTED))
                                .horizontal_alignment(HorizontalAlignment::Center),
                        ))
                        .into(),
                );
            }

            if (self.zoom - 100.0).abs() > 0.5 || self.rotation != 0 {
                let mut badge_text = format!("{:.0}%", self.zoom);
                if self.rotation != 0 {
                    badge_text.push_str(&format!(" · {}°", u16::from(self.rotation) * 90));
                }
                layers.push(
                    Button::new()
                        .style(ButtonStyle::Subtle)
                        .resource_overrides(pill_button_resources())
                        .horizontal_alignment(HorizontalAlignment::Left)
                        .vertical_alignment(VerticalAlignment::Top)
                        .margin(Thickness::new(14.0, 14.0, 0.0, 0.0))
                        .padding(Thickness::new(10.0, 5.0, 10.0, 5.0))
                        .min_height(0.0)
                        .automation_name("Đặt lại độ thu phóng và góc xoay")
                        .on_click(context.message(WindowMessage::ResetView))
                        .content(
                            TextBlock::new()
                                .text(badge_text)
                                .font_size(12.0)
                                .font_weight(FontWeight::SEMI_BOLD)
                                .foreground(Brush::Solid(WHITE)),
                        )
                        .tooltip("Nhấn để đặt lại (0)")
                        .into(),
                );
            }
            if photo.hd_loading {
                layers.push(
                    Border::new()
                        .horizontal_alignment(HorizontalAlignment::Left)
                        .vertical_alignment(VerticalAlignment::Bottom)
                        .margin(Thickness::new(14.0, 0.0, 0.0, 14.0))
                        .padding(Thickness::new(10.0, 5.0, 10.0, 5.0))
                        .corner_radius(6.0)
                        .background(Brush::Solid(Color::argb(205, 24, 26, 30)))
                        .is_hit_test_visible(false)
                        .content(
                            TextBlock::new()
                                .text("Đang tải ảnh gốc…")
                                .font_size(12.0)
                                .foreground(Brush::Solid(MUTED)),
                        )
                        .into(),
                );
            }
        } else if let Some(video) = self.video.as_ref() {
            let toggle_cb = context.message(WindowMessage::VideoTogglePlay);
            let seek_cb = context.callback(WindowMessage::VideoSeek);
            let mute_cb = context.message(WindowMessage::VideoToggleMute);
            let ext_cb = context.message(WindowMessage::VideoOpenExternal);
            layers.push(
                Grid::new()
                    .keyed_children([keyed(
                        format!("video-{}", video.frame().msg_id),
                        video.view(toggle_cb, seek_cb, mute_cb, ext_cb),
                    )])
                    .into(),
            );
        }

        if frame.count > 1 {
            layers.push(
                StackPanel::new()
                    .spacing(12.0)
                    .horizontal_alignment(HorizontalAlignment::Right)
                    .vertical_alignment(VerticalAlignment::Center)
                    .margin(Thickness::new(0.0, 0.0, 16.0, 0.0))
                    .children((
                        floating_nav_button(
                            ZaloIcon::ChevronUp,
                            "Mục trước (← / ↑)",
                            frame.index > 0,
                            self.parent_action(Action::Step(-1)),
                        ),
                        floating_nav_button(
                            ZaloIcon::ChevronDownLine,
                            "Mục tiếp theo (→ / ↓)",
                            frame.index + 1 < frame.count,
                            self.parent_action(Action::Step(1)),
                        ),
                    ))
                    .into(),
            );
        }

        if let Some(caption) = frame.caption.as_deref() {
            let toggle_icon = if self.caption_collapsed {
                ZaloIcon::ChevronUp
            } else {
                ZaloIcon::ChevronDown
            };
            let mut cap_items: Vec<View> = vec![Button::new()
                .style(ButtonStyle::Subtle)
                .resource_overrides(button_resources())
                .width(28.0)
                .height(18.0)
                .min_width(0.0)
                .min_height(0.0)
                .padding(Thickness::uniform(0.0))
                .horizontal_alignment(HorizontalAlignment::Center)
                .automation_name(if self.caption_collapsed {
                    "Hiện chú thích"
                } else {
                    "Thu gọn chú thích"
                })
                .on_click(context.message(WindowMessage::ToggleCaption))
                .content(assets::zalo_icon(toggle_icon, WHITE, 14.0))
                .into()];
            if !self.caption_collapsed {
                cap_items.push(
                    TextBlock::new()
                        .text(caption)
                        .font_size(13.5)
                        .foreground(Brush::Solid(WHITE))
                        .text_alignment(TextAlignment::Center)
                        .text_wrapping(TextWrapping::Wrap)
                        .text_trimming(TextTrimming::CharacterEllipsis)
                        .max_lines(4)
                        .horizontal_alignment(HorizontalAlignment::Center)
                        .into(),
                );
            }
            let caption_bottom = if frame.video.is_some() { 64.0 } else { 8.0 };
            layers.push(
                Border::new()
                    .max_width(520.0)
                    .margin(Thickness::new(24.0, 0.0, 24.0, caption_bottom))
                    .padding(Thickness::new(14.0, 4.0, 14.0, if self.caption_collapsed { 4.0 } else { 8.0 }))
                    .corner_radius(8.0)
                    .background(Brush::Solid(Color::argb(220, 20, 22, 26)))
                    .border_brush(Brush::Solid(BORDER_SUBTLE))
                    .border_thickness(1.0)
                    .horizontal_alignment(HorizontalAlignment::Center)
                    .vertical_alignment(VerticalAlignment::Bottom)
                    .content(StackPanel::new().spacing(2.0).children(cap_items))
                    .into(),
            );
        }

        if let Some((kind, text)) = frame.banner.as_ref() {
            let accent = match kind {
                BannerKind::Success => Color::rgb(106, 205, 139),
                BannerKind::Warning => Color::rgb(245, 158, 11),
                BannerKind::Error => Color::rgb(233, 73, 73),
                BannerKind::Info => Color::rgb(119, 170, 255),
            };
            layers.push(
                Border::new()
                    .max_width(460.0)
                    .margin(Thickness::new(16.0, 14.0, 16.0, 0.0))
                    .padding(Thickness::new(12.0, 8.0, 12.0, 8.0))
                    .corner_radius(8.0)
                    .background(Brush::Solid(Color::argb(232, 30, 32, 36)))
                    .border_brush(Brush::Solid(accent))
                    .border_thickness(1.0)
                    .horizontal_alignment(HorizontalAlignment::Center)
                    .vertical_alignment(VerticalAlignment::Top)
                    .is_hit_test_visible(false)
                    .content(
                        TextBlock::new()
                            .text(text.as_str())
                            .font_size(12.5)
                            .foreground(Brush::Solid(WHITE))
                            .text_wrapping(TextWrapping::Wrap),
                    )
                    .into(),
            );
        }

        Border::new()
            .grid_column(0)
            .background(Brush::Solid(BG_CANVAS))
            .horizontal_alignment(HorizontalAlignment::Stretch)
            .vertical_alignment(VerticalAlignment::Stretch)
            .content(Grid::new().children(layers))
    }

    fn render_bottom_bar(&self, frame: &Frame, context: &mut ViewContext<Self>) -> Border {
        let avatar: View = if let Some(img) = frame.sender_avatar.clone() {
            Border::new()
                .width(36.0)
                .height(36.0)
                .content(
                    Image::new()
                        .source_data(img)
                        .width(36.0)
                        .height(36.0)
                        .stretch(Stretch::Uniform)
                        .is_hit_test_visible(false),
                )
                .into()
        } else {
            let initial = crate::winui::util::initial_for(&frame.sender_name);
            Border::new()
                .width(36.0)
                .height(36.0)
                .corner_radius(18.0)
                .background(Brush::Solid(crate::winui::util::avatar_color_for(
                    &frame.sender_name,
                )))
                .content(
                    TextBlock::new()
                        .text(initial)
                        .font_size(14.5)
                        .font_weight(FontWeight::SEMI_BOLD)
                        .foreground(Brush::Solid(Color::rgb(255, 255, 255)))
                        .horizontal_alignment(HorizontalAlignment::Center)
                        .vertical_alignment(VerticalAlignment::Center),
                )
                .into()
        };

        let sender_block = Grid::new()
            .grid_column(0)
            .columns([GridLength::Auto, GridLength::STAR])
            .column_spacing(10.0)
            .vertical_alignment(VerticalAlignment::Center)
            .children((
                avatar,
                StackPanel::new()
                    .grid_column(1)
                    .spacing(1.0)
                    .vertical_alignment(VerticalAlignment::Center)
                    .children((
                        TextBlock::new()
                            .text(frame.sender_name.as_str())
                            .font_size(13.5)
                            .font_weight(FontWeight::SEMI_BOLD)
                            .foreground(Brush::Solid(WHITE))
                            .text_trimming(TextTrimming::CharacterEllipsis)
                            .max_lines(1),
                        TextBlock::new()
                            .text(frame.time_label.as_str())
                            .font_size(11.5)
                            .foreground(Brush::Solid(MUTED))
                            .text_trimming(TextTrimming::CharacterEllipsis)
                            .max_lines(1),
                    )),
            ));

        let is_photo = frame.photo.is_some();
        let photo_loaded = frame.photo.as_ref().is_some_and(|p| p.image.is_some());
        let can_copy = frame.photo.as_ref().is_some_and(|p| p.can_copy);

        let forward_entries: Vec<PopupEntry> = if frame.forward_targets.is_empty() {
            vec![PopupEntry::disabled(
                "forward_none",
                "Không có hội thoại",
                None,
            )]
        } else {
            frame
                .forward_targets
                .iter()
                .map(|(id, name)| PopupEntry::item(format!("forward:{id}"), name.clone(), None))
                .collect()
        };
        let forward_link = Rc::clone(&self.link);
        let forward_menu = Menu::new(
            super::popup_menu::native_menu_items(&forward_entries),
            Callback::new(move |key: Key| {
                if let Some(target_id) = key.as_str().and_then(|s| s.strip_prefix("forward:")) {
                    let _ = forward_link.parent.send(Message::MediaWindowAction(
                        Arc::clone(&forward_link.token),
                        Action::Forward(target_id.to_owned()),
                    ));
                }
            }),
        );
        let forward_btn = icon_menu_button(ZaloIcon::Forward, "Chuyển tiếp", forward_menu);

        let center_tools = StackPanel::new()
            .grid_column(1)
            .orientation(Orientation::Horizontal)
            .spacing(6.0)
            .horizontal_alignment(HorizontalAlignment::Center)
            .vertical_alignment(VerticalAlignment::Center)
            .children((
                forward_btn,
                icon_button(
                    ZaloIcon::Download,
                    if is_photo {
                        "Lưu ảnh (Ctrl+S)"
                    } else {
                        "Lưu video (Ctrl+S)"
                    },
                    frame.can_save,
                    self.parent_action(Action::Save),
                ),
                toolbar_divider(),
                icon_button(
                    ZaloIcon::RotateRight,
                    "Xoay ảnh 90° (R)",
                    photo_loaded,
                    context.message(WindowMessage::RotateRight),
                ),
                icon_button(
                    ZaloIcon::Copy,
                    "Sao chép ảnh (Ctrl+C)",
                    can_copy,
                    self.parent_action(Action::Copy),
                ),
                toolbar_divider(),
                icon_button(
                    ZaloIcon::ZoomIn,
                    "Phóng to (+)",
                    is_photo && self.zoom < crate::winui::MEDIA_VIEWER_MAX_ZOOM - 0.1,
                    context.message(WindowMessage::SetZoom(
                        (self.zoom + 25.0).min(crate::winui::MEDIA_VIEWER_MAX_ZOOM),
                    )),
                ),
                icon_button(
                    ZaloIcon::ZoomOut,
                    "Thu nhỏ (-)",
                    is_photo && self.zoom > crate::winui::MEDIA_VIEWER_MIN_ZOOM + 0.1,
                    context.message(WindowMessage::SetZoom(
                        (self.zoom - 25.0).max(crate::winui::MEDIA_VIEWER_MIN_ZOOM),
                    )),
                ),
            ));

        let mut right_items: Vec<View> = Vec::new();
        if frame.reaction_total > 0 {
            let mut pill_items: Vec<View> = frame
                .reaction_counts
                .iter()
                .map(|(emoji, _)| assets::reaction_emoji_view(emoji, 18.0))
                .collect();
            pill_items.push(
                TextBlock::new()
                    .text(frame.reaction_total.to_string())
                    .font_size(13.0)
                    .font_weight(FontWeight::SEMI_BOLD)
                    .foreground(Brush::Solid(WHITE))
                    .vertical_alignment(VerticalAlignment::Center)
                    .margin(Thickness::new(3.0, 0.0, 0.0, 0.0))
                    .into(),
            );
            let pill = Border::new()
                .height(30.0)
                .corner_radius(15.0)
                .padding(Thickness::new(10.0, 0.0, 10.0, 0.0))
                .background(Brush::Solid(Color::argb(44, 255, 255, 255)))
                .vertical_alignment(VerticalAlignment::Center)
                .content(
                    StackPanel::new()
                        .orientation(Orientation::Horizontal)
                        .spacing(3.0)
                        .vertical_alignment(VerticalAlignment::Center)
                        .children(pill_items),
                );
            right_items.push(if let Some(tip) = frame.reaction_tooltip.as_deref() {
                pill.tooltip(tip)
            } else {
                pill.into()
            });
        }

        if frame.can_react {
            let (trigger_code, trigger_key) = match (frame.own_reaction_code, frame.own_reaction_key)
            {
                (Some(code), Some(key)) => (code, key),
                _ => DEFAULT_REACTION,
            };
            let trigger_icon = frame
                .own_reaction_key
                .map(|key| {
                    assets::reaction_emoji_by_key(key, 22.0)
                        .unwrap_or_else(|| TextBlock::new().text(trigger_code).font_size(20.0).into())
                })
                .unwrap_or_else(|| assets::reaction_trigger_thumb(21.0));
            let trigger_help = if frame.own_reaction_key.is_some() {
                "Chọn để thả thêm. Rê chuột để đổi hoặc bỏ cảm xúc."
            } else {
                "Chọn để thích. Rê chuột để xem các cảm xúc khác."
            };
            let trigger_btn = Button::new()
                .style(ButtonStyle::Subtle)
                .resource_overrides(button_resources())
                .width(TOOLBAR_BUTTON_SIZE)
                .height(TOOLBAR_BUTTON_SIZE)
                .min_width(0.0)
                .min_height(0.0)
                .padding(Thickness::uniform(0.0))
                .automation_name("Thả cảm xúc")
                .automation_help_text(trigger_help)
                .content(trigger_icon)
                .on_click(context.message(WindowMessage::QuickReact {
                    code: trigger_code,
                    key: trigger_key,
                    origin_index: None,
                }));
            let trigger_wrap = Border::new()
                .background(Brush::Solid(Color::transparent()))
                .content(trigger_btn)
                .on_pointer_entered(context.callback(|_: PointerEventInfo| {
                    WindowMessage::SetReactionPickerOpen(true)
                }));
            let mut slot_children = vec![keyed("trigger", trigger_wrap)];
            if self.reaction_picker_open {
                let reduced =
                    !frame.animations_enabled || crate::winui::prefers_reduced_motion();
                let speed = frame.animation_speed;
                let mut picker_items: Vec<KeyedView> = crate::gui::REACTION_LIST
                    .iter()
                    .enumerate()
                    .map(|(index, &(code, key, title))| {
                        let is_selected = frame.own_reaction_code == Some(code);
                        let pose = crate::winui::reaction_picker_icon_pose(
                            index,
                            self.reaction_picker_revealed,
                            speed,
                            reduced,
                        );
                        let icon = assets::reaction_emoji_by_key(key, 24.0)
                            .unwrap_or_else(|| TextBlock::new().text(code).font_size(20.0).into());
                        let btn = Button::new()
                            .style(ButtonStyle::Subtle)
                            .resource_overrides(button_resources())
                            .width(REACTION_PICKER_BTN_SIZE)
                            .height(REACTION_PICKER_BTN_SIZE)
                            .min_width(0.0)
                            .min_height(0.0)
                            .padding(Thickness::uniform(0.0))
                            .automation_name(title)
                            .on_click(context.message(WindowMessage::QuickReact {
                                code,
                                key,
                                origin_index: Some(index),
                            }))
                            .content(icon)
                            .tooltip(title);
                        let mut item = Border::new()
                            .corner_radius(REACTION_PICKER_BTN_SIZE * 0.5)
                            .background(Brush::Solid(if is_selected {
                                Color::argb(46, 255, 255, 255)
                            } else {
                                Color::transparent()
                            }))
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
                if frame.can_clear_reaction {
                    let clear_pose = crate::winui::reaction_picker_icon_pose(
                        crate::gui::REACTION_LIST.len(),
                        self.reaction_picker_revealed,
                        speed,
                        reduced,
                    );
                    let mut clear_sep = Border::new()
                        .width(1.0)
                        .height(18.0)
                        .background(Brush::Solid(BORDER_SUBTLE))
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
                    picker_items.push(keyed("rx-sep", clear_sep));
                    let clear_btn = Button::new()
                        .style(ButtonStyle::Subtle)
                        .resource_overrides(button_resources())
                        .width(REACTION_PICKER_BTN_SIZE)
                        .height(REACTION_PICKER_BTN_SIZE)
                        .min_width(0.0)
                        .min_height(0.0)
                        .padding(Thickness::uniform(0.0))
                        .automation_name("Bỏ cảm xúc")
                        .on_click(context.message(WindowMessage::ClearReaction))
                        .content(assets::zalo_icon(ZaloIcon::Close, MUTED, 16.0))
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
                    picker_items.push(keyed("rx-clear", clear_wrap));
                }
                let pill_pose = crate::winui::reaction_picker_pill_pose(
                    self.reaction_picker_revealed,
                    speed,
                    reduced,
                );
                let mut picker_pill = Border::new()
                    .corner_radius(22.0)
                    .background(Brush::Solid(Color::rgb(42, 44, 50)))
                    .border_brush(Brush::Solid(Color::argb(40, 255, 255, 255)))
                    .border_thickness(1.0)
                    .padding(Thickness::new(8.0, 4.0, 8.0, 4.0))
                    .opacity(pill_pose.opacity)
                    .translation(0.0, pill_pose.translate_y)
                    .scale(pill_pose.scale, pill_pose.scale)
                    .content(
                        StackPanel::new()
                            .orientation(Orientation::Horizontal)
                            .spacing(REACTION_PICKER_GAP)
                            .keyed_children(picker_items),
                    );
                if let Some(ms) = pill_pose.opacity_ms {
                    picker_pill = picker_pill.opacity_transition(Duration::from_millis(ms));
                }
                if let Some(ms) = pill_pose.transform_ms {
                    picker_pill = picker_pill
                        .translation_transition(Duration::from_millis(ms))
                        .scale_transition(Duration::from_millis(ms));
                }
                let (left, top) =
                    crate::winui::media_viewer_reaction_picker_offset(frame.can_clear_reaction);
                let picker_bridge = Border::new()
                    .background(Brush::Solid(Color::transparent()))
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
                slot_children.push(keyed("picker", picker_canvas));
            }
            if let Some(burst) = self.reaction_burst.as_ref() {
                slot_children.push(keyed(
                    format!("burst-{}", self.reaction_burst_id),
                    burst.render(),
                ));
            }
            let slot = Grid::new()
                .width(TOOLBAR_BUTTON_SIZE)
                .height(TOOLBAR_BUTTON_SIZE)
                .vertical_alignment(VerticalAlignment::Center)
                .keyed_children(slot_children);
            let mut reaction_host = Border::new()
                .background(Brush::Solid(Color::transparent()))
                .vertical_alignment(VerticalAlignment::Center)
                .content(slot);
            if self.reaction_picker_open {
                reaction_host = reaction_host.on_pointer_exited(context.callback(
                    |_: PointerEventInfo| WindowMessage::SetReactionPickerOpen(false),
                ));
            }
            right_items.push(reaction_host.into());
        }

        right_items.push(icon_button(
            if self.sidebar_open {
                ZaloIcon::SidebarFilled
            } else {
                ZaloIcon::SidebarLine
            },
            if self.sidebar_open {
                "Ẩn danh sách ảnh"
            } else {
                "Hiện danh sách ảnh"
            },
            true,
            context.message(WindowMessage::ToggleSidebar),
        ));

        let mut more_entries: Vec<PopupEntry> = Vec::new();
        if is_photo {
            more_entries.push(if can_copy {
                PopupEntry::item("copy", "Sao chép ảnh", Some(ZaloIcon::Copy))
            } else {
                PopupEntry::disabled("copy", "Sao chép ảnh", Some(ZaloIcon::Copy))
            });
            more_entries.push(PopupEntry::item(
                "reset_view",
                "Đặt lại thu phóng và góc xoay",
                Some(ZaloIcon::ZoomReset),
            ));
            more_entries.push(PopupEntry::item(
                "print",
                "In ảnh (Ctrl+P)",
                Some(ZaloIcon::Photo),
            ));
        }
        more_entries.push(if frame.can_save {
            PopupEntry::item(
                "save",
                if is_photo { "Lưu ảnh" } else { "Lưu video" },
                Some(ZaloIcon::Download),
            )
        } else {
            PopupEntry::disabled(
                "save",
                if is_photo { "Lưu ảnh" } else { "Lưu video" },
                Some(ZaloIcon::Download),
            )
        });
        more_entries.push(PopupEntry::item(
            "open_folder",
            "Mở thư mục tải xuống",
            Some(ZaloIcon::FolderLine),
        ));
        more_entries.push(PopupEntry::separator());
        more_entries.push(PopupEntry::item(
            "pin",
            if frame.is_pinned {
                "Bỏ ghim tin nhắn"
            } else {
                "Ghim tin nhắn"
            },
            None,
        ));
        more_entries.push(PopupEntry::item(
            "star",
            if frame.is_starred {
                "Bỏ đánh dấu tin nhắn"
            } else {
                "Đánh dấu tin nhắn"
            },
            None,
        ));
        more_entries.push(PopupEntry::item("details", "Xem chi tiết", None));

        let more_link = Rc::clone(&self.link);
        let more_sender = context.sender();
        let more_menu = Menu::new(
            super::popup_menu::native_menu_items(&more_entries),
            Callback::new(move |key: Key| {
                let action = match key.as_str().unwrap_or_default() {
                    "copy" => Action::Copy,
                    "save" => Action::Save,
                    "open_folder" => Action::OpenDownloadFolder,
                    "pin" => Action::PinToggle,
                    "star" => Action::StarToggle,
                    "print" => Action::Print,
                    "details" => Action::ShowDetails,
                    "reset_view" => {
                        let _ = more_sender.send(WindowMessage::ResetView);
                        return;
                    }
                    _ => return,
                };
                let _ = more_link.parent.send(Message::MediaWindowAction(
                    Arc::clone(&more_link.token),
                    action,
                ));
            }),
        );
        right_items.push(icon_menu_button(ZaloIcon::More, "Tùy chọn khác", more_menu));

        let right_block = StackPanel::new()
            .grid_column(2)
            .orientation(Orientation::Horizontal)
            .spacing(6.0)
            .horizontal_alignment(HorizontalAlignment::Right)
            .vertical_alignment(VerticalAlignment::Center)
            .children(right_items);

        let bottom_cols = if self.window_size_dips.get().0 < 820.0 {
            [GridLength::STAR, GridLength::Auto, GridLength::Auto]
        } else {
            [GridLength::STAR, GridLength::Auto, GridLength::STAR]
        };
        Border::new()
            .grid_row(2)
            .height(BOTTOM_BAR_HEIGHT)
            .background(Brush::Solid(BG_CHROME))
            .border_brush(Brush::Solid(BORDER_SUBTLE))
            .border_thickness(Thickness::new(0.0, 1.0, 0.0, 0.0))
            .padding(Thickness::new(16.0, 0.0, 16.0, 0.0))
            .content(
                Grid::new()
                    .columns(bottom_cols)
                    .column_spacing(8.0)
                    .children((sender_block, center_tools, right_block)),
            )
    }
}

fn button_resources() -> ResourceOverrides {
    ResourceOverrides::new()
        .set("ButtonBackground", Color::transparent())
        .set("ButtonBackgroundPointerOver", Color::argb(38, 255, 255, 255))
        .set("ButtonBackgroundPressed", Color::argb(58, 255, 255, 255))
        .set("ButtonBorderBrush", Color::transparent())
        .set("ButtonBorderBrushPointerOver", Color::transparent())
        .set("ButtonBorderBrushPressed", Color::transparent())
        .set("SubtleFillColorSecondary", Color::argb(38, 255, 255, 255))
        .set("SubtleFillColorTertiary", Color::argb(58, 255, 255, 255))
        .set("ControlCornerRadius", CornerRadius::uniform(6.0))
}

fn pill_button_resources() -> ResourceOverrides {
    ResourceOverrides::new()
        .set("ButtonBackground", Color::argb(200, 26, 28, 32))
        .set("ButtonBackgroundPointerOver", Color::argb(230, 44, 47, 54))
        .set("ButtonBackgroundPressed", Color::argb(245, 58, 62, 70))
        .set("ButtonBorderBrush", Color::argb(36, 255, 255, 255))
        .set("ButtonBorderBrushPointerOver", Color::argb(56, 255, 255, 255))
        .set("ButtonBorderBrushPressed", Color::argb(72, 255, 255, 255))
        .set("ControlCornerRadius", CornerRadius::uniform(22.0))
}

fn icon_button(icon: ZaloIcon, label: &str, enabled: bool, action: Callback<()>) -> View {
    Button::new()
        .style(ButtonStyle::Subtle)
        .resource_overrides(button_resources())
        .width(TOOLBAR_BUTTON_SIZE)
        .height(TOOLBAR_BUTTON_SIZE)
        .min_width(0.0)
        .min_height(0.0)
        .padding(Thickness::uniform(0.0))
        .automation_name(label)
        .is_enabled(enabled)
        .on_click(action)
        .content(assets::zalo_icon(
            icon,
            if enabled {
                WHITE
            } else {
                Color::argb(96, 255, 255, 255)
            },
            TOOLBAR_ICON_SIZE,
        ))
        .tooltip(label)
}

fn icon_menu_button(icon: ZaloIcon, label: &str, menu: Menu) -> View {
    Button::new()
        .style(ButtonStyle::Subtle)
        .resource_overrides(button_resources())
        .width(TOOLBAR_BUTTON_SIZE)
        .height(TOOLBAR_BUTTON_SIZE)
        .min_width(0.0)
        .min_height(0.0)
        .padding(Thickness::uniform(0.0))
        .automation_name(label)
        .content(assets::zalo_icon(icon, WHITE, TOOLBAR_ICON_SIZE))
        .menu(menu)
        .tooltip(label)
}

fn floating_nav_button(icon: ZaloIcon, label: &str, enabled: bool, action: Callback<()>) -> View {
    Button::new()
        .style(ButtonStyle::Subtle)
        .resource_overrides(pill_button_resources())
        .width(FLOATING_NAV_BUTTON_SIZE)
        .height(FLOATING_NAV_BUTTON_SIZE)
        .min_width(0.0)
        .min_height(0.0)
        .padding(Thickness::uniform(0.0))
        .automation_name(label)
        .is_enabled(enabled)
        .on_click(action)
        .content(assets::zalo_icon(
            icon,
            if enabled {
                WHITE
            } else {
                Color::argb(90, 255, 255, 255)
            },
            FLOATING_NAV_ICON_SIZE,
        ))
        .tooltip(label)
}

fn toolbar_divider() -> View {
    Border::new()
        .width(1.0)
        .height(22.0)
        .margin(Thickness::new(6.0, 0.0, 6.0, 0.0))
        .background(Brush::Solid(BORDER_SUBTLE))
        .vertical_alignment(VerticalAlignment::Center)
        .into()
}

impl Component for MediaWindow {
    type Input = Input;
    type Message = WindowMessage;

    fn create(input: &Input, context: &ComponentContext<Self>) -> Self {
        let link = Rc::clone(&input.0);
        *link.child.borrow_mut() = Some(context.sender());
        let active_item_id = link
            .frame
            .borrow()
            .as_ref()
            .map(|frame| frame.item_id.clone())
            .unwrap_or_default();
        let sidebar_scroll_ref = ElementRef::<ScrollView>::new();
        let sidebar_sender = context.sender();
        let sidebar_observation = sidebar_scroll_ref.observe_view(move |metrics| {
            let _ = sidebar_sender.send(WindowMessage::SidebarMetrics(metrics));
        });
        let mut window = Self {
            link,
            hwnd: Rc::new(Cell::new(0)),
            size: WindowSize {
                width: DEFAULT_SIZE.0,
                height: DEFAULT_SIZE.1,
            },
            active_item_id,
            zoom: 100.0,
            pan: (0.0, 0.0),
            rotation: 0,
            rotation_gen: 0,
            rotated: None,
            drag: None,
            sidebar_open: true,
            caption_collapsed: false,
            reaction_picker_open: false,
            reaction_picker_revealed: 0,
            reaction_picker_anim_id: 0,
            reaction_picker_timer: None,
            reaction_burst: None,
            reaction_burst_id: 0,
            reaction_burst_timer: None,
            sidebar_scroll_ref,
            _sidebar_observation: sidebar_observation,
            sidebar_metrics: None,
            sidebar_scroll_seq: 0,
            wheel_active: Rc::new(Cell::new(false)),
            canvas_bounds_dips: Rc::new(Cell::new((0.0, 0.0, 0.0, 0.0))),
            window_size_dips: Rc::new(Cell::new(DEFAULT_SIZE)),
            video: None,
            pending_scroll_to_active: true,
        };
        let _ = context.run_window(|handle| WindowMessage::HwndReady(handle.as_raw() as usize));
        if window.link.frame.borrow().is_none() {
            let _ = context.close_window();
        } else {
            window.sync_from_frame(context);
        }
        window
    }

    fn update(&mut self, message: WindowMessage, context: &ComponentContext<Self>) {
        if matches!(message, WindowMessage::Close) || self.link.frame.borrow().is_none() {
            self.video = None;
            self.close_reaction_picker();
            self.clear_reaction_burst();
            let _ = context.close_window();
            return;
        }
        match message {
            WindowMessage::Refresh => {
                if self.hwnd.get() == 0 {
                    let _ = context
                        .run_window(|h| WindowMessage::HwndReady(h.as_raw() as usize));
                }
                self.sync_from_frame(context);
            }
            WindowMessage::Activate => {
                if self.hwnd.get() == 0 {
                    let _ = context
                        .run_window(|h| WindowMessage::HwndReady(h.as_raw() as usize));
                } else {
                    self.sync_wheel_bounds();
                }
                let _ = context.activate_window();
            }
            WindowMessage::HwndReady(hwnd_raw) => {
                if hwnd_raw == 0 {
                    return;
                }
                if self.hwnd.get() == hwnd_raw {
                    self.sync_wheel_bounds();
                    return;
                }
                self.hwnd.set(hwnd_raw);
                let sender = context.sender();
                let activity = Rc::clone(&self.link.activity);
                shell::install_media_window_shell(
                    hwnd_raw,
                    Rc::clone(&self.wheel_active),
                    Rc::clone(&self.canvas_bounds_dips),
                    Rc::clone(&self.window_size_dips),
                    move |delta, cursor_x, cursor_y| {
                        if activity.get().elapsed() >= Duration::from_secs(1) {
                            activity.set(Instant::now());
                        }
                        let _ = sender.send(WindowMessage::WheelZoom {
                            delta,
                            cursor_x,
                            cursor_y,
                        });
                    },
                );
                self.sync_wheel_bounds();
                self.scroll_sidebar_to_active(context);
            }
            WindowMessage::Size(size) => {
                self.size = size;
                if self.hwnd.get() == 0 {
                    let _ = context
                        .run_window(|h| WindowMessage::HwndReady(h.as_raw() as usize));
                }
                let clamped = {
                    let frame = self.link.frame.borrow();
                    frame.as_ref().and_then(|f| f.photo.as_ref()).map(|photo| {
                        let (dims, turns) = self.current_photo_dims(photo);
                        let (cw, ch) = self.canvas_size();
                        let display = crate::winui::compute_media_viewer_display_size(
                            dims, turns, cw, ch, self.zoom,
                        );
                        crate::winui::clamp_media_viewer_pan(self.pan, (cw, ch), display)
                    })
                };
                if let Some(pan) = clamped {
                    self.pan = pan;
                }
                self.sync_wheel_bounds();
            }
            WindowMessage::WheelZoom {
                delta,
                cursor_x,
                cursor_y,
            } => {
                let next = {
                    let frame = self.link.frame.borrow();
                    frame
                        .as_ref()
                        .and_then(|f| f.photo.as_ref())
                        .filter(|p| p.image.is_some())
                        .map(|photo| {
                            let next_zoom =
                                crate::winui::compute_media_viewer_wheel_zoom(self.zoom, delta);
                            let (dims, turns) = self.current_photo_dims(photo);
                            let (cw, ch) = self.canvas_size();
                            let new_display = crate::winui::compute_media_viewer_display_size(
                                dims, turns, cw, ch, next_zoom,
                            );
                            let next_pan = crate::winui::compute_media_viewer_zoom_pan(
                                self.zoom,
                                next_zoom,
                                self.pan,
                                (cursor_x, cursor_y),
                                (cw, ch),
                                new_display,
                            );
                            (next_zoom, next_pan)
                        })
                };
                if let Some((next_zoom, next_pan)) = next {
                    self.zoom = next_zoom;
                    self.pan = next_pan;
                }
            }
            WindowMessage::SetZoom(target_zoom) => {
                let next = {
                    let frame = self.link.frame.borrow();
                    frame
                        .as_ref()
                        .and_then(|f| f.photo.as_ref())
                        .filter(|p| p.image.is_some())
                        .map(|photo| {
                            let next_zoom = target_zoom.clamp(
                                crate::winui::MEDIA_VIEWER_MIN_ZOOM,
                                crate::winui::MEDIA_VIEWER_MAX_ZOOM,
                            );
                            let (dims, turns) = self.current_photo_dims(photo);
                            let (cw, ch) = self.canvas_size();
                            let new_display = crate::winui::compute_media_viewer_display_size(
                                dims, turns, cw, ch, next_zoom,
                            );
                            let next_pan = crate::winui::compute_media_viewer_zoom_pan(
                                self.zoom,
                                next_zoom,
                                self.pan,
                                (cw * 0.5, ch * 0.5),
                                (cw, ch),
                                new_display,
                            );
                            (next_zoom, next_pan)
                        })
                };
                if let Some((next_zoom, next_pan)) = next {
                    self.zoom = next_zoom;
                    self.pan = next_pan;
                }
            }
            WindowMessage::RotateRight => {
                let can_rotate = self
                    .link
                    .frame
                    .borrow()
                    .as_ref()
                    .is_some_and(|f| f.photo.as_ref().is_some_and(|p| p.image.is_some()));
                if !can_rotate {
                    return;
                }
                self.rotation = (self.rotation + 1) % 4;
                self.pan = (0.0, 0.0);
                self.ensure_rotation_task(context);
            }
            WindowMessage::RotationReady {
                gen,
                source_key,
                quarter_turns,
                result,
            } => {
                if gen == self.rotation_gen && self.rotation == quarter_turns {
                    if let Some((png, dims)) = result {
                        self.rotated = Some((source_key, quarter_turns, png, dims));
                        let (cw, ch) = self.canvas_size();
                        let display = crate::winui::compute_media_viewer_display_size(
                            Some(dims),
                            0,
                            cw,
                            ch,
                            self.zoom,
                        );
                        self.pan =
                            crate::winui::clamp_media_viewer_pan(self.pan, (cw, ch), display);
                    }
                }
            }
            WindowMessage::ResetView => self.reset_view_state(),
            WindowMessage::ToggleDoubleTapZoom => {
                let is_photo = self
                    .link
                    .frame
                    .borrow()
                    .as_ref()
                    .is_some_and(|f| f.photo.as_ref().is_some_and(|p| p.image.is_some()));
                if !is_photo {
                    return;
                }
                if (self.zoom - 100.0).abs() < 1.0 {
                    self.zoom = 200.0;
                } else {
                    self.zoom = 100.0;
                    self.pan = (0.0, 0.0);
                }
            }
            WindowMessage::PointerDown { window_x, window_y } => {
                let can_pan = self
                    .link
                    .frame
                    .borrow()
                    .as_ref()
                    .and_then(|f| f.photo.as_ref())
                    .filter(|p| p.image.is_some())
                    .is_some_and(|photo| {
                        let (dims, turns) = self.current_photo_dims(photo);
                        let (cw, ch) = self.canvas_size();
                        let (dw, dh) = crate::winui::compute_media_viewer_display_size(
                            dims, turns, cw, ch, self.zoom,
                        );
                        dw > cw + 1.0 || dh > ch + 1.0
                    });
                if can_pan {
                    self.drag = Some((window_x, window_y, self.pan.0, self.pan.1));
                }
            }
            WindowMessage::PointerMove { window_x, window_y } => {
                let Some((sx, sy, px, py)) = self.drag else {
                    return;
                };
                let next_pan = self
                    .link
                    .frame
                    .borrow()
                    .as_ref()
                    .and_then(|f| f.photo.as_ref())
                    .map(|photo| {
                        let (dims, turns) = self.current_photo_dims(photo);
                        let (cw, ch) = self.canvas_size();
                        let display = crate::winui::compute_media_viewer_display_size(
                            dims, turns, cw, ch, self.zoom,
                        );
                        crate::winui::clamp_media_viewer_pan(
                            (px + (window_x - sx), py + (window_y - sy)),
                            (cw, ch),
                            display,
                        )
                    });
                if let Some(pan) = next_pan {
                    self.pan = pan;
                }
            }
            WindowMessage::PointerUp => self.drag = None,
            WindowMessage::ToggleSidebar => {
                self.sidebar_open = !self.sidebar_open;
                let clamped = self
                    .link
                    .frame
                    .borrow()
                    .as_ref()
                    .and_then(|f| f.photo.as_ref())
                    .map(|photo| {
                        let (dims, turns) = self.current_photo_dims(photo);
                        let (cw, ch) = self.canvas_size();
                        let display = crate::winui::compute_media_viewer_display_size(
                            dims, turns, cw, ch, self.zoom,
                        );
                        crate::winui::clamp_media_viewer_pan(self.pan, (cw, ch), display)
                    });
                if let Some(pan) = clamped {
                    self.pan = pan;
                }
                if self.sidebar_open {
                    self.pending_scroll_to_active = true;
                    self.scroll_sidebar_to_active(context);
                }
                self.sync_wheel_bounds();
            }
            WindowMessage::ToggleCaption => self.caption_collapsed = !self.caption_collapsed,
            WindowMessage::SidebarMetrics(metrics) => {
                self.sidebar_metrics = Some(metrics);
                if self.pending_scroll_to_active {
                    self.scroll_sidebar_to_active(context);
                }
            }
            WindowMessage::SidebarScrolled { seq, ok } => {
                if seq == self.sidebar_scroll_seq && ok {
                    self.pending_scroll_to_active = false;
                }
            }
            WindowMessage::SetReactionPickerOpen(open) => {
                if open {
                    if self.reaction_picker_open {
                        return;
                    }
                    let info = self.link.frame.borrow().as_ref().and_then(|frame| {
                        frame.can_react.then_some((
                            frame.can_clear_reaction,
                            frame.animations_enabled,
                            frame.animation_speed,
                        ))
                    });
                    let Some((can_clear, anim_enabled, speed)) = info else {
                        return;
                    };
                    let total = crate::gui::REACTION_LIST.len() + usize::from(can_clear);
                    self.reaction_picker_open = true;
                    self.reaction_picker_anim_id = self.reaction_picker_anim_id.wrapping_add(1);
                    let reduced = !anim_enabled || crate::winui::prefers_reduced_motion();
                    if reduced {
                        self.reaction_picker_revealed = total;
                        self.reaction_picker_timer = None;
                    } else {
                        self.reaction_picker_revealed = 0;
                        self.schedule_reaction_picker_step(speed, context);
                    }
                } else {
                    self.close_reaction_picker();
                }
            }
            WindowMessage::AdvanceReactionPicker(id) => {
                if id != self.reaction_picker_anim_id || !self.reaction_picker_open {
                    return;
                }
                let info = self
                    .link
                    .frame
                    .borrow()
                    .as_ref()
                    .map(|frame| (frame.can_clear_reaction, frame.animation_speed));
                let Some((can_clear, speed)) = info else {
                    self.close_reaction_picker();
                    return;
                };
                let total = crate::gui::REACTION_LIST.len() + usize::from(can_clear);
                self.reaction_picker_revealed =
                    self.reaction_picker_revealed.saturating_add(1).min(total);
                if self.reaction_picker_revealed < total {
                    self.schedule_reaction_picker_step(speed, context);
                } else {
                    self.reaction_picker_timer = None;
                }
            }
            WindowMessage::QuickReact {
                code,
                key,
                origin_index,
            } => {
                let _ = self.link.parent.send(Message::MediaWindowAction(
                    Arc::clone(&self.link.token),
                    Action::React(code),
                ));
                self.close_reaction_picker();
                let info = self.link.frame.borrow().as_ref().map(|frame| {
                    (
                        frame.can_clear_reaction,
                        frame.animations_enabled,
                        frame.animation_speed,
                    )
                });
                if let Some((has_clear, anim_enabled, speed)) = info {
                    if anim_enabled && !crate::winui::prefers_reduced_motion() {
                        self.reaction_burst_id = self.reaction_burst_id.wrapping_add(1);
                        let id = self.reaction_burst_id;
                        self.reaction_burst = Some(MediaReactionBurst {
                            emoji_key: key,
                            origin_index,
                            phase: MediaBurstPhase::Mount,
                            speed,
                            has_clear,
                        });
                        self.reaction_burst_timer = Some(context.set_timeout(
                            Duration::from_millis(24),
                            WindowMessage::AdvanceReactionBurst(id),
                        ));
                    }
                }
            }
            WindowMessage::ClearReaction => {
                let _ = self.link.parent.send(Message::MediaWindowAction(
                    Arc::clone(&self.link.token),
                    Action::React(crate::chat::CLEAR_REACTION_CODE),
                ));
                self.close_reaction_picker();
            }
            WindowMessage::AdvanceReactionBurst(id) => {
                let Some(burst) = self
                    .reaction_burst
                    .as_mut()
                    .filter(|_| id == self.reaction_burst_id)
                else {
                    return;
                };
                let (phase, duration) = match burst.phase {
                    MediaBurstPhase::Mount => (MediaBurstPhase::Launch, burst.duration(150)),
                    MediaBurstPhase::Launch => (MediaBurstPhase::Fade, burst.duration(210)),
                    MediaBurstPhase::Fade => {
                        self.clear_reaction_burst();
                        return;
                    }
                };
                burst.phase = phase;
                self.reaction_burst_timer =
                    Some(context.set_timeout(duration, WindowMessage::AdvanceReactionBurst(id)));
            }
            WindowMessage::VideoStateChanged => {}
            WindowMessage::VideoNeedLocalFallback {
                msg_id,
                url,
                target,
            } => {
                let _task = context.spawn_background(move |_| {
                    let result = video::download_video_to_cache(&url, &target);
                    WindowMessage::VideoLocalReady { msg_id, result }
                });
            }
            WindowMessage::VideoLocalReady { msg_id, result } => {
                if let Some(video) = self.video.as_mut() {
                    if video.frame().msg_id == msg_id {
                        video.finish_local_fallback(result);
                    }
                }
            }
            WindowMessage::VideoTogglePlay => {
                if let Some(video) = self.video.as_ref() {
                    video.toggle_play_pause();
                }
            }
            WindowMessage::VideoSeek(seconds) => {
                if let Some(video) = self.video.as_ref() {
                    video.seek(seconds);
                }
            }
            WindowMessage::VideoToggleMute => {
                if let Some(video) = self.video.as_ref() {
                    video.toggle_mute();
                }
            }
            WindowMessage::VideoOpenExternal => {
                if let Some(video) = self.video.as_ref() {
                    video.open_external();
                }
            }
            WindowMessage::Close => {}
        }
    }

    fn view(&self, _: &Input, context: &mut ViewContext<Self>) -> View {
        context.on_window_size(context.callback(WindowMessage::Size));
        let frame_guard = self.link.frame.borrow();
        let Some(frame) = frame_guard.as_ref() else {
            context.window_title(FALLBACK_TITLE);
            return Border::new().background(Brush::Solid(BG_CANVAS)).into();
        };
        let window_title = if frame.thread_title.trim().is_empty() {
            FALLBACK_TITLE
        } else {
            frame.thread_title.as_str()
        };
        context.window_title(window_title);

        let is_photo = frame.photo.is_some();
        let body = if self.sidebar_open {
            Grid::new()
                .grid_row(1)
                .columns([GridLength::STAR, GridLength::Pixel(SIDEBAR_WIDTH)])
                .children((
                    self.render_canvas(frame, context),
                    self.render_thumbnail_sidebar(frame),
                ))
        } else {
            Grid::new()
                .grid_row(1)
                .columns([GridLength::STAR])
                .children((self.render_canvas(frame, context),))
        };

        let link = Rc::clone(&self.link);
        let activity = Rc::clone(&self.link.activity);
        let sender = context.sender();
        let current_zoom = self.zoom;
        let root_content = Grid::new()
            .rows([
                GridLength::Pixel(TITLEBAR_HEIGHT),
                GridLength::STAR,
                GridLength::Pixel(BOTTOM_BAR_HEIGHT),
            ])
            .children((
                self.render_title_bar(frame),
                body,
                self.render_bottom_bar(frame, context),
            ));

        drop(frame_guard);

        Border::new()
            .background(Brush::Solid(BG_CANVAS))
            .on_pointer_moved(RoutedCallback::new(move |_: PointerEventInfo| {
                if activity.get().elapsed() >= Duration::from_secs(1) {
                    activity.set(Instant::now());
                }
                false
            }))
            .on_preview_key_down(RoutedCallback::new(move |event: KeyEventInfo| {
                link.activity.set(Instant::now());
                if event.status.was_down {
                    return false;
                }
                if event.key == VirtualKey::ESCAPE && event.modifiers == InputModifiers::NONE {
                    let _ = sender.send(WindowMessage::Close);
                    return true;
                }
                if event.key == VirtualKey::L && event.modifiers == InputModifiers::CONTROL {
                    let _ = link
                        .parent
                        .send(Message::MediaWindowAction(Arc::clone(&link.token), Action::Lock));
                    return true;
                }
                if event.key == VirtualKey::S && event.modifiers == InputModifiers::CONTROL {
                    let _ = link
                        .parent
                        .send(Message::MediaWindowAction(Arc::clone(&link.token), Action::Save));
                    return true;
                }
                if event.key == VirtualKey::P
                    && event.modifiers == InputModifiers::CONTROL
                    && is_photo
                {
                    let _ = link
                        .parent
                        .send(Message::MediaWindowAction(Arc::clone(&link.token), Action::Print));
                    return true;
                }
                if event.key == VirtualKey::C
                    && event.modifiers == InputModifiers::CONTROL
                    && is_photo
                {
                    let _ = link
                        .parent
                        .send(Message::MediaWindowAction(Arc::clone(&link.token), Action::Copy));
                    return true;
                }
                if event.modifiers == InputModifiers::NONE {
                    match event.key {
                        VirtualKey::UP | VirtualKey::LEFT => {
                            let _ = link.parent.send(Message::MediaWindowAction(
                                Arc::clone(&link.token),
                                Action::Step(-1),
                            ));
                            return true;
                        }
                        VirtualKey::DOWN | VirtualKey::RIGHT => {
                            let _ = link.parent.send(Message::MediaWindowAction(
                                Arc::clone(&link.token),
                                Action::Step(1),
                            ));
                            return true;
                        }
                        VirtualKey::R if is_photo => {
                            let _ = sender.send(WindowMessage::RotateRight);
                            return true;
                        }
                        VirtualKey(0x6B) | VirtualKey(0xBB) if is_photo => {
                            let _ = sender.send(WindowMessage::SetZoom(current_zoom + 25.0));
                            return true;
                        }
                        VirtualKey(0x6D) | VirtualKey(0xBD) if is_photo => {
                            let _ = sender.send(WindowMessage::SetZoom(current_zoom - 25.0));
                            return true;
                        }
                        VirtualKey(0x30) | VirtualKey(0x60) if is_photo => {
                            let _ = sender.send(WindowMessage::ResetView);
                            return true;
                        }
                        VirtualKey::SPACE if !is_photo => {
                            let _ = sender.send(WindowMessage::VideoTogglePlay);
                            return true;
                        }
                        VirtualKey::M if !is_photo => {
                            let _ = sender.send(WindowMessage::VideoToggleMute);
                            return true;
                        }
                        _ => {}
                    }
                }
                false
            }))
            .content(root_content)
            .into()
    }
}
