use super::*;
use crate::app_lock::{AppLockConfig, ChangePasscodeOutcome, PasscodeMode, VerifyOutcome};
use zeroize::Zeroizing;

#[derive(Default)]
pub(super) struct LockSettings {
    pub(super) current: Zeroizing<String>,
    pub(super) replacement: Zeroizing<String>,
    pub(super) confirmation: Zeroizing<String>,
    pub(super) custom: bool,
}

#[derive(Clone)]
pub(in crate::winui) enum LockSettingsAction {
    Current(Zeroizing<String>),
    Replacement(Zeroizing<String>),
    Confirmation(Zeroizing<String>),
    Mode(Option<usize>),
    Idle(Option<usize>),
    LockOnSleep(bool),
    HideNotifications(bool),
    SavePasscode,
    Disable,
    LockNow,
}

impl WinUiApp {
    pub(super) fn reset_lock_settings(&mut self) {
        self.lock_settings = LockSettings {
            custom: self.app_lock_config.mode == PasscodeMode::Custom,
            ..Default::default()
        };
    }

    pub(super) fn lock_now(&mut self) {
        if self.app_locked
            || (!self.is_logged_in && self.saved_accounts.is_empty())
            || !self.app_lock_config.enabled
        {
            return;
        }
        self.app_locked = true;
        self.clear_reaction_burst();
        self.invalidate_attachment_input();
        self.stop_voice();
        self.clear_call_frames();
        self.close_media_window();
        self.media.pending_image_copy = None;
        self.hovered_message_actions = None;
        self.focused_message_actions = None;
        self.elevated_transcript_row = None;
        self.active_message_popup_host = None;
        self.pinned_expanded = false;
        self.close_chat_tools_editor();
        self.clear_message_search();
        self.close_profile();
        self.settings_open = false;
        self.logout_confirm_open = false;
        self.wipe_confirm_open = false;
        self.pending_delete_message = None;
        self.pending_recall_message = None;
        self.lock_input.clear();
        self.lock_message.clear();
        self.reset_lock_settings();
    }

    pub(super) fn confirm_lock_reset(&mut self, result: ContentDialogResult) {
        if !std::mem::take(&mut self.lock_reset_open) || result != ContentDialogResult::Primary {
            return;
        }
        self.lock_reset_pending = Self::send_worker(WorkerCmd::ForgetLockAndSignOutAll);
        if !self.lock_reset_pending {
            self.lock_message = "Không thể gửi yêu cầu đặt lại khóa.".into();
        }
    }

    pub(super) fn finish_lock_reset(&mut self) {
        self.lock_reset_pending = false;
        if crate::account_manager::has_any_saved_credentials()
            || !matches!(AppLockConfig::load_default(), Ok(None))
        {
            self.lock_message =
                "Không thể xóa hết thông tin đăng nhập. Hãy kiểm tra quyền ghi dữ liệu và thử lại."
                    .into();
            return;
        }
        self.app_lock_config = AppLockConfig::default();
        self.app_locked = false;
        self.lock_corrupted = false;
        self.lock_input.clear();
        self.lock_message.clear();
        self.reset_after_logout();
        self.set_banner(
            BannerKind::Info,
            "Đã đặt lại khóa và đăng xuất khỏi mọi tài khoản.",
        );
    }

