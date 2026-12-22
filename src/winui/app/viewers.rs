use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::Arc;

use windows_reactor::{
    Border, Brush, Button, ButtonStyle, Color, ComboBox, EncodedImage, FontWeight, Grid,
    GridLength, HorizontalAlignment, Image, Orientation, ProgressRing,
    ScrollBarVisibility, ScrollViewer, Slider, StackPanel, Stretch, TextBox, TextTrimming,
    TextWrapping, Thickness, VerticalAlignment, View, ViewContext,
};

use super::assets::ZaloIcon;
use super::views::{
    label, zalo_danger_button, zalo_icon_button, zalo_neutral_button, zalo_primary_button,
    zalo_subtle_resources,
};
use super::*;
use crate::image_print::{PaperSize, PrintFitMode, PrintOrientation, PrinterInfo};
use crate::scheduler::{parse_custom_schedule_input, SchedulePreset};

#[derive(Clone)]
pub(super) struct MapViewerState {
    pub(super) lat: f64,
    pub(super) lon: f64,
    pub(super) zoom: u8,
    pub(super) title: String,
    pub(super) address: String,
}

#[derive(Clone)]
pub(super) struct DocPreviewState {
    pub(super) msg_id: String,
    pub(super) file_name: String,
    pub(super) loading: bool,
    pub(super) text: String,
    pub(super) thumb_png: Option<EncodedImage>,
    pub(super) pages_png: Vec<EncodedImage>,
    pub(super) error: Option<String>,
}

#[derive(Clone)]
pub(super) struct PrintModalState {
    pub(super) request_id: u64,
    pub(super) loading: bool,
    pub(super) printing: bool,
    pub(super) doc_name: String,
    pub(super) printers: Vec<PrinterInfo>,
    pub(super) image_bytes: Option<Arc<Vec<u8>>>,
    pub(super) image_dims: (u32, u32),
    pub(super) preview_png: Option<EncodedImage>,
    pub(super) error: Option<String>,
}

#[derive(Clone)]
pub(super) struct ForwardModalState {
    pub(super) msg: ChatMessage,
    pub(super) search: String,
    pub(super) selected: HashSet<String>,
}

#[derive(Clone)]
pub(super) struct ReminderPickerState {
    pub(super) thread_id: String,
    pub(super) msg_id: String,
    pub(super) preview: String,
    pub(super) preset: Option<SchedulePreset>,
    pub(super) when: String,
    pub(super) error: Option<String>,
}

#[derive(Default)]
pub(super) struct State {
    pub(super) map_images: HashMap<String, EncodedImage>,
    pub(super) map_pending: HashSet<String>,
    pub(super) map_failed: HashSet<String>,
    pub(super) map_viewer: Option<MapViewerState>,
    pub(super) doc_preview: Option<DocPreviewState>,
    pub(super) print_modal: Option<PrintModalState>,
    pub(super) print_seq: u64,
    pub(super) forward_modal: Option<ForwardModalState>,
    pub(super) reminder_picker: Option<ReminderPickerState>,
    pub(super) reminders_list: Vec<crate::store::ReminderItem>,
    pub(super) due_reminders: Vec<crate::store::ReminderItem>,
    pub(super) update_modal: Option<UpdateCheckResult>,
}

impl State {
    pub(super) fn reset(&mut self) {
        self.map_images.clear();
        self.map_pending.clear();
        self.map_failed.clear();
        self.map_viewer = None;
        self.doc_preview = None;
        self.print_modal = None;
        self.forward_modal = None;
        self.reminder_picker = None;
        self.reminders_list.clear();
        self.due_reminders.clear();
    }
}

#[derive(Clone)]
pub(in crate::winui) enum Action {
    OpenMap(crate::location::LocationData),
    MapZoom(i8),
    CloseMap,
    OpenDocPreview {
        msg_id: String,
        url: String,
        file_name: String,
    },
    CloseDocPreview,
    OpenPrintModal {
        url: String,
        fallback_url: Option<String>,
        doc_name: String,
    },
    PrintPrinterSelected(Option<usize>),
    PrintPaperSelected(Option<usize>),
    PrintOrientationSelected(Option<usize>),
    PrintFitSelected(Option<usize>),
    PrintScaleChanged(f64),
    PrintCopiesChanged(f64),
    ExecutePrint,
    ExportPrintPng,
    ClosePrintModal,
    OpenForwardModal(String),
    ForwardSearchChanged(String),
    ForwardToggleTarget(String),
    ExecuteForward,
    CloseForwardModal,
    OpenReminderPicker(String),
    ReminderPreset(SchedulePreset),
    ReminderWhenChanged(String),
    SaveReminder,
    CloseReminderPicker,
    DeleteReminder(i64),
    RemindersLoaded(String, u64, Vec<crate::store::ReminderItem>),
    DismissDueReminder(i64),
    SkipUpdateVersion(String),
    CloseUpdateModal,
    TriggerUpdateDownload,
}

impl WinUiApp {
    pub(super) fn ensure_map_preview(&mut self, lat: f64, lon: f64, zoom: u8, w: u32, h: u32) {
        let key = crate::location::map_preview_cache_key(lat, lon, zoom, w, h);
        if self.viewers.map_images.contains_key(&key)
            || self.viewers.map_pending.contains(&key)
            || self.viewers.map_failed.contains(&key)
        {
            return;
        }
        self.viewers.map_pending.insert(key.clone());
        if !Self::send_worker(WorkerCmd::FetchMapPreview {
            key: key.clone(),
            lat,
            lon,
            zoom,
            width: w,
            height: h,
        }) {
            self.viewers.map_pending.remove(&key);
        }
    }

