use super::*;
use crate::gui::winui_bridge as bridge;

pub(super) type ClipboardImage = (Vec<u8>, Vec<u8>);

#[derive(Clone, PartialEq)]
pub(super) struct PhotoFrame {
    pub(super) source_key: String,
    pub(super) image: Option<EncodedImage>,
    pub(super) is_hd: bool,
    pub(super) hd_loading: bool,
    pub(super) loading: bool,
    pub(super) natural_size: Option<(u32, u32)>,
    pub(super) can_copy: bool,
}

#[derive(Default)]
pub(super) struct Media {
    pub(super) voice: Option<crate::audio::VoicePlaybackHandle>,
    pub(super) voice_pending: Option<String>,
    pub(super) saving: HashSet<String>,
    pub(super) saved_files: HashMap<String, PathBuf>,
    pub(super) sent_local_files: HashMap<String, PathBuf>,
    pub(super) window: Option<super::media_window::Session>,
    pub(super) pending_image_copy: Option<Arc<()>>,
    folder_picker_open: bool,
}

impl Media {
    pub(super) fn remember_sent_files(&mut self, paths: &[PathBuf]) {
        for path in paths {
            let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            let clean = crate::storage_manager::sanitize_path_component(name);
            if !clean.is_empty() {
                self.sent_local_files
                    .insert(clean.to_lowercase(), path.clone());
            }
        }
    }

    pub(super) fn resolve_local_attachment_path(
        &self,
        msg: &ChatMessage,
        file_name: &str,
        download_dir: &str,
    ) -> Option<PathBuf> {
        if let Some((url, _)) = download_target(msg) {
            if let Some(path) = self.saved_files.get(&url) {
                if path.is_file() {
                    return Some(path.clone());
                }
            }
        }
        if msg.is_outgoing {
            let clean = crate::storage_manager::sanitize_path_component(file_name);
            if !clean.is_empty() {
                if let Some(path) = self.sent_local_files.get(&clean.to_lowercase()) {
                    if path.is_file() {
                        return Some(path.clone());
                    }
                }
            }
        }
        crate::winui::find_existing_local_attachment(
            &crate::storage_manager::resolve_user_download_dir_path(download_dir),
            file_name,
        )
    }
}

pub(super) fn photo_hd_candidates(msg: &ChatMessage) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    let mut push_url = |url: String| {
        let trimmed = url.trim();
        if trimmed.is_empty() {
            return;
        }
        let key = crate::gui::hd_cache_key(trimmed);
        if seen.insert(key.clone()) {
            out.push((key, trimmed.to_owned()));
        }
    };
    if let Some(full) = bridge::photo_download_url(msg) {
        push_url(full);
    }
    if let Some(link) = msg.link_url.as_deref() {
        let u = link.trim();
        if !u.is_empty()
            && (crate::chat::is_zalo_photo_cdn_url(u) || crate::chat::is_safe_external_image_url(u))
        {
            push_url(u.to_owned());
        }
    }
    if let Some(preview) = bridge::photo_url(msg) {
        push_url(preview);
    }
    out
}

pub(super) fn download_target(msg: &ChatMessage) -> Option<(String, String)> {
    let photo = bridge::photo_download_url(msg);
    let attachment = bridge::attachment_info(msg);
    let url = photo.or_else(|| {
        attachment.as_ref()?;
        bridge::attachment_url(msg).map(str::to_owned)
    })?;
    if !web_url(&url) && !url.starts_with("backup-media:") {
        return None;
    }
    Some((url, attachment.map_or_else(String::new, |(_, name)| name)))
}

pub(super) fn web_url(url: &str) -> bool {
    url.starts_with("https://") || url.starts_with("http://")
}

pub(super) fn image_copy_target(msg: &ChatMessage) -> Option<String> {
    bridge::photo_download_url(msg).filter(|url| {
        url.strip_prefix("backup-media:")
            .is_some_and(|id| !id.is_empty())
            || (web_url(url) && crate::chat::is_safe_external_image_url(url))
    })
}

impl WinUiApp {
    pub(super) fn copy_thread_photo(
        &mut self,
        thread_id: &str,
        msg_id: &str,
        context: &ComponentContext<Self>,
    ) {
        let Some(msg) = self
            .threads
            .iter()
            .find(|thread| thread.id == thread_id)
            .and_then(|thread| thread.messages.iter().find(|msg| msg.id == msg_id))
        else {
            return;
        };
        let Some(target) = image_copy_target(msg) else {
            return;
        };
        let preview = self.cached_copy_preview(msg);
        self.copy_chat_image(target, preview, context);
    }

    pub(super) fn cached_copy_preview(&self, msg: &ChatMessage) -> Option<EncodedImage> {
        self.resolve_open_photo_image(msg)
            .map(|(_, image, _)| image.clone())
    }

