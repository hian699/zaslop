use super::super::chat_tools::{Request, Snapshot};
use super::assets::ZaloIcon;
use super::views::{
    label, workspace_header, workspace_scroll, zalo_danger_button, zalo_icon_button,
    zalo_neutral_button, zalo_primary_button,
};
use super::*;
use crate::scheduler::{format_schedule_time, parse_custom_schedule_input, SchedulePreset};

#[derive(Default)]
pub(super) struct State {
    busy: bool,
    reload: bool,
    snapshot: Option<Snapshot>,
    editor: Option<Editor>,
}

enum Editor {
    Schedule {
        id: Option<i64>,
        thread: String,
        name: String,
        is_group: bool,
        text: String,
        when: String,
        preset: Option<SchedulePreset>,
    },
    Reminder {
        id: String,
        thread: String,
        note: String,
        when: String,
    },
}

#[derive(Clone)]
pub(in crate::winui) enum Action {
    Reload,
    NewSchedule,
    EditSchedule(i64),
    CancelSchedule(i64),
    EditReminder(String),
    Unsave(String),
    Text(String),
    When(String),
    Preset(SchedulePreset),
    Commit,
    Close,
}

impl WinUiApp {
    pub(super) fn submit_chat_tools(&mut self, request: Request) -> bool {
        if self.app_locked
            || self.chat_tools.busy
            || !self.is_current_account(&self.user_uin, self.active_account_epoch)
        {
            return false;
        }
        let accepted = Self::send_worker(WorkerCmd::WinUiChatTools {
            uin: self.user_uin.clone(),
            epoch: self.active_account_epoch,
            request,
        });
        if accepted {
            self.chat_tools.busy = true;
        } else {
            self.set_banner(BannerKind::Error, "Không thể mở dữ liệu tin nhắn cục bộ.");
        }
        accepted
    }

    pub(super) fn refresh_chat_tools(&mut self) {
        if self.chat_tools.busy {
            self.chat_tools.reload = true;
        } else {
            self.submit_chat_tools(Request::Load);
        }
    }

    pub(super) fn close_chat_tools_editor(&mut self) {
        self.chat_tools.editor = None;
    }

    pub(super) fn finish_chat_tools(&mut self, result: Result<Snapshot, String>) {
        self.chat_tools.busy = false;
        match result {
            Ok(snapshot) => {
                if let Some(text) = snapshot.feedback.filter(|_| !self.app_locked) {
                    self.chat_tools.editor = None;
                    self.set_banner(BannerKind::Success, text);
                }
                self.chat_tools.snapshot = Some(snapshot);
            }
            Err(error) if !self.app_locked => self.set_banner(BannerKind::Error, error),
            Err(_) => {}
        }
        if std::mem::take(&mut self.chat_tools.reload) {
            self.refresh_chat_tools();
        }
    }

    pub(super) fn update_chat_tools(&mut self, action: Action) {
        if self.app_locked || !self.is_logged_in {
            return;
        }
        let snapshot = self.chat_tools.snapshot.as_ref();
        match action {
            Action::Reload => self.refresh_chat_tools(),
            Action::NewSchedule => {
                let Some(thread) = self.selected_thread() else {
                    return;
                };
                if thread.presentation.is_oa == Some(true) {
                    return;
                }
                self.chat_tools.editor = Some(Editor::Schedule {
                    id: None,
                    thread: thread.id.clone(),
                    name: thread.name.clone(),
                    is_group: thread.is_group,
                    text: self.composer_text.clone(),
                    when: String::new(),
                    preset: Some(SchedulePreset::In15Minutes),
                });
                self.select_workspace(social::Workspace::ChatTools);
            }
            Action::EditSchedule(id) => {
                let Some(item) = snapshot.and_then(|s| {
                    s.scheduled
                        .iter()
                        .find(|item| item.id == id && item.status != "sending")
                }) else {
                    return;
                };
                self.chat_tools.editor = Some(Editor::Schedule {
                    id: Some(id),
                    thread: item.thread_id.clone(),
                    name: item.thread_name.clone(),
                    is_group: item.is_group,
                    text: item.text.clone(),
                    when: format_schedule_time(item.deliver_at),
                    preset: None,
                });
            }
            Action::CancelSchedule(id) => {
                self.submit_chat_tools(Request::CancelSchedule(id));
            }
            Action::EditReminder(id) => {
                let Some(item) =
                    snapshot.and_then(|s| s.saved.iter().find(|item| item.msg_id == id))
                else {
                    return;
                };
                self.chat_tools.editor = Some(Editor::Reminder {
                    id,
                    thread: item.thread_id.clone(),
                    note: item.note.clone(),
                    when: if item.due_at > 0 {
                        format_schedule_time(item.due_at)
                    } else {
                        String::new()
                    },
                });
            }
            Action::Unsave(id) => {
                self.submit_chat_tools(Request::Unsave(id));
            }
            Action::Close => self.close_chat_tools_editor(),
            Action::Text(value) => match &mut self.chat_tools.editor {
                Some(Editor::Schedule { text, .. }) => *text = value,
                Some(Editor::Reminder { note, .. }) => *note = value,
                None => {}
            },
            Action::When(value) => match &mut self.chat_tools.editor {
                Some(Editor::Schedule { when, preset, .. }) => {
                    *when = value;
                    *preset = None;
                }
                Some(Editor::Reminder { when, .. }) => *when = value,
                None => {}
            },
            Action::Preset(value) => {
                if let Some(Editor::Schedule { preset, when, .. }) = &mut self.chat_tools.editor {
                    *preset = Some(value);
                    when.clear();
                }
            }
            Action::Commit => self.commit_chat_tools_editor(),
        }
    }