    pub(super) fn schedule_load_reminders(&self, context: &ComponentContext<Self>) {
        let uin = self.user_uin.clone();
        if !crate::account_manager::is_safe_uin(&uin) {
            return;
        }
        let epoch = self.active_account_epoch;
        let completion = context.completion();
        let _ = std::thread::Builder::new()
            .name("winui-reminders-load".into())
            .spawn(move || {
                let list = crate::gui::winui_bridge::load_account_reminders(&uin);
                let _ = completion.complete(Message::Viewer(Action::RemindersLoaded(
                    uin, epoch, list,
                )));
            });
    }

    pub(super) fn update_viewers(&mut self, action: Action, context: &ComponentContext<Self>) {
        if self.app_locked {
            return;
        }
        match action {
            Action::OpenMap(loc) => {
                let zoom = 15u8;
                self.ensure_map_preview(loc.lat, loc.lon, zoom, 520, 340);
                self.viewers.map_viewer = Some(MapViewerState {
                    lat: loc.lat,
                    lon: loc.lon,
                    zoom,
                    title: loc
                        .label
                        .unwrap_or_else(|| "Vị trí được chia sẻ".to_owned()),
                    address: loc.address.unwrap_or_default(),
                });
            }
            Action::MapZoom(delta) => {
                let target = self.viewers.map_viewer.as_mut().map(|mv| {
                    let next = (i16::from(mv.zoom) + i16::from(delta)).clamp(3, 19) as u8;
                    mv.zoom = next;
                    (mv.lat, mv.lon, next)
                });
                if let Some((lat, lon, zoom)) = target {
                    self.ensure_map_preview(lat, lon, zoom, 520, 340);
                }
            }
            Action::CloseMap => {
                self.viewers.map_viewer = None;
            }
            Action::OpenDocPreview {
                msg_id,
                url,
                file_name,
            } => {
                self.viewers.doc_preview = Some(DocPreviewState {
                    msg_id: msg_id.clone(),
                    file_name: file_name.clone(),
                    loading: true,
                    text: String::new(),
                    thumb_png: None,
                    pages_png: Vec::new(),
                    error: None,
                });
                if !Self::send_worker(WorkerCmd::FetchDocPreview {
                    msg_id,
                    url,
                    file_name,
                }) {
                    if let Some(st) = self.viewers.doc_preview.as_mut() {
                        st.loading = false;
                        st.error = Some("Không thể tải xem trước tài liệu.".into());
                    }
                }
            }
            Action::CloseDocPreview => {
                self.viewers.doc_preview = None;
            }
            Action::OpenPrintModal {
                url,
                fallback_url,
                doc_name,
            } => {
                self.viewers.print_seq = self.viewers.print_seq.wrapping_add(1);
                let request_id = self.viewers.print_seq;
                self.viewers.print_modal = Some(PrintModalState {
                    request_id,
                    loading: true,
                    printing: false,
                    doc_name,
                    printers: Vec::new(),
                    image_bytes: None,
                    image_dims: (0, 0),
                    preview_png: None,
                    error: None,
                });
                let backup_scope = crate::gui::winui_bridge::media_scope();
                if !Self::send_worker(WorkerCmd::LoadPrintPreview {
                    request_id,
                    url,
                    fallback_url,
                    backup_scope,
                }) {
                    if let Some(st) = self.viewers.print_modal.as_mut() {
                        st.loading = false;
                        st.error = Some("Không thể mở bản xem trước in.".into());
                    }
                }
            }
            Action::PrintPrinterSelected(idx) => {
                if let (Some(i), Some(st)) = (idx, self.viewers.print_modal.as_ref()) {
                    if let Some(p) = st.printers.get(i) {
                        self.settings.print_options.printer_name = p.name.clone();
                        self.save_settings();
                    }
                }
            }
            Action::PrintPaperSelected(idx) => {
                if let Some(paper) = idx.and_then(|i| PaperSize::ALL.get(i)).copied() {
                    self.settings.print_options.paper_size = paper;
                    self.save_settings();
                }
            }
            Action::PrintOrientationSelected(idx) => {
                if let Some(o) = idx.and_then(|i| PrintOrientation::ALL.get(i)).copied() {
                    self.settings.print_options.orientation = o;
                    self.save_settings();
                }
            }
            Action::PrintFitSelected(idx) => {
                if let Some(f) = idx.and_then(|i| PrintFitMode::ALL.get(i)).copied() {
                    self.settings.print_options.fit_mode = f;
                    self.save_settings();
                }
            }
            Action::PrintScaleChanged(v) => {
                if v.is_finite() {
                    self.settings.print_options.scale_percent = v.round().clamp(10.0, 400.0) as u16;
                    self.save_settings();
                }
            }
            Action::PrintCopiesChanged(v) => {
                if v.is_finite() {
                    self.settings.print_options.copies = v.round().clamp(1.0, 99.0) as u16;
                    self.save_settings();
                }
            }
            Action::ExecutePrint => {
                let Some(st) = self.viewers.print_modal.as_mut() else {
                    return;
                };
                let Some(bytes) = st.image_bytes.clone() else {
                    return;
                };
                if st.printing {
                    return;
                }
                st.printing = true;
                if !Self::send_worker(WorkerCmd::ExecuteImagePrint {
                    request_id: st.request_id,
                    image_bytes: bytes,
                    doc_name: st.doc_name.clone(),
                    options: self.settings.print_options.clone(),
                }) {
                    st.printing = false;
                    self.set_banner(BannerKind::Error, "Không thể gửi lệnh in.");
                }
            }
            Action::ExportPrintPng => {
                let Some(st) = self.viewers.print_modal.as_ref() else {
                    return;
                };
                let Some(bytes) = st.image_bytes.clone() else {
                    return;
                };
                let _ = Self::send_worker(WorkerCmd::ExportPrintPagePng {
                    request_id: st.request_id,
                    image_bytes: bytes,
                    doc_name: st.doc_name.clone(),
                    options: self.settings.print_options.clone(),
                    download_dir: self.settings.winui_download_dir().to_owned(),
                });
            }
            Action::ClosePrintModal => {
                self.viewers.print_modal = None;
            }
            Action::OpenForwardModal(msg_id) => {
                let Some(msg) = self
                    .selected_thread()
                    .and_then(|t| t.messages.iter().find(|m| m.id == msg_id))
                    .cloned()
                else {
                    return;
                };
                self.viewers.forward_modal = Some(ForwardModalState {
                    msg,
                    search: String::new(),
                    selected: HashSet::new(),
                });
            }
            Action::ForwardSearchChanged(v) => {
                if let Some(m) = self.viewers.forward_modal.as_mut() {
                    m.search = v;
                }
            }
            Action::ForwardToggleTarget(tid) => {
                if let Some(m) = self.viewers.forward_modal.as_mut() {
                    if !m.selected.remove(&tid) {
                        m.selected.insert(tid);
                    }
                }
            }
            Action::ExecuteForward => {
                let Some(modal) = self.viewers.forward_modal.take() else {
                    return;
                };
                if modal.selected.is_empty() {
                    self.viewers.forward_modal = Some(modal);
                    return;
                }
                let mut count = 0usize;
                for tid in &modal.selected {
                    if let Some(t) = self.threads.iter().find(|t| &t.id == tid) {
                        let _ = Self::send_worker(WorkerCmd::Forward {
                            target_id: t.id.clone(),
                            target_is_group: t.is_group,
                            target_name: t.name.clone(),
                            msg: modal.msg.clone(),
                        });
                        count += 1;
                    }
                }
                self.set_banner(
                    BannerKind::Info,
                    format!("Đang chuyển tiếp tin nhắn tới {count} hội thoại..."),
                );
            }
            Action::CloseForwardModal => {
                self.viewers.forward_modal = None;
            }
            Action::OpenReminderPicker(msg_id) => {
                let Some(thread) = self.selected_thread() else {
                    return;
                };
                let Some(msg) = thread.messages.iter().find(|m| m.id == msg_id) else {
                    return;
                };
                self.viewers.reminder_picker = Some(ReminderPickerState {
                    thread_id: thread.id.clone(),
                    msg_id: msg.id.clone(),
                    preview: truncate_chars(&msg.text, 120),
                    preset: Some(SchedulePreset::In1Hour),
                    when: String::new(),
                    error: None,
                });
            }
            Action::ReminderPreset(preset) => {
                if let Some(rp) = self.viewers.reminder_picker.as_mut() {
                    rp.preset = Some(preset);
                    rp.when.clear();
                    rp.error = None;
                }
            }
            Action::ReminderWhenChanged(v) => {
                if let Some(rp) = self.viewers.reminder_picker.as_mut() {
                    rp.when = v;
                    rp.preset = None;
                    rp.error = None;
                }
            }
            Action::SaveReminder => {
                let Some(mut rp) = self.viewers.reminder_picker.take() else {
                    return;
                };
                let now = now_unix();
                let due = rp
                    .preset
                    .map(|p| Ok(p.resolve_unix_ts(now)))
                    .unwrap_or_else(|| parse_custom_schedule_input(&rp.when, now));
                match due {
                    Ok(due_at) => {
                        let uin = self.user_uin.clone();
                        match crate::gui::winui_bridge::add_account_reminder(
                            &uin,
                            &rp.thread_id,
                            &rp.msg_id,
                            due_at,
                            &rp.preview,
                        ) {
                            Ok(_) => {
                                self.schedule_load_reminders(context);
                                self.set_banner(BannerKind::Success, "Đã tạo nhắc hẹn tin nhắn.");
                            }
                            Err(err) => {
                                rp.error = Some(err);
                                self.viewers.reminder_picker = Some(rp);
                            }
                        }
                    }
                    Err(err) => {
                        rp.error = Some(err);
                        self.viewers.reminder_picker = Some(rp);
                    }
                }
            }
            Action::CloseReminderPicker => {
                self.viewers.reminder_picker = None;
            }
            Action::DeleteReminder(id) => {
                let uin = self.user_uin.clone();
                let _ = crate::gui::winui_bridge::delete_account_reminder(&uin, id);
                self.viewers.reminders_list.retain(|r| r.id != id);
                self.viewers.due_reminders.retain(|r| r.id != id);
            }
            Action::RemindersLoaded(uin, epoch, items) => {
                if self.is_current_account(&uin, epoch) {
                    self.viewers.reminders_list = items;
                }
            }
            Action::DismissDueReminder(id) => {
                self.viewers.due_reminders.retain(|r| r.id != id);
            }
            Action::SkipUpdateVersion(ver) => {
                self.settings.skipped_update_version = ver;
                self.save_settings();
                self.viewers.update_modal = None;
                self.set_banner(BannerKind::Info, "Đã bỏ qua thông báo phiên bản này.");
            }
            Action::CloseUpdateModal => {
                self.viewers.update_modal = None;
            }
            Action::TriggerUpdateDownload => {
                self.viewers.update_modal = None;
                self.update(Message::DownloadUpdate, context);
            }
        }
    }

