use super::views::{
    label, render_thread_avatar_view, workspace_header, workspace_scroll, zalo_neutral_button,
    zalo_primary_button, zalo_subtle_resources, ThreadAvatarStyle,
};
use super::*;
use crate::store::{parse_search_query, SearchQuery, StoredMessage};
use windows_reactor::{KeyEventInfo, RoutedCallback, VirtualKey};

pub(super) type SearchResult = Result<Vec<StoredMessage>, String>;

#[derive(Default)]
pub(super) struct State {
    query: String,
    thread: Option<String>,
    request_id: u64,
    loading: bool,
    result: Option<SearchResult>,
}

#[derive(Clone)]
pub(in crate::winui) enum Action {
    OpenThreadSearch(String),
    AllThreads,
    ChangeQuery(String),
    Submit,
    OpenConversation(String),
}

impl WinUiApp {
    pub(super) fn clear_message_search(&mut self) {
        self.message_search = State {
            request_id: self.message_search.request_id.wrapping_add(1),
            ..State::default()
        };
    }

    fn searchable_thread(&self, id: &str) -> Option<&Thread> {
        self.threads.iter().find(|thread| {
            thread.id == id
                && !thread.presentation.hidden
                && !self.settings.hidden_threads.contains(id)
        })
    }

    pub(super) fn update_message_search(&mut self, action: Action) {
        if self.app_locked || !self.is_current_account(&self.user_uin, self.active_account_epoch) {
            return;
        }
        match action {
            Action::OpenThreadSearch(id) => {
                if self.searchable_thread(&id).is_some() {
                    self.clear_message_search();
                    self.message_search.thread = Some(id);
                    self.select_workspace(social::Workspace::Search);
                }
            }
            Action::AllThreads => self.clear_message_search(),
            Action::ChangeQuery(value) => {
                if value != self.message_search.query {
                    self.message_search.query = value;
                    self.message_search.request_id = self.message_search.request_id.wrapping_add(1);
                    self.message_search.loading = false;
                    self.message_search.result = None;
                }
            }
            Action::OpenConversation(id) => {
                if self.searchable_thread(&id).is_some() {
                    self.select_workspace(social::Workspace::Chat);
                    self.open_thread(id);
                }
            }
            Action::Submit => {
                let mut query = parse_search_query(self.message_search.query.trim());
                if self.message_search.loading || query == SearchQuery::default() {
                    return;
                }
                if let Some(id) = &self.message_search.thread {
                    if self.searchable_thread(id).is_none() {
                        return;
                    }
                    query.in_thread = Some(id.clone());
                }
                let state = &mut self.message_search;
                state.request_id = state.request_id.wrapping_add(1);
                state.result = None;
                state.loading = Self::send_worker(WorkerCmd::WinUiMessageSearch {
                    uin: self.user_uin.clone(),
                    epoch: self.active_account_epoch,
                    request_id: state.request_id,
                    query,
                });
                if !state.loading {
                    state.result = Some(Err("Không thể tìm kiếm tin nhắn.".into()));
                }
            }
        }
    }

    pub(super) fn finish_message_search(&mut self, request_id: u64, result: SearchResult) {
        if !self.app_locked && request_id == self.message_search.request_id {
            self.message_search.loading = false;
            self.message_search.result = Some(result);
        }
    }