    fn commit_chat_tools_editor(&mut self) {
        let now = now_unix();
        let request = match self.chat_tools.editor.as_ref() {
            Some(Editor::Schedule {
                id,
                thread,
                name,
                is_group,
                text,
                when,
                preset,
            }) => {
                let at = preset
                    .map(|p| Ok(p.resolve_unix_ts(now)))
                    .unwrap_or_else(|| parse_custom_schedule_input(when, now));
                at.map(|at| Request::Schedule {
                    id: *id,
                    thread: thread.clone(),
                    name: name.clone(),
                    is_group: *is_group,
                    text: text.clone(),
                    at,
                })
            }
            Some(Editor::Reminder {
                id,
                thread,
                note,
                when,
            }) => {
                let at = if when.trim().is_empty() {
                    Ok(0)
                } else {
                    let existing = self
                        .chat_tools
                        .snapshot
                        .as_ref()
                        .and_then(|s| s.saved.iter().find(|item| item.msg_id == *id));
                    match existing {
                        Some(item)
                            if item.due_at > 0 && format_schedule_time(item.due_at) == *when =>
                        {
                            Ok(item.due_at)
                        }
                        _ => parse_custom_schedule_input(when, now),
                    }
                };
                at.map(|due_at| Request::SaveReminder {
                    id: id.clone(),
                    thread: thread.clone(),
                    note: note.clone(),
                    due_at,
                })
            }
            None => return,
        };
        match request {
            Ok(request) => {
                self.submit_chat_tools(request);
            }
            Err(error) => self.set_banner(BannerKind::Error, error),
        }
    }