    pub(super) fn render_location_card(
        &self,
        loc: &crate::location::LocationData,
        max_w: f64,
        palette: &Palette,
        context: &mut ViewContext<Self>,
    ) -> View {
        let card_w = max_w.min(300.0).max(190.0);
        let key = crate::location::map_preview_cache_key(loc.lat, loc.lon, 15, 320, 180);
        let map_preview: View = if let Some(img) = self.viewers.map_images.get(&key) {
            Image::new()
                .source_data(img.clone())
                .height(140.0)
                .horizontal_alignment(HorizontalAlignment::Stretch)
                .stretch(Stretch::UniformToFill)
                .into()
        } else {
            Border::new()
                .height(110.0)
                .background(palette.quote_bg)
                .content(
                    label(
                        if self.viewers.map_pending.contains(&key) {
                            "Đang tải bản đồ..."
                        } else {
                            "Nhấn để xem bản đồ"
                        },
                        12.0,
                        palette.secondary(),
                        FontWeight::NORMAL,
                    )
                    .horizontal_alignment(HorizontalAlignment::Center)
                    .vertical_alignment(VerticalAlignment::Center),
                )
                .into()
        };
        let title = loc
            .label
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or("Vị trí được chia sẻ");
        let coords = crate::location::format_coords(loc.lat, loc.lon);
        Button::new()
            .style(ButtonStyle::Subtle)
            .resource_overrides(zalo_subtle_resources(palette))
            .padding(0.0)
            .horizontal_alignment(HorizontalAlignment::Left)
            .horizontal_content_alignment(HorizontalAlignment::Stretch)
            .on_click(context.message(Message::Viewer(Action::OpenMap(loc.clone()))))
            .content(
                Border::new()
                    .width(card_w)
                    .corner_radius(8.0)
                    .background(palette.header())
                    .border_brush(palette.border_subtle_brush())
                    .border_thickness(1.0)
                    .content(StackPanel::new().children((
                        map_preview,
                        Border::new().padding(Thickness::uniform(8.0)).content(
                            StackPanel::new().spacing(2.0).children((
                                label(title, 13.0, palette.primary(), FontWeight::SEMI_BOLD)
                                    .max_lines(1)
                                    .text_trimming(TextTrimming::CharacterEllipsis),
                                label(
                                    loc.address.as_deref().unwrap_or(&coords),
                                    11.5,
                                    palette.secondary(),
                                    FontWeight::NORMAL,
                                )
                                .max_lines(2)
                                .text_trimming(TextTrimming::CharacterEllipsis)
                                .text_wrapping(TextWrapping::Wrap),
                            )),
                        ),
                    ))),
            )
            .into()
    }