    pub(super) fn copy_chat_image(
        &mut self,
        target: String,
        preview: Option<EncodedImage>,
        context: &ComponentContext<Self>,
    ) {
        let epoch = self.active_account_epoch;
        if self.app_locked
            || !self.is_current_account(&self.user_uin, epoch)
            || self.media.pending_image_copy.is_some()
        {
            return;
        }
        let request = Arc::new(());
        let worker_request = Arc::clone(&request);
        let uin = self.user_uin.clone();
        let proxy_url = self.settings.proxy_url.clone();
        let scope = bridge::media_scope();
        let completion = context.completion();
        if std::thread::Builder::new()
            .name("winui-copy-image".into())
            .spawn(move || {
                let result = bridge::prepare_clipboard_image(&target, &uin, &proxy_url, &scope)
                    .or_else(|error| {
                        let Some(preview) = preview else {
                            return Err(error);
                        };
                        crate::clipboard_dib::encode_image_bytes_for_clipboard(preview.as_bytes())
                            .map_err(|err| err.to_string())
                    });
                let _ =
                    completion.complete(Message::ImageCopyPrepared(worker_request, epoch, result));
            })
            .is_ok()
        {
            self.media.pending_image_copy = Some(request);
            self.set_banner(BannerKind::Info, "Đang sao chép hình ảnh…");
        } else {
            self.set_banner(BannerKind::Error, "Không thể bắt đầu sao chép hình ảnh.");
        }
    }

    pub(super) fn finish_image_copy(
        &mut self,
        request: &Arc<()>,
        epoch: u64,
        result: Result<ClipboardImage, String>,
    ) {
        if !self
            .media
            .pending_image_copy
            .as_ref()
            .is_some_and(|pending| Arc::ptr_eq(pending, request))
        {
            return;
        }
        self.media.pending_image_copy = None;
        if self.app_locked || !self.is_current_account(&self.user_uin, epoch) {
            return;
        }
        let result = result
            .and_then(|(png, dib)| bridge::write_clipboard_image(self.shell.hwnd(), &png, &dib));
        match result {
            Ok(()) => self.set_banner(BannerKind::Success, "Đã sao chép hình ảnh."),
            Err(error) => self.set_banner(
                BannerKind::Error,
                format!("Không thể sao chép hình ảnh: {error}"),
            ),
        }
    }

    pub(super) fn resolve_open_photo_image(
        &self,
        msg: &ChatMessage,
    ) -> Option<(String, &EncodedImage, bool)> {
        let hd_candidates = photo_hd_candidates(msg);
        if let Some((key, img)) = hd_candidates
            .iter()
            .find_map(|(key, _)| self.images.get(key).map(|img| (key.clone(), img)))
        {
            return Some((key, img, true));
        }
        [bridge::photo_download_url(msg), bridge::photo_url(msg)]
            .into_iter()
            .flatten()
            .map(|url| crate::gui::thumb_cache_key(&url))
            .find_map(|key| self.images.get(&key).map(|img| (key, img, false)))
    }

    pub(super) fn request_photo_for_message(&mut self, msg: &ChatMessage) {
        let hd_target = photo_hd_candidates(msg)
            .into_iter()
            .find(|(key, _)| !self.failed_images.contains(key));
        let preview = bridge::photo_url(msg);
        if let Some((key, url)) = hd_target {
            self.request_image(key, url);
        }
        if let Some(url) = preview {
            let key = crate::gui::thumb_cache_key(&url);
            if !self.images.contains_key(&key) && !self.failed_images.contains(&key) {
                self.request_image(key, url);
            }
        }
    }

    pub(super) fn build_photo_frame(&self, msg: &ChatMessage) -> PhotoFrame {
        let hd_candidates = photo_hd_candidates(msg);
        let pending_any = hd_candidates
            .iter()
            .any(|(key, _)| self.pending_images.contains(key))
            || [bridge::photo_download_url(msg), bridge::photo_url(msg)]
                .into_iter()
                .flatten()
                .map(|url| crate::gui::thumb_cache_key(&url))
                .any(|key| self.pending_images.contains(&key));
        let resolved = self.resolve_open_photo_image(msg);
        let (source_key, image, is_hd, natural_size) = match resolved {
            Some((key, img, is_hd)) => {
                let dims = crate::winui::png_dimensions(img.as_bytes())
                    .or_else(|| msg.media_size.map(|[w, h]| (w, h)));
                (key, Some(img.clone()), is_hd, dims)
            }
            None => (
                msg.id.clone(),
                None,
                false,
                msg.media_size.map(|[w, h]| (w, h)),
            ),
        };
        let hd_loading = !is_hd
            && hd_candidates
                .iter()
                .any(|(key, _)| self.pending_images.contains(key));
        let loading = image.is_none() && pending_any;
        let can_copy =
            image_copy_target(msg).is_some() && self.media.pending_image_copy.is_none();
        PhotoFrame {
            source_key,
            image,
            is_hd,
            hd_loading,
            loading,
            natural_size,
            can_copy,
        }
    }

