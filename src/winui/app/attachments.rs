use super::*;
use crate::gui::attachments::{
    self, PreparedAttachment, PreparedBatch, UploadProgress, MAX_PENDING_ATTACHMENTS,
};

pub(super) struct ActiveUpload {
    pub(super) thread_id: String,
    pub(super) progress: UploadProgress,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::winui) enum DropZone {
    QuickSend,
    Preview,
}

impl DropZone {
    fn title(self) -> &'static str {
        match self {
            Self::QuickSend => "Gửi nhanh",
            Self::Preview => "Xem trước",
        }
    }

    fn instruction(self) -> &'static str {
        match self {
            Self::QuickSend => "Thả tệp hoặc ảnh vào đây để gửi nhanh",
            Self::Preview => "Thả tệp hoặc ảnh vào đây để xem trước khi gửi",
        }
    }
}

#[derive(Clone)]
pub(in crate::winui) struct PendingFile {
    pub(super) path: PathBuf,
    pub(super) preview: Option<EncodedImage>,
}

impl From<PreparedAttachment> for PendingFile {
    fn from(item: PreparedAttachment) -> Self {
        Self {
            path: item.path,
            preview: item
                .preview
                .and_then(|(_, _, image)| super::super::util::color_image_to_png(&image)),
        }
    }
}

#[derive(Clone)]
pub(in crate::winui) enum InputResult {
    Files(Vec<PendingFile>, usize),
    ClipboardImage(Option<PendingFile>),
}

impl WinUiApp {
    pub(super) fn send_attachments(
        &mut self,
        thread_id: String,
        is_group: bool,
        paths: Vec<PathBuf>,
        caption: String,
    ) -> bool {
        let Some(first) = paths.first() else {
            return false;
        };
        let upload = ActiveUpload {
            progress: UploadProgress {
                file_name: first
                    .file_name()
                    .and_then(|name| name.to_str())
                    .unwrap_or("tệp")
                    .into(),
                file_number: 1,
                file_count: paths.len(),
                confirmed_bytes: 0,
                total_bytes: 0,
            },
            thread_id,
        };
        let batch_id = crate::chat::next_client_message_id();
        if !Self::send_worker(WorkerCmd::SendAttachments {
            to_id: upload.thread_id.clone(),
            is_group,
            paths: paths.clone(),
            caption,
            original_hd: self.composer_tools.send_hd_original,
            upload_batch_id: Some(batch_id),
        }) {
            self.set_banner(BannerKind::Error, "Không thể gửi tệp đính kèm lúc này.");
            return false;
        }
        self.media.remember_sent_files(&paths);
        self.attachment_uploads.insert(batch_id, upload);
        true
    }

    pub(super) fn reset_attachment_input(&mut self) {
        self.pending_attachments.clear();
        self.invalidate_attachment_input();
    }

    pub(super) fn invalidate_attachment_input(&mut self) {
        self.attachment_drag = None;
        self.attachment_revision = self.attachment_revision.wrapping_add(1);
    }

    fn can_accept_attachment_input(&self) -> bool {
        self.transcript_wheel_active.get() && self.selected_thread().is_some()
    }

    pub(super) fn attachment_drag_changed(&mut self, zone: DropZone, active: bool) {
        if active && self.can_accept_attachment_input() {
            self.attachment_drag = Some(zone);
        } else if self.attachment_drag == Some(zone) {
            self.attachment_drag = None;
        }
    }

    pub(super) fn accept_attachment_drop(
        &mut self,
        zone: DropZone,
        revision: u64,
        data: DroppedData,
        context: &ComponentContext<Self>,
    ) {
        self.attachment_drag = None;
        if revision != self.attachment_revision || !self.can_accept_attachment_input() {
            return;
        }
        let DroppedData::StorageItems(items) = data else {
            return;
        };
        context.spawn_background(move |_| {
            let mut seen = HashSet::new();
            let mut paths = Vec::new();
            let mut truncated = 0;
            for item in items {
                let path = PathBuf::from(item.path);
                if path.is_file() && seen.insert(path.clone()) {
                    if paths.len() == MAX_PENDING_ATTACHMENTS {
                        truncated += 1;
                    } else {
                        paths.push(path);
                    }
                }
            }
            let files = if zone == DropZone::Preview {
                paths
                    .into_iter()
                    .map(attachments::prepare_one)
                    .map(PendingFile::from)
                    .collect()
            } else {
                paths
                    .into_iter()
                    .map(|path| PendingFile {
                        path,
                        preview: None,
                    })
                    .collect()
            };
            Message::AttachmentInputReady(zone, revision, InputResult::Files(files, truncated))
        });
    }

    pub(super) fn paste_attachment_image(&mut self, context: &ComponentContext<Self>) {
        if !self.can_accept_attachment_input() {
            return;
        }
        if self.pending_attachments.len() >= MAX_PENDING_ATTACHMENTS {
            self.warn_attachment_limit(1);
            return;
        }
        self.focus_reply_composer = true;
        let revision = self.attachment_revision;
        let directory = crate::account_manager::media_cache_dir_for(&self.user_uin);
        context.spawn_background(move |_| {
            let clipboard_files: Vec<PathBuf> = crate::gui::attachments::read_clipboard_file_list()
                .into_iter()
                .filter(|path| path.is_file())
                .collect();
            if !clipboard_files.is_empty() {
                let files = clipboard_files
                    .into_iter()
                    .map(attachments::prepare_one)
                    .map(PendingFile::from)
                    .collect();
                return Message::AttachmentInputReady(
                    DropZone::Preview,
                    revision,
                    InputResult::Files(files, 0),
                );
            }
            let file = crate::gui::messages::read_windows_clipboard_image_to_png(&directory).map(
                |(path, width, height, image)| {
                    PendingFile::from(PreparedAttachment {
                        path,
                        preview: Some((width, height, image)),
                    })
                },
            );
            Message::AttachmentInputReady(
                DropZone::Preview,
                revision,
                InputResult::ClipboardImage(file),
            )
        });
    }