    pub(super) fn render_due_reminder_banner(
        &self,
        palette: &Palette,
        context: &mut ViewContext<Self>,
    ) -> Option<View> {
        let item = self.viewers.due_reminders.first()?;
        Some(
            Border::new()
                .background(Brush::Solid(palette.accent_tonal_bg))
                .border_brush(palette.border_subtle_brush())
                .border_thickness(Thickness::new(0.0, 0.0, 0.0, 1.0))
                .padding(Thickness::new(14.0, 6.0, 10.0, 6.0))
                .content(
                    Grid::new()
                        .columns([GridLength::Auto, GridLength::STAR, GridLength::Auto, GridLength::Auto])
                        .column_spacing(8.0)
                        .children((
                            label(
                                "Nhắc hẹn đến giờ:",
                                12.0,
                                Brush::Solid(palette.accent_tonal_text),
                                FontWeight::SEMI_BOLD,
                            )
                            .vertical_alignment(VerticalAlignment::Center),
                            label(
                                &item.text_preview,
                                12.0,
                                palette.primary(),
                                FontWeight::NORMAL,
                            )
                            .grid_column(1)
                            .max_lines(1)
                            .text_trimming(TextTrimming::CharacterEllipsis)
                            .vertical_alignment(VerticalAlignment::Center),
                            zalo_primary_button("Xem tin", palette)
                                .grid_column(2)
                                .padding(Thickness::new(8.0, 3.0, 8.0, 3.0))
                                .on_click(context.message(Message::RichMessage(
                                    super::rich_messages::Action::JumpToMessage(
                                        item.thread_id.clone(),
                                        item.msg_id.clone(),
                                    ),
                                ))),
                            zalo_icon_button(ZaloIcon::Close, 12.0, palette.text_secondary, palette)
                                .grid_column(3)
                                .width(24.0)
                                .height(24.0)
                                .padding(0.0)
                                .on_click(context.message(Message::Viewer(
                                    Action::DismissDueReminder(item.id),
                                ))),
                        )),
                )
                .into(),
        )
    }