    pub(super) fn update_lock_settings(&mut self, action: LockSettingsAction) {
        use LockSettingsAction as Action;
        if matches!(action, Action::LockNow) {
            self.lock_now();
            return;
        }
        if !self.is_logged_in || !self.settings_open || self.app_locked {
            return;
        }

        let mut next = self.app_lock_config.clone();
        match action {
            Action::Current(value) => self.lock_settings.current = value,
            Action::Replacement(value) => self.lock_settings.replacement = value,
            Action::Confirmation(value) => self.lock_settings.confirmation = value,
            Action::Mode(Some(index)) => self.lock_settings.custom = index == 1,
            Action::Idle(Some(index)) => {
                if let Some(seconds) = crate::app_lock::IDLE_PRESETS_SECS.get(index) {
                    next.idle_timeout_secs = *seconds;
                }
            }
            Action::LockOnSleep(value) => next.lock_on_sleep = value,
            Action::HideNotifications(value) => next.hide_notifications_when_locked = value,
            Action::SavePasscode => {
                self.save_lock_passcode(next);
                return;
            }
            Action::Disable if next.enabled => {
                let current = std::mem::take(&mut self.lock_settings.current);
                let outcome = next.verify_attempt(&current, now_unix());
                if outcome == VerifyOutcome::Unlocked {
                    if AppLockConfig::remove_default().is_ok() {
                        self.app_lock_config = AppLockConfig::default();
                        self.reset_lock_settings();
                        self.set_banner(BannerKind::Success, "Đã tắt khóa ứng dụng.");
                    } else {
                        self.set_banner(BannerKind::Error, "Không thể xóa cấu hình khóa ứng dụng.");
                    }
                } else {
                    self.persist_lock_attempt(next);
                    self.show_lock_verification_error(outcome);
                }
                return;
            }
            _ => return,
        }
        if next.enabled {
            self.persist_lock_config(next);
        }
    }

    fn save_lock_passcode(&mut self, mut next: AppLockConfig) {
        let LockSettings {
            current,
            replacement,
            confirmation,
            custom,
        } = std::mem::take(&mut self.lock_settings);
        self.lock_settings.custom = custom;
        if !crate::app_lock::constant_time_eq(replacement.as_bytes(), confirmation.as_bytes()) {
            self.set_banner(BannerKind::Error, "Mã xác nhận không trùng khớp.");
            return;
        }
        let mode = if custom {
            PasscodeMode::Custom
        } else {
            PasscodeMode::Pin4
        };
        if next.enabled {
            match next.change_passcode(&current, mode, &replacement, now_unix()) {
                Ok(ChangePasscodeOutcome::Changed) => {}
                Ok(ChangePasscodeOutcome::InvalidNew(reason)) => {
                    self.persist_lock_attempt(next);
                    self.set_banner(BannerKind::Error, reason);
                    return;
                }
                Ok(ChangePasscodeOutcome::VerifyFailed(outcome)) => {
                    self.persist_lock_attempt(next);
                    self.show_lock_verification_error(outcome);
                    return;
                }
                Err(error) => {
                    self.persist_lock_attempt(next);
                    self.set_banner(BannerKind::Error, error.to_string());
                    return;
                }
            }
        } else {
            match AppLockConfig::create_enabled(mode, &replacement) {
                Ok(config) => next = config,
                Err(error) => {
                    self.set_banner(BannerKind::Error, error.to_string());
                    return;
                }
            }
        }
        if self.persist_lock_config(next) {
            self.last_activity.set(Instant::now());
            self.set_banner(BannerKind::Success, "Đã lưu mã khóa ứng dụng.");
        }
    }

    fn persist_lock_config(&mut self, next: AppLockConfig) -> bool {
        if next == self.app_lock_config {
            return true;
        }
        if next.save_default().is_err() {
            self.set_banner(BannerKind::Error, "Không thể lưu cấu hình khóa ứng dụng.");
            return false;
        }
        self.app_lock_config = next;
        true
    }

    fn persist_lock_attempt(&mut self, next: AppLockConfig) {
        self.app_lock_config.failed_attempts = next.failed_attempts;
        self.app_lock_config.lockout_until_unix = next.lockout_until_unix;
        if let Err(error) = self.app_lock_config.save_default() {
            crate::logger::log_error("winui::app_lock", &error.to_string());
        }
    }

    fn show_lock_verification_error(&mut self, outcome: VerifyOutcome) {
        let message = match outcome {
            VerifyOutcome::Unlocked => return,
            VerifyOutcome::Wrong { remaining_attempts } => {
                format!("Mã hiện tại không đúng. Bạn còn {remaining_attempts} lần thử.")
            }
            VerifyOutcome::LockedOut { remaining_secs } => {
                format!("Đã tạm khóa. Vui lòng thử lại sau {remaining_secs} giây.")
            }
        };
        self.set_banner(BannerKind::Error, message);
    }
}