    pub(super) fn render_chat_tools(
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
            .is_enabled(!self.chat_tools.busy)
            .automation_name("Làm mới danh sách")
            .on_click(context.message(Message::ChatTools(Action::Reload)))
            .tooltip("Làm mới danh sách");
        let header = workspace_header("Đã lưu & Hẹn giờ", Some(refresh_btn), palette);

        let mut rows: Vec<View> = Vec::new();
        if let Some(editor) = &self.chat_tools.editor {
            rows.push(self.render_chat_tools_editor(editor, palette, context));
        }
        rows.push(section_heading("Lịch gửi", palette));
        rows.push(details(
            "Tin nhắn hẹn giờ chỉ được gửi khi Zaslop đang chạy và đã đăng nhập.",
            palette,
        ));
        if let Some(snapshot) = &self.chat_tools.snapshot {
            if snapshot.scheduled.is_empty() {
                rows.push(
                    Border::new()
                        .background(palette.header())
                        .border_brush(palette.border_subtle_brush())
                        .border_thickness(1.0)
                        .corner_radius(8.0)
                        .padding(Thickness::uniform(16.0))
                        .content(
                            Grid::new()
                                .columns([GridLength::Auto, GridLength::STAR])
                                .column_spacing(12.0)
                                .children((
                                    super::assets::schedule_empty_illustration(56.0),
                                    Border::new()
                                        .grid_column(1)
                                        .vertical_alignment(VerticalAlignment::Center)
                                        .content(details("Chưa có lịch gửi.", palette)),
                                )),
                        )
                        .into(),
                );
            }
            for item in snapshot.scheduled.iter().take(100) {
                let status = match item.status.as_str() {
                    "sending" => "Đang gửi",
                    "failed" => "Gửi thất bại",
                    _ => "Đang chờ",
                };
                let status_color = match item.status.as_str() {
                    "failed" => palette.danger,
                    "sending" => palette.link,
                    _ => palette.text_secondary,
                };
                let caption = format!(
                    "{} · {}",
                    item.thread_name,
                    format_schedule_time(item.deliver_at)
                );
                let mut card_rows: Vec<View> = vec![
                    Grid::new()
                        .columns([GridLength::STAR, GridLength::Auto])
                        .column_spacing(8.0)
                        .children((
                            item_heading(&caption, palette),
                            label(status, 11.5, Brush::Solid(status_color), FontWeight::SEMI_BOLD)
                                .grid_column(1)
                                .vertical_alignment(VerticalAlignment::Center),
                        ))
                        .into(),
                    label(&item.text, 13.5, palette.primary(), FontWeight::NORMAL)
                        .text_wrapping(TextWrapping::Wrap)
                        .into(),
                ];
                if !item.error_msg.trim().is_empty() {
                    card_rows.push(
                        label(
                            &item.error_msg,
                            12.0,
                            palette.danger_brush(),
                            FontWeight::NORMAL,
                        )
                        .text_wrapping(TextWrapping::Wrap)
                        .into(),
                    );
                }
                let can_modify = !self.chat_tools.busy && item.status != "sending";
                card_rows.push(
                    StackPanel::new()
                        .spacing(8.0)
                        .orientation(Orientation::Horizontal)
                        .margin(Thickness::new(0.0, 2.0, 0.0, 0.0))
                        .children((
                            zalo_neutral_button("Sửa lịch", palette)
                                .is_enabled(can_modify)
                                .on_click(context.message(Message::ChatTools(
                                    Action::EditSchedule(item.id),
                                ))),
                            zalo_danger_button("Hủy lịch", palette, true)
                                .is_enabled(can_modify)
                                .on_click(context.message(Message::ChatTools(
                                    Action::CancelSchedule(item.id),
                                ))),
                        ))
                        .into(),
                );
                rows.push(
                    Border::new()
                        .background(palette.header())
                        .border_brush(palette.border_subtle_brush())
                        .border_thickness(1.0)
                        .corner_radius(8.0)
                        .padding(Thickness::uniform(12.0))
                        .content(StackPanel::new().spacing(6.0).children(card_rows))
                        .into(),
                );
            }
            rows.push(
                Border::new()
                    .margin(Thickness::new(0.0, 8.0, 0.0, 0.0))
                    .content(section_heading("Tin nhắn đã lưu", palette))
                    .into(),
            );
            if snapshot.saved.is_empty() {
                rows.push(
                    Border::new()
                        .background(palette.header())
                        .border_brush(palette.border_subtle_brush())
                        .border_thickness(1.0)
                        .corner_radius(8.0)
                        .padding(Thickness::uniform(16.0))
                        .content(
                            Grid::new()
                                .columns([GridLength::Auto, GridLength::STAR])
                                .column_spacing(12.0)
                                .children((
                                    super::assets::saved_empty_illustration(56.0),
                                    Border::new()
                                        .grid_column(1)
                                        .vertical_alignment(VerticalAlignment::Center)
                                        .content(details("Chưa có tin nhắn đã lưu.", palette)),
                                )),
                        )
                        .into(),
                );
            }
            for item in snapshot.saved.iter().take(100) {
                let thread = self
                    .threads
                    .iter()
                    .find(|thread| thread.id == item.thread_id);
                let name = thread.map_or(item.thread_name.as_str(), |t| t.name.as_str());
                let message = thread.and_then(|t| t.messages.iter().find(|m| m.id == item.msg_id));
                let text = if item.text.is_empty() {
                    message.map_or("Tin nhắn không có văn bản", |m| m.text.as_str())
                } else {
                    &item.text
                };
                let mut item_rows = vec![
                    item_heading(
                        if name.is_empty() {
                            &item.thread_id
                        } else {
                            name
                        },
                        palette,
                    )
                    .into(),
                    label(text, 13.5, palette.primary(), FontWeight::NORMAL)
                        .text_wrapping(TextWrapping::Wrap)
                        .into(),
                ];
                if !item.note.is_empty() {
                    item_rows.push(details(&item.note, palette));
                }
                if item.due_at > 0 {
                    let (status, color) = if item.due_at <= now_unix() {
                        ("Đã tới hạn", palette.danger)
                    } else {
                        ("Nhắc hẹn", palette.link)
                    };
                    item_rows.push(
                        label(
                            &format!("{status}: {}", format_schedule_time(item.due_at)),
                            12.0,
                            Brush::Solid(color),
                            FontWeight::MEDIUM,
                        )
                        .into(),
                    );
                }
                let can_open = thread.is_some_and(|t| {
                    !t.presentation.hidden && !self.settings.hidden_threads.contains(&t.id)
                });
                item_rows.push(
                    StackPanel::new()
                        .spacing(6.0)
                        .orientation(Orientation::Horizontal)
                        .margin(Thickness::new(0.0, 2.0, 0.0, 0.0))
                        .children((
                            zalo_primary_button("Mở hội thoại", palette)
                                .padding(Thickness::new(10.0, 5.0, 10.0, 5.0))
                                .is_enabled(can_open)
                                .on_click(
                                    context.message(Message::SelectThread(item.thread_id.clone())),
                                ),
                            zalo_neutral_button("Nhắc hẹn", palette)
                                .padding(Thickness::new(10.0, 5.0, 10.0, 5.0))
                                .is_enabled(!self.chat_tools.busy)
                                .on_click(context.message(Message::ChatTools(
                                    Action::EditReminder(item.msg_id.clone()),
                                )))
                                .tooltip("Ghi chú / nhắc hẹn"),
                            zalo_danger_button("Bỏ lưu", palette, true)
                                .padding(Thickness::new(10.0, 5.0, 10.0, 5.0))
                                .is_enabled(!self.chat_tools.busy)
                                .on_click(context.message(Message::ChatTools(
                                    Action::Unsave(item.msg_id.clone()),
                                ))),
                        ))
                        .into(),
                );
                rows.push(
                    Border::new()
                        .background(palette.header())
                        .border_brush(palette.border_subtle_brush())
                        .border_thickness(1.0)
                        .corner_radius(8.0)
                        .padding(Thickness::uniform(12.0))
                        .content(StackPanel::new().spacing(6.0).children(item_rows))
                        .into(),
                );
            }
        } else if self.chat_tools.busy {
            rows.push(ProgressBar::new().is_indeterminate(true).into());
        }
        if !self.viewers.reminders_list.is_empty() {
            rows.push(
                Border::new()
                    .margin(Thickness::new(0.0, 8.0, 0.0, 0.0))
                    .content(section_heading("Nhắc hẹn tin nhắn", palette))
                    .into(),
            );
            for rem in self.viewers.reminders_list.iter().take(50) {
                let due_label = format_schedule_time(rem.due_at);
                let overdue = rem.due_at <= now_unix();
                rows.push(
                    Border::new()
                        .background(palette.header())
                        .border_brush(palette.border_subtle_brush())
                        .border_thickness(1.0)
                        .corner_radius(8.0)
                        .padding(Thickness::uniform(12.0))
                        .content(
                            StackPanel::new().spacing(6.0).children((
                                label(
                                    &rem.text_preview,
                                    13.0,
                                    palette.primary(),
                                    FontWeight::NORMAL,
                                )
                                .text_wrapping(TextWrapping::Wrap),
                                label(
                                    &due_label,
                                    11.5,
                                    Brush::Solid(if overdue {
                                        palette.danger
                                    } else {
                                        palette.link
                                    }),
                                    FontWeight::MEDIUM,
                                ),
                                StackPanel::new()
                                    .orientation(Orientation::Horizontal)
                                    .spacing(6.0)
                                    .children((
                                        zalo_primary_button("Xem tin", palette)
                                            .padding(Thickness::new(10.0, 4.0, 10.0, 4.0))
                                            .on_click(context.message(Message::RichMessage(
                                                super::rich_messages::Action::JumpToMessage(
                                                    rem.thread_id.clone(),
                                                    rem.msg_id.clone(),
                                                ),
                                            ))),
                                        zalo_danger_button("Xóa", palette, true)
                                            .padding(Thickness::new(10.0, 4.0, 10.0, 4.0))
                                            .on_click(context.message(Message::Viewer(
                                                super::viewers::Action::DeleteReminder(rem.id),
                                            ))),
                                    )),
                            )),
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
                    .content(workspace_scroll(rows, 10.0, col_width)),
            ))
            .into()
    }

    fn render_chat_tools_editor(
        &self,
        editor: &Editor,
        palette: &Palette,
        context: &mut ViewContext<Self>,
    ) -> View {
        let (title, value, when, preset) = match editor {
            Editor::Schedule {
                name,
                text,
                when,
                preset,
                ..
            } => (format!("Hẹn giờ gửi tới {name}"), text, when, *preset),
            Editor::Reminder { note, when, .. } => ("Ghi chú và nhắc hẹn".into(), note, when, None),
        };
        let mut controls = vec![
            section_heading(&title, palette),
            TextBox::new()
                .text(value)
                .accepts_return(true)
                .text_wrapping(TextWrapping::Wrap)
                .automation_name("Nội dung")
                .on_text_changed(
                    context.callback(|v: Rc<str>| Message::ChatTools(Action::Text(v.to_string()))),
                )
                .into(),
        ];
        if matches!(editor, Editor::Schedule { .. }) {
            let presets = [
                SchedulePreset::In15Minutes,
                SchedulePreset::In1Hour,
                SchedulePreset::Today18h,
                SchedulePreset::Tomorrow08h,
            ];
            controls.push(
                ComboBox::new()
                    .horizontal_alignment(HorizontalAlignment::Stretch)
                    .automation_name("Giờ gửi nhanh")
                    .placeholder_text("Chọn giờ gửi nhanh")
                    .items_source(presets.map(SchedulePreset::label))
                    .selected_index(presets.iter().position(|p| Some(*p) == preset))
                    .on_selection_changed(context.callback(move |idx: Option<usize>| {
                        Message::ChatTools(
                            idx.and_then(|i| presets.get(i))
                                .copied()
                                .map_or(Action::When(String::new()), Action::Preset),
                        )
                    }))
                    .into(),
            );
        }
        let hint = if matches!(editor, Editor::Reminder { .. }) {
            "Bỏ trống nếu không cần nhắc hẹn"
        } else {
            "Ví dụ: +30m hoặc 2027-01-01 09:00"
        };
        controls.push(
            TextBox::new()
                .text(when)
                .placeholder_text(hint)
                .automation_name("Thời gian tùy chỉnh")
                .on_text_changed(
                    context.callback(|v: Rc<str>| Message::ChatTools(Action::When(v.to_string()))),
                )
                .into(),
        );
        controls.push(
            StackPanel::new()
                .spacing(8.0)
                .orientation(Orientation::Horizontal)
                .margin(Thickness::new(0.0, 2.0, 0.0, 0.0))
                .children((
                    zalo_primary_button("Lưu thay đổi", palette)
                        .is_enabled(!self.chat_tools.busy)
                        .on_click(context.message(Message::ChatTools(Action::Commit))),
                    zalo_neutral_button("Đóng trình chỉnh sửa", palette)
                        .is_enabled(!self.chat_tools.busy)
                        .on_click(context.message(Message::ChatTools(Action::Close))),
                ))
                .into(),
        );
        Border::new()
            .corner_radius(8.0)
            .border_brush(palette.border_brush())
            .border_thickness(1.0)
            .padding(Thickness::uniform(14.0))
            .background(palette.header())
            .content(StackPanel::new().spacing(8.0).children(controls))
            .into()
    }
}

fn section_heading(text: &str, palette: &Palette) -> View {
    label(text, 14.0, palette.primary(), FontWeight::SEMI_BOLD)
        .text_wrapping(TextWrapping::Wrap)
        .into()
}

fn item_heading(text: &str, palette: &Palette) -> TextBlock {
    label(text, 13.5, palette.primary(), FontWeight::SEMI_BOLD)
        .text_wrapping(TextWrapping::Wrap)
}

fn details(text: &str, palette: &Palette) -> View {
    label(text, 12.5, palette.secondary(), FontWeight::NORMAL)
        .text_wrapping(TextWrapping::Wrap)
        .into()
}
