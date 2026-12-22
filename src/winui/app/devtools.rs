use windows_reactor::*;

use crate::winui::util::Palette;

use super::assets::{self, ZaloIcon};
use super::views::{label, zalo_danger_button, zalo_neutral_button, zalo_primary_button};
use super::{BannerKind, Message, WinUiApp};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::winui) enum Tab {
    #[default]
    Logs,
    Scanner,
    Crypto,
}

#[derive(Clone)]
pub(in crate::winui) enum Action {
    SelectTab(Tab),
    ClearLogs,
    RunScanner,
}

#[derive(Default)]
pub(super) struct State {
    pub(super) tab: Tab,
    pub(super) findings: Vec<crate::logger::ScanFinding>,
    pub(super) scanned: bool,
}

impl WinUiApp {
    pub(super) fn update_devtools(&mut self, action: Action) {
        if !self.dev_mode {
            return;
        }
        match action {
            Action::SelectTab(tab) => {
                self.devtools.tab = tab;
                if tab == Tab::Scanner && !self.devtools.scanned {
                    self.devtools.findings = crate::logger::scan_logs();
                    self.devtools.scanned = true;
                }
            }
            Action::ClearLogs => {
                crate::logger::clear_entries();
                self.set_banner(BannerKind::Info, "Đã xóa nhật ký phiên hiện tại.");
            }
            Action::RunScanner => {
                self.devtools.findings = crate::logger::scan_logs();
                self.devtools.scanned = true;
            }
        }
    }