    pub(super) fn render_message_search(
        &self,
        palette: &Palette,
        context: &mut ViewContext<Self>,
    ) -> View {
        let state = &self.message_search;
        let scope_action = state.thread.as_ref().map(|_| {
            zalo_neutral_button("Tìm trong tất cả hội thoại", palette)
                .on_click(context.message(Message::MessageSearch(Action::AllThreads)))
                .into()
        });
        let header = workspace_header("Tìm tin nhắn", scope_action, palette);
        let mut rows: Vec<View> = Vec::new();
        if let Some(id) = &state.thread {
            if let Some(thread) = self.searchable_thread(id) {
                rows.push(
                    label(
                        &format!("Đang tìm trong: {}", thread.name),
                        14.0,
                        palette.primary(),
                        FontWeight::SEMI_BOLD,
                    )
                    .into(),
                );
            }
        }
        let search_sender = context.sender();
        let search_input = Border::new()
            .on_preview_key_down(RoutedCallback::new(move |info: KeyEventInfo| {
                if info.key == VirtualKey::ENTER {
                    let _ = search_sender.send(Message::MessageSearch(Action::Submit));
                    return true;
                }
                false
            }))
            .content(
                TextBox::new()
                    .automation_name("Nội dung tìm kiếm")
                    .placeholder_text("Nhập từ khóa rồi nhấn Enter...")
                    .text(&state.query)
                    .on_text_changed(context.callback(|value: Rc<str>| {
                        Message::MessageSearch(Action::ChangeQuery(value.to_string()))
                    })),
            );
        rows.push(
            Grid::new()
                .columns([GridLength::STAR, GridLength::Auto])
                .column_spacing(8.0)
                .children((
                    search_input,
                    zalo_primary_button("Tìm kiếm", palette)
                        .grid_column(1)
                        .vertical_alignment(VerticalAlignment::Stretch)
                        .is_enabled(!state.loading && !state.query.trim().is_empty())
                        .on_click(context.message(Message::MessageSearch(Action::Submit))),
                ))
                .into(),
        );
        let hint = |text| {
            label(text, 12.5, palette.secondary(), FontWeight::NORMAL)
                .text_wrapping(TextWrapping::Wrap)
        };
        rows.push(
            hint("Chỉ tìm trong lịch sử đã lưu trên thiết bị. Ví dụ: has:image, from:An, after:2025-01-01.")
                .into(),
        );
        if state.loading {
            rows.push(
                ProgressBar::new()
                    .is_indeterminate(true)
                    .automation_name("Đang tìm tin nhắn")
                    .into(),
            );
        }
        match &state.result {
            Some(Ok(results)) => {
                let mut hits = results
                    .iter()
                    .filter_map(|message| {
                        self.searchable_thread(&message.thread_id)
                            .map(|thread| (thread, message))
                    })
                    .peekable();
                if hits.peek().is_none() {
                    rows.push(
                        StackPanel::new()
                            .spacing(8.0)
                            .horizontal_alignment(HorizontalAlignment::Center)
                            .margin(Thickness::new(0.0, 28.0, 0.0, 0.0))
                            .children((
                                Border::new()
                                    .horizontal_alignment(HorizontalAlignment::Center)
                                    .content(super::assets::search_keyword_empty_illustration(96.0)),
                                hint("Không tìm thấy tin nhắn phù hợp.")
                                    .horizontal_alignment(HorizontalAlignment::Center),
                            ))
                            .into(),
                    );
                }
                for (thread, message) in hits.take(100) {
                    let is_cloud = crate::chat::is_cloud_thread(thread, &self.user_uin);
                    let is_oa = crate::chat::is_oa_or_system_thread(thread);
                    let is_system_zalo = is_oa
                        && (thread.id == "0"
                            || thread.name.trim().eq_ignore_ascii_case("zalo")
                            || thread.name.trim().eq_ignore_ascii_case("zalo oa"));
                    let ava_key = Self::thread_avatar_key(thread);
                    let time_str = crate::clock::message_time(message.ts);
                    let card_content = Grid::new()
                        .columns([GridLength::Auto, GridLength::STAR])
                        .column_spacing(12.0)
                        .children((
                            Border::new()
                                .vertical_alignment(VerticalAlignment::Top)
                                .content(render_thread_avatar_view(
                                    ava_key.as_deref().and_then(|k| self.images.get(k)),
                                    &thread.name,
                                    36.0,
                                    ThreadAvatarStyle {
                                        is_cloud,
                                        is_group: thread.is_group,
                                        is_system_zalo,
                                        is_oa,
                                    },
                                    palette,
                                )),
                            StackPanel::new()
                                .grid_column(1)
                                .spacing(4.0)
                                .children((
                                    Grid::new()
                                        .columns([GridLength::STAR, GridLength::Auto])
                                        .column_spacing(8.0)
                                        .children((
                                            label(
                                                &thread.name,
                                                13.5,
                                                palette.primary(),
                                                FontWeight::SEMI_BOLD,
                                            )
                                            .text_trimming(TextTrimming::CharacterEllipsis)
                                            .max_lines(1),
                                            label(
                                                &time_str,
                                                11.5,
                                                palette.secondary(),
                                                FontWeight::NORMAL,
                                            )
                                            .grid_column(1)
                                            .vertical_alignment(VerticalAlignment::Center),
                                        )),
                                    label(
                                        &crate::winui::util::truncate_chars(&message.text, 360),
                                        13.5,
                                        palette.primary(),
                                        FontWeight::NORMAL,
                                    )
                                    .text_wrapping(TextWrapping::Wrap),
                                )),
                        ));
                    rows.push(
                        Border::new()
                            .corner_radius(8.0)
                            .border_brush(palette.border_subtle_brush())
                            .border_thickness(1.0)
                            .background(palette.header())
                            .content(
                                Button::new()
                                    .style(ButtonStyle::Subtle)
                                    .resource_overrides(zalo_subtle_resources(palette))
                                    .horizontal_alignment(HorizontalAlignment::Stretch)
                                    .horizontal_content_alignment(HorizontalAlignment::Stretch)
                                    .padding(Thickness::uniform(12.0))
                                    .automation_name(format!("Mở hội thoại {}", thread.name))
                                    .on_click(context.message(Message::MessageSearch(
                                        Action::OpenConversation(thread.id.clone()),
                                    )))
                                    .content(card_content),
                            )
                            .into(),
                    );
                }
            }
            Some(Err(error)) => rows.push(hint(error).into()),
            None => rows.push(
                StackPanel::new()
                    .spacing(8.0)
                    .horizontal_alignment(HorizontalAlignment::Center)
                    .margin(Thickness::new(0.0, 28.0, 0.0, 0.0))
                    .children((
                        Border::new()
                            .horizontal_alignment(HorizontalAlignment::Center)
                            .content(super::assets::search_keyword_empty_illustration(96.0)),
                        hint("Nhập từ khóa để tìm tin nhắn trong lịch sử.")
                            .horizontal_alignment(HorizontalAlignment::Center),
                    ))
                    .into(),
            ),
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
}