    pub(super) fn finish_attachment_input(
        &mut self,
        zone: DropZone,
        revision: u64,
        result: InputResult,
    ) {
        if revision != self.attachment_revision || !self.can_accept_attachment_input() {
            if let InputResult::ClipboardImage(Some(file)) = result {
                let _ = std::fs::remove_file(file.path);
            }
            return;
        }
        let (files, truncated) = match result {
            InputResult::Files(files, _) if files.is_empty() => {
                self.set_banner(BannerKind::Warning, "Không có tệp hoặc ảnh để đính kèm.");
                return;
            }
            InputResult::Files(files, truncated) => (files, truncated),
            InputResult::ClipboardImage(Some(file)) => {
                if self.pending_attachments.len() >= MAX_PENDING_ATTACHMENTS {
                    let _ = std::fs::remove_file(file.path);
                    self.warn_attachment_limit(1);
                    return;
                }
                (vec![file], 0)
            }
            InputResult::ClipboardImage(None) => {
                self.set_banner(BannerKind::Warning, "Không đọc được ảnh từ bảng tạm.");
                return;
            }
        };
        match zone {
            DropZone::Preview => self.queue_attachments(files, truncated),
            DropZone::QuickSend => {
                let Some(thread) = self.selected_thread() else {
                    return;
                };
                let paths: Vec<PathBuf> = files.into_iter().map(|file| file.path).collect();
                if self.send_attachments(thread.id.clone(), thread.is_group, paths, String::new()) {
                    self.warn_attachment_limit(truncated);
                }
            }
        }
    }

    pub(super) fn queue_attachments(&mut self, files: Vec<PendingFile>, mut truncated: usize) {
        for file in files {
            if self
                .pending_attachments
                .iter()
                .any(|pending| pending.path == file.path)
            {
                continue;
            }
            if self.pending_attachments.len() >= MAX_PENDING_ATTACHMENTS {
                truncated += 1;
            } else {
                self.pending_attachments.push(file);
            }
        }
        self.focus_reply_composer = true;
        self.warn_attachment_limit(truncated);
    }

    fn warn_attachment_limit(&mut self, truncated: usize) {
        if truncated > 0 {
            self.set_banner(
                BannerKind::Warning,
                format!("Đã bỏ qua {truncated} tệp vì vượt quá giới hạn đính kèm."),
            );
        }
    }

    pub(super) fn attachment_drop_target(
        &self,
        zone: DropZone,
        content: View,
        palette: &Palette,
        context: &mut ViewContext<Self>,
    ) -> Border {
        if !self.can_accept_attachment_input() {
            return Border::new().content(Grid::new().keyed_children([keyed("drop-content", content)]));
        }
        let revision = self.attachment_revision;
        let mut children = vec![keyed("drop-content", content)];
        if let Some(active) = self.attachment_drag {
            let highlighted = active == zone;
            let background = match (palette.is_dark, highlighted) {
                (true, true) => Color::argb(225, 3, 24, 53),
                (true, false) => Color::argb(227, 0, 0, 0),
                (false, true) => Color::argb(235, 226, 240, 255),
                (false, false) => Color::argb(235, 249, 251, 254),
            };
            let title_color = if highlighted {
                palette.link
            } else {
                palette.text_secondary
            };
            children.push(keyed(
                "drop-overlay",
                Border::new()
                    .is_hit_test_visible(false)
                    .margin(Thickness::uniform(5.0))
                    .corner_radius(8.0)
                    .background(background)
                    .border_brush(title_color)
                    .border_thickness(1.0)
                    .content(
                        StackPanel::new()
                            .spacing(5.0)
                            .horizontal_alignment(HorizontalAlignment::Center)
                            .vertical_alignment(VerticalAlignment::Center)
                            .children((
                                views::label(
                                    zone.title(),
                                    16.0,
                                    Brush::Solid(title_color),
                                    FontWeight::SEMI_BOLD,
                                )
                                .text_alignment(TextAlignment::Center),
                                views::label(
                                    zone.instruction(),
                                    12.5,
                                    palette.secondary(),
                                    FontWeight::NORMAL,
                                )
                                .text_alignment(TextAlignment::Center),
                            )),
                    ),
            ));
        }
        Border::new()
            .background(Color::transparent())
            .drop_policy(
                DragDropPolicy::new().storage_items(
                    DragDropAction::new(DragDropOperation::Copy).caption(zone.title()),
                ),
            )
            .on_drag_enter(context.callback(move |kind| {
                Message::AttachmentDrag(zone, kind == DragKind::StorageItems)
            }))
            // Negotiate the copy operation on DragOver as well as DragEnter.
            .on_drag_over(|_: DragKind| {})
            .on_drag_leave(context.message(Message::AttachmentDrag(zone, false)))
            .on_drop(context.callback(move |data| Message::AttachmentDrop(zone, revision, data)))
            .content(Grid::new().keyed_children(children))
    }
}

pub(super) fn prepared_files(batch: PreparedBatch) -> WorkerEvent {
    WorkerEvent::AttachmentsPrepared {
        files: batch.items.into_iter().map(PendingFile::from).collect(),
        truncated: batch.truncated,
    }
}