    pub(super) fn render_viewer_modals(
        &self,
        palette: &Palette,
        context: &mut ViewContext<Self>,
    ) -> Vec<View> {
        let mut out = Vec::new();
        if let Some(mv) = &self.viewers.map_viewer {
            out.push(self.render_map_viewer_modal(mv, palette, context));
        }
        if let Some(dp) = &self.viewers.doc_preview {
            out.push(self.render_doc_preview_modal(dp, palette, context));
        }
        if let Some(pm) = &self.viewers.print_modal {
            out.push(self.render_print_modal(pm, palette, context));
        }
        if let Some(fm) = &self.viewers.forward_modal {
            out.push(self.render_forward_modal(fm, palette, context));
        }
        if let Some(rp) = &self.viewers.reminder_picker {
            out.push(self.render_reminder_picker_modal(rp, palette, context));
        }
        if let Some(info) = &self.viewers.update_modal {
            out.push(self.render_update_modal(info, palette, context));
        }
        out
    }

    fn viewer_shell(
        &self,
        header: (&str, f64),
        body: View,
        footer: View,
        close_action: Action,
        palette: &Palette,
        context: &mut ViewContext<Self>,
    ) -> View {
        let (title, width) = header;
        let modal_w = (self.window_width - 32.0).max(280.0).min(width);
        let modal_h = (self.window_height - 64.0).clamp(240.0, 680.0);
        let close_bg = close_action.clone();
        let card = Border::new()
            .width(modal_w)
            .max_height(modal_h)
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
                                            .vertical_alignment(VerticalAlignment::Center)
                                            .max_lines(1)
                                            .text_trimming(TextTrimming::CharacterEllipsis),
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
                                        .on_click(context.message(Message::Viewer(close_action))),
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
                        context.callback(move |_: PointerEventInfo| {
                            Message::Viewer(close_bg.clone())
                        }),
                    ),
                card,
            ))
            .into()
    }

    fn render_map_viewer_modal(
        &self,
        mv: &MapViewerState,
        palette: &Palette,
        context: &mut ViewContext<Self>,
    ) -> View {
        let key = crate::location::map_preview_cache_key(mv.lat, mv.lon, mv.zoom, 520, 340);
        let map_view: View = if let Some(img) = self.viewers.map_images.get(&key) {
            Image::new()
                .source_data(img.clone())
                .height(320.0)
                .horizontal_alignment(HorizontalAlignment::Stretch)
                .stretch(Stretch::Uniform)
                .into()
        } else {
            Border::new()
                .height(320.0)
                .background(palette.quote_bg)
                .content(
                    label("Đang tải bản đồ...", 13.0, palette.secondary(), FontWeight::NORMAL)
                        .horizontal_alignment(HorizontalAlignment::Center)
                        .vertical_alignment(VerticalAlignment::Center),
                )
                .into()
        };
        let osm = crate::location::osm_web_url(mv.lat, mv.lon, mv.zoom);
        let gmap = crate::location::google_maps_url(mv.lat, mv.lon);
        let body = StackPanel::new()
            .spacing(8.0)
            .margin(Thickness::uniform(14.0))
            .children((
                map_view,
                label(
                    &format!(
                        "{} (zoom {})",
                        crate::location::format_coords(mv.lat, mv.lon),
                        mv.zoom
                    ),
                    12.0,
                    palette.secondary(),
                    FontWeight::NORMAL,
                ),
                label(&mv.address, 12.5, palette.primary(), FontWeight::NORMAL)
                    .text_wrapping(TextWrapping::Wrap),
            ))
            .into();
        let footer = StackPanel::new()
            .orientation(Orientation::Horizontal)
            .spacing(6.0)
            .horizontal_alignment(HorizontalAlignment::Right)
            .children((
                zalo_neutral_button("-", palette)
                    .on_click(context.message(Message::Viewer(Action::MapZoom(-1)))),
                zalo_neutral_button("+", palette)
                    .on_click(context.message(Message::Viewer(Action::MapZoom(1)))),
                zalo_neutral_button("Mở OpenStreetMap", palette)
                    .on_click(context.message(Message::OpenExternalUrl(osm))),
                zalo_primary_button("Mở Google Maps", palette)
                    .on_click(context.message(Message::OpenExternalUrl(gmap))),
            ))
            .into();
        self.viewer_shell((&mv.title, 580.0), body, footer, Action::CloseMap, palette, context)
    }

    fn render_doc_preview_modal(
        &self,
        dp: &DocPreviewState,
        palette: &Palette,
        context: &mut ViewContext<Self>,
    ) -> View {
        let mut items: Vec<View> = Vec::new();
        if dp.loading {
            items.push(
                StackPanel::new()
                    .orientation(Orientation::Horizontal)
                    .spacing(8.0)
                    .children((
                        ProgressRing::new()
                            .width(18.0)
                            .height(18.0)
                            .is_indeterminate(true)
                            .is_active(true),
                        label("Đang tải tài liệu...", 13.0, palette.secondary(), FontWeight::NORMAL),
                    ))
                    .into(),
            );
        } else if let Some(err) = &dp.error {
            items.push(
                label(err, 13.0, palette.danger_brush(), FontWeight::NORMAL)
                    .text_wrapping(TextWrapping::Wrap)
                    .into(),
            );
        } else {
            for page in dp.pages_png.iter().take(20) {
                items.push(
                    Image::new()
                        .source_data(page.clone())
                        .horizontal_alignment(HorizontalAlignment::Stretch)
                        .stretch(Stretch::Uniform)
                        .into(),
                );
            }
            if dp.pages_png.is_empty() {
                if let Some(thumb) = &dp.thumb_png {
                    items.push(
                        Image::new()
                            .source_data(thumb.clone())
                            .max_height(300.0)
                            .stretch(Stretch::Uniform)
                            .into(),
                    );
                }
            }
            if !dp.text.trim().is_empty() {
                items.push(
                    label(&dp.text, 12.5, palette.primary(), FontWeight::NORMAL)
                        .text_wrapping(TextWrapping::Wrap)
                        .is_text_selection_enabled(true)
                        .into(),
                );
            }
        }
        let body = ScrollViewer::new()
            .vertical_scroll_bar_visibility(ScrollBarVisibility::Auto)
            .horizontal_scroll_bar_visibility(ScrollBarVisibility::Disabled)
            .content(
                Border::new()
                    .padding(Thickness::uniform(16.0))
                    .content(StackPanel::new().spacing(10.0).children(items)),
            )
            .into();
        let footer = zalo_neutral_button("Đóng", palette)
            .horizontal_alignment(HorizontalAlignment::Right)
            .on_click(context.message(Message::Viewer(Action::CloseDocPreview)))
            .into();
        self.viewer_shell(
            (&format!("Xem trước: {}", dp.file_name), 720.0),
            body,
            footer,
            Action::CloseDocPreview,
            palette,
            context,
        )
    }

    fn render_print_modal(
        &self,
        pm: &PrintModalState,
        palette: &Palette,
        context: &mut ViewContext<Self>,
    ) -> View {
        let opts = &self.settings.print_options;
        let printer_names: Vec<String> = pm.printers.iter().map(|p| p.name.clone()).collect();
        let printer_idx = pm
            .printers
            .iter()
            .position(|p| p.name == opts.printer_name)
            .or_else(|| pm.printers.iter().position(|p| p.is_default));
        let paper_idx = PaperSize::ALL.iter().position(|p| *p == opts.paper_size);
        let orient_idx = PrintOrientation::ALL
            .iter()
            .position(|o| *o == opts.orientation);
        let fit_idx = PrintFitMode::ALL.iter().position(|f| *f == opts.fit_mode);
        let mut left: Vec<View> = vec![
            label("Máy in", 12.0, palette.secondary(), FontWeight::SEMI_BOLD).into(),
            ComboBox::new()
                .horizontal_alignment(HorizontalAlignment::Stretch)
                .items_source(printer_names)
                .selected_index(printer_idx)
                .on_selection_changed(context.callback(|i| Message::Viewer(Action::PrintPrinterSelected(i))))
                .into(),
            label("Khổ giấy", 12.0, palette.secondary(), FontWeight::SEMI_BOLD).into(),
            ComboBox::new()
                .horizontal_alignment(HorizontalAlignment::Stretch)
                .items_source(PaperSize::ALL.map(PaperSize::label))
                .selected_index(paper_idx)
                .on_selection_changed(context.callback(|i| Message::Viewer(Action::PrintPaperSelected(i))))
                .into(),
            label("Hướng giấy", 12.0, palette.secondary(), FontWeight::SEMI_BOLD).into(),
            ComboBox::new()
                .horizontal_alignment(HorizontalAlignment::Stretch)
                .items_source(PrintOrientation::ALL.map(PrintOrientation::label))
                .selected_index(orient_idx)
                .on_selection_changed(context.callback(|i| Message::Viewer(Action::PrintOrientationSelected(i))))
                .into(),
            label("Chế độ vừa trang", 12.0, palette.secondary(), FontWeight::SEMI_BOLD).into(),
            ComboBox::new()
                .horizontal_alignment(HorizontalAlignment::Stretch)
                .items_source(PrintFitMode::ALL.map(PrintFitMode::label))
                .selected_index(fit_idx)
                .on_selection_changed(context.callback(|i| Message::Viewer(Action::PrintFitSelected(i))))
                .into(),
            label(
                &format!("Tỷ lệ: {}%", opts.scale_percent),
                12.0,
                palette.secondary(),
                FontWeight::SEMI_BOLD,
            )
            .into(),
            Slider::new()
                .minimum(10.0)
                .maximum(400.0)
                .step_frequency(5.0)
                .value(f64::from(opts.scale_percent))
                .on_value_changed(context.callback(|v| Message::Viewer(Action::PrintScaleChanged(v))))
                .into(),
            label(
                &format!("Số bản: {}", opts.copies),
                12.0,
                palette.secondary(),
                FontWeight::SEMI_BOLD,
            )
            .into(),
            Slider::new()
                .minimum(1.0)
                .maximum(20.0)
                .step_frequency(1.0)
                .value(f64::from(opts.copies))
                .on_value_changed(context.callback(|v| Message::Viewer(Action::PrintCopiesChanged(v))))
                .into(),
        ];
        if let Some(err) = &pm.error {
            left.push(
                label(err, 12.0, palette.danger_brush(), FontWeight::NORMAL)
                    .text_wrapping(TextWrapping::Wrap)
                    .into(),
            );
        }
        let preview: View = if pm.loading {
            ProgressRing::new()
                .width(28.0)
                .height(28.0)
                .is_indeterminate(true)
                .is_active(true)
                .horizontal_alignment(HorizontalAlignment::Center)
                .vertical_alignment(VerticalAlignment::Center)
                .into()
        } else if let Some(png) = &pm.preview_png {
            Image::new()
                .source_data(png.clone())
                .max_height(360.0)
                .stretch(Stretch::Uniform)
                .horizontal_alignment(HorizontalAlignment::Center)
                .into()
        } else {
            label("Chưa có ảnh xem trước.", 12.5, palette.secondary(), FontWeight::NORMAL)
                .horizontal_alignment(HorizontalAlignment::Center)
                .vertical_alignment(VerticalAlignment::Center)
                .into()
        };
        let body = Grid::new()
            .columns([GridLength::Pixel(230.0), GridLength::STAR])
            .column_spacing(14.0)
            .margin(Thickness::uniform(14.0))
            .children((
                ScrollViewer::new()
                    .vertical_scroll_bar_visibility(ScrollBarVisibility::Auto)
                    .content(StackPanel::new().spacing(6.0).children(left)),
                Border::new()
                    .grid_column(1)
                    .background(palette.quote_bg)
                    .corner_radius(8.0)
                    .padding(Thickness::uniform(12.0))
                    .content(preview),
            ))
            .into();
        let footer = StackPanel::new()
            .orientation(Orientation::Horizontal)
            .spacing(8.0)
            .horizontal_alignment(HorizontalAlignment::Right)
            .children((
                zalo_neutral_button("Xuất PNG", palette)
                    .is_enabled(pm.image_bytes.is_some())
                    .on_click(context.message(Message::Viewer(Action::ExportPrintPng))),
                zalo_neutral_button("Hủy", palette)
                    .on_click(context.message(Message::Viewer(Action::ClosePrintModal))),
                zalo_primary_button(if pm.printing { "Đang in..." } else { "In ngay" }, palette)
                    .is_enabled(pm.image_bytes.is_some() && !pm.printing)
                    .on_click(context.message(Message::Viewer(Action::ExecutePrint))),
            ))
            .into();
        self.viewer_shell(
            (&format!("In ảnh: {}", pm.doc_name), 720.0),
            body,
            footer,
            Action::ClosePrintModal,
            palette,
            context,
        )
    }

    fn render_forward_modal(
        &self,
        fm: &ForwardModalState,
        palette: &Palette,
        context: &mut ViewContext<Self>,
    ) -> View {
        let q = fm.search.trim().to_lowercase();
        let subtle = zalo_subtle_resources(palette);
        let mut rows: Vec<View> = Vec::new();
        for t in self.threads.iter().filter(|t| {
            !self.is_thread_hidden(t)
                && (q.is_empty() || self.thread_display_name(t).to_lowercase().contains(&q))
        }).take(80) {
            let checked = fm.selected.contains(&t.id);
            let tid = t.id.clone();
            rows.push(
                Button::new()
                    .style(ButtonStyle::Subtle)
                    .resource_overrides(subtle.clone())
                    .horizontal_alignment(HorizontalAlignment::Stretch)
                    .horizontal_content_alignment(HorizontalAlignment::Stretch)
                    .padding(Thickness::new(8.0, 5.0, 8.0, 5.0))
                    .on_click(context.message(Message::Viewer(Action::ForwardToggleTarget(tid))))
                    .content(
                        Grid::new()
                            .columns([GridLength::Auto, GridLength::STAR])
                            .column_spacing(8.0)
                            .children((
                                label(
                                    if checked { "☑" } else { "☐" },
                                    14.0,
                                    if checked {
                                        Brush::Solid(palette.link)
                                    } else {
                                        palette.secondary()
                                    },
                                    FontWeight::SEMI_BOLD,
                                ),
                                label(
                                    self.thread_display_name(t),
                                    13.0,
                                    palette.primary(),
                                    FontWeight::NORMAL,
                                )
                                .grid_column(1)
                                .max_lines(1)
                                .text_trimming(TextTrimming::CharacterEllipsis),
                            )),
                    )
                    .into(),
            );
        }
        let body = Grid::new()
            .rows([GridLength::Auto, GridLength::STAR])
            .row_spacing(8.0)
            .margin(Thickness::uniform(14.0))
            .children((
                TextBox::new()
                    .text(&fm.search)
                    .placeholder_text("Tìm hội thoại nhận chuyển tiếp...")
                    .on_text_changed(context.callback(|v: Rc<str>| {
                        Message::Viewer(Action::ForwardSearchChanged(v.to_string()))
                    })),
                ScrollViewer::new()
                    .grid_row(1)
                    .vertical_scroll_bar_visibility(ScrollBarVisibility::Auto)
                    .content(StackPanel::new().spacing(2.0).children(rows)),
            ))
            .into();
        let footer = StackPanel::new()
            .orientation(Orientation::Horizontal)
            .spacing(8.0)
            .horizontal_alignment(HorizontalAlignment::Right)
            .children((
                zalo_neutral_button("Hủy", palette)
                    .on_click(context.message(Message::Viewer(Action::CloseForwardModal))),
                zalo_primary_button(
                    &format!("Chuyển tiếp ({})", fm.selected.len()),
                    palette,
                )
                .is_enabled(!fm.selected.is_empty())
                .on_click(context.message(Message::Viewer(Action::ExecuteForward))),
            ))
            .into();
        self.viewer_shell(
            ("Chuyển tiếp tin nhắn", 440.0),
            body,
            footer,
            Action::CloseForwardModal,
            palette,
            context,
        )
    }

    fn render_reminder_picker_modal(
        &self,
        rp: &ReminderPickerState,
        palette: &Palette,
        context: &mut ViewContext<Self>,
    ) -> View {
        let presets = [
            (SchedulePreset::In15Minutes, "15 phút"),
            (SchedulePreset::In1Hour, "1 giờ"),
            (SchedulePreset::Today18h, "18:00 nay"),
            (SchedulePreset::Tomorrow08h, "8:00 mai"),
        ];
        let btns: Vec<View> = presets
            .into_iter()
            .map(|(p, text)| {
                let active = rp.preset == Some(p);
                if active {
                    zalo_primary_button(text, palette)
                } else {
                    zalo_neutral_button(text, palette)
                }
                .padding(Thickness::new(8.0, 4.0, 8.0, 4.0))
                .on_click(context.message(Message::Viewer(Action::ReminderPreset(p))))
                .into()
            })
            .collect();
        let mut items: Vec<View> = vec![
            label(&rp.preview, 12.5, palette.secondary(), FontWeight::NORMAL)
                .text_wrapping(TextWrapping::Wrap)
                .max_lines(2)
                .into(),
            StackPanel::new()
                .orientation(Orientation::Horizontal)
                .spacing(6.0)
                .children(btns)
                .into(),
            TextBox::new()
                .text(&rp.when)
                .placeholder_text("Hoặc nhập: +30m hoặc 2027-01-01 09:00")
                .on_text_changed(context.callback(|v: Rc<str>| {
                    Message::Viewer(Action::ReminderWhenChanged(v.to_string()))
                }))
                .into(),
        ];
        if let Some(err) = &rp.error {
            items.push(label(err, 12.0, palette.danger_brush(), FontWeight::NORMAL).into());
        }
        let body = StackPanel::new()
            .spacing(8.0)
            .margin(Thickness::uniform(16.0))
            .children(items)
            .into();
        let footer = StackPanel::new()
            .orientation(Orientation::Horizontal)
            .spacing(8.0)
            .horizontal_alignment(HorizontalAlignment::Right)
            .children((
                zalo_neutral_button("Hủy", palette)
                    .on_click(context.message(Message::Viewer(Action::CloseReminderPicker))),
                zalo_primary_button("Lưu nhắc hẹn", palette)
                    .on_click(context.message(Message::Viewer(Action::SaveReminder))),
            ))
            .into();
        self.viewer_shell(
            ("Nhắc hẹn tin nhắn", 420.0),
            body,
            footer,
            Action::CloseReminderPicker,
            palette,
            context,
        )
    }

    fn render_update_modal(
        &self,
        info: &UpdateCheckResult,
        palette: &Palette,
        context: &mut ViewContext<Self>,
    ) -> View {
        let mut items: Vec<View> = vec![
            label(
                &format!(
                    "Phiên bản mới: {} (hiện tại: {})",
                    info.latest_version, info.current_version
                ),
                13.5,
                palette.primary(),
                FontWeight::SEMI_BOLD,
            )
            .into(),
        ];
        if !info.release_title.trim().is_empty() {
            items.push(
                label(&info.release_title, 13.0, Brush::Solid(palette.link), FontWeight::MEDIUM)
                    .text_wrapping(TextWrapping::Wrap)
                    .into(),
            );
        }
        if !info.release_notes.trim().is_empty() {
            items.push(
                label(
                    &truncate_chars(info.release_notes.trim(), 800),
                    12.5,
                    palette.secondary(),
                    FontWeight::NORMAL,
                )
                .text_wrapping(TextWrapping::Wrap)
                .into(),
            );
        }
        let body = ScrollViewer::new()
            .vertical_scroll_bar_visibility(ScrollBarVisibility::Auto)
            .content(
                Border::new()
                    .padding(Thickness::uniform(16.0))
                    .content(StackPanel::new().spacing(8.0).children(items)),
            )
            .into();
        let footer = StackPanel::new()
            .orientation(Orientation::Horizontal)
            .spacing(8.0)
            .horizontal_alignment(HorizontalAlignment::Right)
            .children((
                zalo_danger_button("Bỏ qua bản này", palette, true).on_click(
                    context.message(Message::Viewer(Action::SkipUpdateVersion(
                        info.latest_version.clone(),
                    ))),
                ),
                zalo_neutral_button("Để sau", palette)
                    .on_click(context.message(Message::Viewer(Action::CloseUpdateModal))),
                zalo_primary_button("Cập nhật ngay", palette)
                    .on_click(context.message(Message::Viewer(Action::TriggerUpdateDownload))),
            ))
            .into();
        self.viewer_shell(
            ("Có bản cập nhật mới", 480.0),
            body,
            footer,
            Action::CloseUpdateModal,
            palette,
            context,
        )
    }
}