    pub(super) fn render_devtools(
        &self,
        palette: &Palette,
        context: &mut ViewContext<Self>,
    ) -> View {
        let header = super::views::workspace_header("Công cụ nhà phát triển", None, palette);
        let tab = self.devtools.tab;
        let tbtn = |t: Tab, title: &str, ctx: &mut ViewContext<Self>| -> View {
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
                        .resource_overrides(super::views::zalo_subtle_resources(palette))
                        .padding(Thickness::new(10.0, 5.0, 10.0, 5.0))
                        .on_click(ctx.message(Message::DevTools(Action::SelectTab(t))))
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
        let mut items: Vec<View> = vec![StackPanel::new()
            .orientation(Orientation::Horizontal)
            .spacing(6.0)
            .children([
                tbtn(Tab::Logs, "Logs", context),
                tbtn(Tab::Scanner, "Scanner", context),
                tbtn(Tab::Crypto, "Crypto (chỉ chẩn đoán)", context),
            ])
            .into()];
        match tab {
            Tab::Logs => {
                let entries = crate::logger::get_entries();
                items.push(
                    Grid::new()
                        .columns([GridLength::STAR, GridLength::Auto])
                        .children((
                            label(
                                &format!("{} dòng nhật ký gần nhất", entries.len()),
                                12.5,
                                palette.secondary(),
                                FontWeight::NORMAL,
                            )
                            .vertical_alignment(VerticalAlignment::Center),
                            zalo_danger_button("Xóa logs", palette, true)
                                .grid_column(1)
                                .on_click(context.message(Message::DevTools(Action::ClearLogs))),
                        ))
                        .into(),
                );
                let log_rows: Vec<View> = entries
                    .iter()
                    .rev()
                    .take(120)
                    .map(|entry| {
                        let status_txt = entry
                            .status
                            .map(|s| s.to_string())
                            .unwrap_or_else(|| "-".to_owned());
                        label(
                            &format!(
                                "[{}] {} {} ({} · {}ms)",
                                entry.timestamp,
                                entry.method,
                                entry.url,
                                status_txt,
                                entry.latency_ms
                            ),
                            11.5,
                            if entry.is_error {
                                palette.danger_brush()
                            } else {
                                palette.primary()
                            },
                            FontWeight::NORMAL,
                        )
                        .font_family("Consolas")
                        .text_wrapping(TextWrapping::Wrap)
                        .is_text_selection_enabled(true)
                        .into()
                    })
                    .collect();
                items.push(
                    Border::new()
                        .background(palette.header())
                        .border_brush(palette.border_brush())
                        .border_thickness(1.0)
                        .corner_radius(8.0)
                        .padding(Thickness::uniform(10.0))
                        .content(if log_rows.is_empty() {
                            View::from(label(
                                "Chưa có dòng log nào.",
                                12.5,
                                palette.secondary(),
                                FontWeight::NORMAL,
                            ))
                        } else {
                            StackPanel::new().spacing(4.0).children(log_rows).into()
                        })
                        .into(),
                );
            }
            Tab::Scanner => {
                items.push(
                    zalo_primary_button("Quét nhật ký ngay", palette)
                        .horizontal_alignment(HorizontalAlignment::Left)
                        .on_click(context.message(Message::DevTools(Action::RunScanner)))
                        .into(),
                );
                if self.devtools.findings.is_empty() {
                    items.push(
                        Border::new()
                            .background(palette.header())
                            .border_brush(palette.border_subtle_brush())
                            .border_thickness(1.0)
                            .corner_radius(8.0)
                            .padding(Thickness::uniform(14.0))
                            .content(label(
                                if self.devtools.scanned {
                                    "Không phát hiện cảnh báo bất thường."
                                } else {
                                    "Nhấn “Quét nhật ký ngay” để kiểm tra log."
                                },
                                12.5,
                                palette.secondary(),
                                FontWeight::NORMAL,
                            ))
                            .into(),
                    );
                } else {
                    for f in self.devtools.findings.iter().take(60) {
                        let lvl = match f.level {
                            crate::logger::FindingLevel::Info => "INFO",
                            crate::logger::FindingLevel::Warning => "WARN",
                            crate::logger::FindingLevel::Critical => "CRIT",
                        };
                        items.push(
                            Border::new()
                                .background(palette.header())
                                .border_brush(palette.border_subtle_brush())
                                .border_thickness(1.0)
                                .corner_radius(8.0)
                                .padding(Thickness::uniform(10.0))
                                .content(StackPanel::new().spacing(3.0).children((
                                    label(
                                        &format!("[{lvl}] {}", f.title),
                                        12.0,
                                        palette.primary(),
                                        FontWeight::SEMI_BOLD,
                                    ),
                                    label(
                                        &format!("{} — {}", f.detail, f.suggestion),
                                        11.5,
                                        palette.secondary(),
                                        FontWeight::NORMAL,
                                    )
                                    .text_wrapping(TextWrapping::Wrap),
                                )))
                                .into(),
                        );
                    }
                }
            }
            Tab::Crypto => {
                let e2ee_threads = self
                    .threads
                    .iter()
                    .filter(|t| {
                        crate::e2ee_manager::E2eeManager::global().is_peer_e2ee_enabled(&t.id)
                    })
                    .count();
                let mut rows: Vec<View> = vec![
                    Grid::new()
                        .columns([GridLength::Auto, GridLength::STAR])
                        .column_spacing(8.0)
                        .children((
                            assets::zalo_icon(ZaloIcon::Security, palette.link, 18.0),
                            label(
                                "Chẩn đoán mật mã (không hiển thị khóa hoặc mã bí mật)",
                                13.5,
                                palette.primary(),
                                FontWeight::SEMI_BOLD,
                            )
                            .grid_column(1)
                            .vertical_alignment(VerticalAlignment::Center),
                        ))
                        .into(),
                    label(
                        &format!("Phiên bản ứng dụng: {}", env!("CARGO_PKG_VERSION")),
                        12.5,
                        palette.secondary(),
                        FontWeight::NORMAL,
                    )
                    .into(),
                    label(
                        &format!("Trạng thái đăng nhập: {}", if self.is_logged_in { "Đang hoạt động" } else { "Chưa đăng nhập" }),
                        12.5,
                        palette.secondary(),
                        FontWeight::NORMAL,
                    )
                    .into(),
                    label(
                        &format!("Số hội thoại đã nạp: {} · Hội thoại E2EE: {}", self.threads.len(), e2ee_threads),
                        12.5,
                        palette.secondary(),
                        FontWeight::NORMAL,
                    )
                    .into(),
                    label(
                        &format!("Khóa ứng dụng (App Lock): {}", if self.app_lock_config.enabled { "Đã bật" } else { "Đang tắt" }),
                        12.5,
                        palette.secondary(),
                        FontWeight::NORMAL,
                    )
                    .into(),
                    label(
                        &format!("PIN trò chuyện ẩn: {}", if self.settings.has_hidden_chat_pin() { "Đã thiết lập" } else { "Chưa thiết lập" }),
                        12.5,
                        palette.secondary(),
                        FontWeight::NORMAL,
                    )
                    .into(),
                    label(
                        "Ghi chú bảo mật: Cookies, token phiên, khóa mã hóa và IMEI không bao giờ được hiển thị hoặc ghi ra nhật ký.",
                        12.0,
                        palette.secondary(),
                        FontWeight::NORMAL,
                    )
                    .text_wrapping(TextWrapping::Wrap)
                    .into(),
                ];
                let _ = &mut rows;
                items.push(
                    Border::new()
                        .background(palette.header())
                        .border_brush(palette.border_brush())
                        .border_thickness(1.0)
                        .corner_radius(8.0)
                        .padding(Thickness::uniform(14.0))
                        .content(StackPanel::new().spacing(6.0).children(rows))
                        .into(),
                );
                items.push(
                    zalo_neutral_button("Quay lại Chat", palette)
                        .horizontal_alignment(HorizontalAlignment::Left)
                        .on_click(
                            context.message(Message::WorkspaceSelected(
                                super::social::Workspace::Chat,
                            )),
                        )
                        .into(),
                );
            }
        }
        let col_width =
            crate::winui::workspace_content_column_width(self.main_pane_width(), 820.0);
        Grid::new()
            .rows([GridLength::Auto, GridLength::STAR])
            .children((
                header,
                Border::new()
                    .grid_row(1)
                    .content(super::views::workspace_scroll(items, 12.0, col_width)),
            ))
            .into()
    }
}