    pub(super) fn save_chat_media(&mut self, id: &str) {
        let Some(thread_id) = self.selected_thread_id.clone() else {
            return;
        };
        self.save_thread_media(&thread_id, id);
    }

    pub(super) fn save_thread_media(&mut self, thread_id: &str, msg_id: &str) {
        if self.app_locked {
            return;
        }
        let uin = self.user_uin.clone();
        let Some((url, file_name, cached_path)) = self
            .threads
            .iter()
            .find(|thread| thread.id == thread_id)
            .and_then(|thread| thread.messages.iter().find(|msg| msg.id == msg_id))
            .and_then(|msg| {
                let (url, file_name) = download_target(msg)?;
                let cached_path = super::video::cached_path(&uin, msg);
                Some((url, file_name, cached_path))
            })
        else {
            return;
        };
        if self.media.saving.insert(url.clone())
            && !Self::send_worker(WorkerCmd::SaveMedia {
                url: url.clone(),
                file_name,
                download_dir: self.settings.winui_download_dir().to_owned(),
                cached_path,
                backup_scope: bridge::media_scope(),
            })
        {
            self.media.saving.remove(&url);
            self.set_banner(BannerKind::Error, "Không thể bắt đầu tải tập tin.");
        }
    }

    pub(super) fn toggle_voice(&mut self, id: &str) {
        if self.app_locked || self.media.voice_pending.is_some() {
            return;
        }
        if let Some(voice) = self
            .media
            .voice
            .as_ref()
            .filter(|voice| voice.msg_id() == id)
        {
            voice.toggle_pause();
            return;
        }
        let Some(message) = self
            .selected_thread()
            .and_then(|thread| thread.messages.iter().find(|msg| msg.id == id))
            .filter(|msg| bridge::is_voice_message(msg))
        else {
            return;
        };
        let Some(url) = message.link_url.as_deref().filter(|url| web_url(url)) else {
            return;
        };
        let file_name = bridge::attachment_info(message).map_or_else(String::new, |(_, name)| name);
        let command = WorkerCmd::PlayVoice {
            url: url.to_owned(),
            file_name,
            msg_id: id.to_owned(),
            launch_external_on_error: false,
        };
        self.stop_voice();
        if Self::send_worker(command) {
            self.media.voice_pending = Some(id.to_owned());
        } else {
            self.set_banner(BannerKind::Error, "Không thể phát tin nhắn thoại.");
        }
    }

    pub(super) fn stop_voice(&mut self) {
        self.media.voice = None;
        self.media.voice_pending = None;
    }

    pub(super) fn open_download_folder(&mut self) {
        if self.app_locked {
            return;
        }
        let path = crate::storage_manager::resolve_user_download_dir_path(
            self.settings.winui_download_dir(),
        );
        if let Err(error) = crate::storage_manager::try_open_in_file_manager(&path) {
            self.set_banner(BannerKind::Error, error);
        }
    }

    pub(super) fn reveal_file_or_download_folder(&mut self, path: Option<PathBuf>) {
        if self.app_locked {
            return;
        }
        if let Some(file_path) = path.filter(|p| p.is_file()) {
            if let Err(error) = crate::storage_manager::try_reveal_in_file_manager(&file_path) {
                self.set_banner(BannerKind::Error, error);
            }
        } else {
            self.open_download_folder();
        }
    }

    pub(super) fn choose_download_folder(&mut self, context: &ComponentContext<Self>) {
        if self.app_locked || self.media.folder_picker_open {
            return;
        }
        let completion = context.completion();
        self.media.folder_picker_open = true;
        if std::thread::Builder::new()
            .name("winui-download-folder".into())
            .spawn(move || {
                let _ = completion
                    .complete(Message::DownloadFolderPicked(bridge::pick_download_folder()));
            })
            .is_err()
        {
            self.media.folder_picker_open = false;
            self.set_banner(BannerKind::Error, "Không thể mở hộp thoại chọn thư mục.");
        }
    }

    pub(super) fn finish_download_folder(&mut self, path: Option<PathBuf>) {
        self.media.folder_picker_open = false;
        if let Some(path) = path.filter(|_| !self.app_locked) {
            self.settings
                .winui_set_download_dir(path.to_string_lossy().into_owned());
            self.save_settings();
        }
    }
}
