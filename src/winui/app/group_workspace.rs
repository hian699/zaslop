use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use windows_reactor::*;

use crate::chat::{Thread, VanishSetting};
use crate::gui::WorkerCmd;
use crate::winui::util::Palette;

use super::assets::{self, ZaloIcon};
use super::views::{
    label, zalo_danger_button, zalo_icon_button, zalo_neutral_button, zalo_primary_button,
    zalo_subtle_resources, settings_combo,
};
use super::{BannerKind, Message, WinUiApp};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::winui) enum Section {
    Notes,
    Stats,
    Watch,
    Summary,
    Scripts,
}

#[derive(Clone)]
pub(in crate::winui) enum Action {
    ToggleSection(Section),
    NoteDraftChanged(String),
    SaveNote,
    WatchInputChanged(String),
    AddWatch,
    RemoveWatch(String),
    JumpWatch(String),
    RefreshStats,
    RunSummary,
    OpenNewScript,
    OpenTemplateScript(&'static str),
    EditScript(i64),
    CloseScriptEditor,
    ScriptNameChanged(String),
    ScriptTriggerSelected(String),
    ScriptArgChanged(String),
    ScriptCodeChanged(String),
    ScriptEnabledToggled(bool),
    SaveScript,
    DeleteScript(i64),
    ToggleScriptEnabled(i64, bool),
    RunScript(i64),
    ClearScriptLogs,
    NoteLoaded {
        thread_id: String,
        uin: String,
        note: String,
        watch: Vec<String>,
        error: Option<String>,
    },
    NoteSaved {
        thread_id: String,
        saved_at_label: String,
        error: Option<String>,
    },
    StatsLoaded {
        thread_id: String,
        uin: String,
        stats: crate::group_stats::GroupStats,
    },
    SummaryLoaded {
        thread_id: String,
        message: String,
    },
    ScriptsLoaded {
        thread_id: String,
        scripts: Vec<crate::thread_script::ThreadScript>,
        logs: Vec<crate::thread_script::ScriptLog>,
    },
    ScriptSaved {
        thread_id: String,
        close_editor: bool,
        ok: bool,
        toast: String,
    },
    ScriptRunFinished {
        thread_id: String,
        output: String,
        outbox: Vec<crate::thread_script::OutboxMsg>,
        toasts: Vec<String>,
        is_group: bool,
        logs: Vec<crate::thread_script::ScriptLog>,
    },
    ScriptLogsCleared {
        thread_id: String,
    },
}

#[derive(Default)]
pub(super) struct State {
    pub(super) notes_expanded: bool,
    pub(super) stats_expanded: bool,
    pub(super) watch_expanded: bool,
    pub(super) summary_expanded: bool,
    pub(super) scripts_expanded: bool,
    pub(super) note_loaded: HashSet<String>,
    pub(super) note_loading: HashSet<String>,
    pub(super) note_drafts: HashMap<String, String>,
    pub(super) note_status: HashMap<String, String>,
    pub(super) watch_cache: HashMap<String, Vec<String>>,
    pub(super) watch_input: String,
    pub(super) stats_cache: HashMap<String, crate::group_stats::GroupStats>,
    pub(super) stats_loading: HashSet<String>,
    pub(super) summary_text: HashMap<String, String>,
    pub(super) summary_loading: HashSet<String>,
    pub(super) scripts_cache: HashMap<String, Vec<crate::thread_script::ThreadScript>>,
    pub(super) script_logs: HashMap<String, Vec<crate::thread_script::ScriptLog>>,
    pub(super) scripts_loading: HashSet<String>,
    pub(super) script_output: String,
    pub(super) script_editor_open: bool,
    pub(super) script_editor_thread_id: String,
    pub(super) script_editing_id: Option<i64>,
    pub(super) script_name: String,
    pub(super) script_trigger: String,
    pub(super) script_arg: String,
    pub(super) script_code: String,
    pub(super) script_enabled: bool,
}

impl State {
    pub(super) fn reset(&mut self) {
        *self = Self::default();
    }

    pub(super) fn reset_for_thread(&mut self) {
        self.watch_input.clear();
        self.script_output.clear();
    }
}

fn ws_section_header(
    title: &str,
    expanded: bool,
    section: Section,
    palette: &Palette,
    context: &mut ViewContext<WinUiApp>,
) -> View {
    let chevron = if expanded {
        ZaloIcon::ChevronDown
    } else {
        ZaloIcon::ChevronRight
    };
    Border::new()
        .pointer_cursor(InputSystemCursorShape::Hand)
        .allow_focus_on_interaction(false)
        .content(
            Button::new()
                .style(ButtonStyle::Subtle)
                .resource_overrides(zalo_subtle_resources(palette))
                .padding(Thickness::new(14.0, 9.0, 14.0, 9.0))
                .min_height(0.0)
                .horizontal_alignment(HorizontalAlignment::Stretch)
                .horizontal_content_alignment(HorizontalAlignment::Stretch)
                .on_click(context.message(Message::GroupWs(Action::ToggleSection(section))))
                .content(
                    Grid::new()
                        .columns([GridLength::STAR, GridLength::Auto])
                        .children((
                            label(title, 14.0, palette.primary(), FontWeight::SEMI_BOLD)
                                .vertical_alignment(VerticalAlignment::Center),
                            Border::new()
                                .grid_column(1)
                                .vertical_alignment(VerticalAlignment::Center)
                                .content(assets::zalo_icon(chevron, palette.text_secondary, 15.0)),
                        )),
                ),
        )
        .into()
}

fn format_saved_now() -> String {
    crate::clock::local_datetime(crate::winui::util::now_unix() * 1000)
        .map(|dt| dt.format("%H:%M").to_string())
        .unwrap_or_else(|| "vừa xong".to_owned())
}

impl WinUiApp {
    pub(super) fn update_group_workspace(
        &mut self,
        action: Action,
        context: &ComponentContext<Self>,
    ) {
        match action {
            Action::ToggleSection(sec) => {
                let tid = self.selected_thread_id.clone();
                match sec {
                    Section::Notes => {
                        self.group_ws.notes_expanded = !self.group_ws.notes_expanded;
                        if self.group_ws.notes_expanded {
                            if let Some(tid) = tid {
                                self.ensure_group_note_loaded(&tid, context);
                            }
                        }
                    }
                    Section::Watch => {
                        self.group_ws.watch_expanded = !self.group_ws.watch_expanded;
                        if self.group_ws.watch_expanded {
                            if let Some(tid) = tid {
                                self.ensure_group_note_loaded(&tid, context);
                            }
                        }
                    }
                    Section::Stats => {
                        self.group_ws.stats_expanded = !self.group_ws.stats_expanded;
                        if self.group_ws.stats_expanded {
                            if let Some(tid) = tid {
                                if !self.group_ws.stats_cache.contains_key(&tid) {
                                    self.spawn_group_stats(&tid, context);
                                }
                            }
                        }
                    }
                    Section::Summary => {
                        self.group_ws.summary_expanded = !self.group_ws.summary_expanded;
                    }
                    Section::Scripts => {
                        self.group_ws.scripts_expanded = !self.group_ws.scripts_expanded;
                        if self.group_ws.scripts_expanded {
                            if let Some(tid) = tid {
                                self.spawn_load_scripts(&tid, context);
                            }
                        }
                    }
                }
            }
            Action::NoteDraftChanged(text) => {
                if let Some(tid) = self.selected_thread_id.clone() {
                    self.group_ws.note_drafts.insert(tid, text);
                }
            }
            Action::SaveNote => {
                let Some(tid) = self.selected_thread_id.clone() else {
                    return;
                };
                let note = self
                    .group_ws
                    .note_drafts
                    .get(&tid)
                    .cloned()
                    .unwrap_or_default();
                let uin = self.user_uin.clone();
                if !crate::account_manager::is_safe_uin(&uin) {
                    return;
                }
                self.group_ws
                    .note_status
                    .insert(tid.clone(), "Đang lưu...".to_owned());
                let completion = context.completion();
                let _ = std::thread::Builder::new()
                    .name("winui-group-note-save".into())
                    .spawn(move || {
                        let db = crate::store::db_path_for_account(&uin);
                        let res = crate::store::MessageStore::open(&db).and_then(|mut s| {
                            s.set_group_note(&tid, &note, crate::login::unix_now())
                        });
                        let err = res.err().map(|e| e.to_string());
                        let _ = completion.complete(Message::GroupWs(Action::NoteSaved {
                            thread_id: tid,
                            saved_at_label: format_saved_now(),
                            error: err,
                        }));
                    });
            }
            Action::WatchInputChanged(text) => {
                self.group_ws.watch_input = text;
            }
            Action::AddWatch => {
                let Some(tid) = self.selected_thread_id.clone() else {
                    return;
                };
                let kw = self.group_ws.watch_input.trim().to_lowercase();
                if kw.is_empty() {
                    return;
                }
                self.group_ws.watch_input.clear();
                let list = self.group_ws.watch_cache.entry(tid.clone()).or_default();
                if !list.iter().any(|x| x == &kw) {
                    list.push(kw.clone());
                }
                let uin = self.user_uin.clone();
                if crate::account_manager::is_safe_uin(&uin) {
                    let _ = std::thread::Builder::new()
                        .name("winui-watch-add".into())
                        .spawn(move || {
                            let db = crate::store::db_path_for_account(&uin);
                            if let Ok(mut store) = crate::store::MessageStore::open(&db) {
                                let _ = store.add_group_watch(&tid, &kw);
                            }
                        });
                }
            }
            Action::RemoveWatch(kw) => {
                let Some(tid) = self.selected_thread_id.clone() else {
                    return;
                };
                if let Some(list) = self.group_ws.watch_cache.get_mut(&tid) {
                    list.retain(|x| x != &kw);
                }
                let uin = self.user_uin.clone();
                if crate::account_manager::is_safe_uin(&uin) {
                    let _ = std::thread::Builder::new()
                        .name("winui-watch-rm".into())
                        .spawn(move || {
                            let db = crate::store::db_path_for_account(&uin);
                            if let Ok(mut store) = crate::store::MessageStore::open(&db) {
                                let _ = store.remove_group_watch(&tid, &kw);
                            }
                        });
                }
            }
            Action::JumpWatch(kw) => {
                let target_id = self.selected_thread().and_then(|thread| {
                    let needle = kw.to_lowercase();
                    thread
                        .messages
                        .iter()
                        .rev()
                        .find(|m| m.text.to_lowercase().contains(&needle))
                        .map(|m| m.id.clone())
                });
                if let Some(msg_id) = target_id {
                    self.update_rich_messages(
                        super::rich_messages::Action::JumpToMessage(
                            self.selected_thread_id.clone().unwrap_or_default(),
                            msg_id,
                        ),
                        context,
                    );
                } else {
                    self.set_banner(
                        BannerKind::Info,
                        format!("Không thấy tin chứa “{kw}” trong lịch sử đã tải."),
                    );
                }
            }
            Action::RefreshStats => {
                if let Some(tid) = self.selected_thread_id.clone() {
                    self.spawn_group_stats(&tid, context);
                }
            }
            Action::RunSummary => {
                let Some(tid) = self.selected_thread_id.clone() else {
                    return;
                };
                if self.group_ws.summary_loading.contains(&tid) {
                    return;
                }
                self.group_ws.summary_loading.insert(tid.clone());
                let uin = self.user_uin.clone();
                let threads_snap = self.threads.clone();
                let base_url = self.settings.llm_base_url.clone();
                let api_key = self.settings.llm_api_key.clone();
                let model = self.settings.llm_model.clone();
                let completion = context.completion();
                let _ = std::thread::Builder::new()
                    .name("winui-group-summary".into())
                    .spawn(move || {
                        let db = crate::store::db_path_for_account(&uin);
                        let msg = match crate::store::MessageStore::open(&db) {
                            Ok(store) => {
                                let gctx = crate::group_llm::build_group_context(
                                    &store,
                                    &threads_snap,
                                    &tid,
                                );
                                let unified = crate::llm::UnifiedProvider::from_settings(
                                    &base_url, &api_key, &model,
                                );
                                let result = if !unified.ep.is_stub() {
                                    crate::group_llm::LlmProvider::summarize(&unified, &gctx)
                                } else {
                                    crate::group_llm::LlmProvider::summarize(
                                        &crate::group_llm::StubProvider,
                                        &gctx,
                                    )
                                };
                                match result {
                                    Ok(s) => s,
                                    Err(e) => e.to_string(),
                                }
                            }
                            Err(_) => {
                                "Chưa cấu hình LLM — không thể mở cơ sở dữ liệu nhóm.".to_owned()
                            }
                        };
                        let _ = completion.complete(Message::GroupWs(Action::SummaryLoaded {
                            thread_id: tid,
                            message: msg,
                        }));
                    });
            }
            Action::OpenNewScript => {
                let Some(tid) = self.selected_thread_id.clone() else {
                    return;
                };
                self.group_ws.script_editor_open = true;
                self.group_ws.script_editor_thread_id = tid;
                self.group_ws.script_editing_id = None;
                self.group_ws.script_name.clear();
                self.group_ws.script_trigger = "manual".to_owned();
                self.group_ws.script_arg.clear();
                self.group_ws.script_code.clear();
                self.group_ws.script_enabled = true;
            }
            Action::OpenTemplateScript(tpl_id) => {
                let Some(tid) = self.selected_thread_id.clone() else {
                    return;
                };
                let Some((trigger, code)) = crate::thread_script::builtin_template_code(tpl_id)
                else {
                    return;
                };
                self.group_ws.script_editor_open = true;
                self.group_ws.script_editor_thread_id = tid;
                self.group_ws.script_editing_id = None;
                self.group_ws.script_name = tpl_id.to_owned();
                self.group_ws.script_trigger = trigger.to_owned();
                self.group_ws.script_arg.clear();
                self.group_ws.script_code = code.to_owned();
                self.group_ws.script_enabled = true;
            }
            Action::EditScript(id) => {
                let Some(tid) = self.selected_thread_id.clone() else {
                    return;
                };
                let Some(script) = self
                    .group_ws
                    .scripts_cache
                    .get(&tid)
                    .and_then(|list| list.iter().find(|s| s.id == id))
                    .cloned()
                else {
                    return;
                };
                self.group_ws.script_editor_open = true;
                self.group_ws.script_editor_thread_id = tid;
                self.group_ws.script_editing_id = Some(script.id);
                self.group_ws.script_name = script.name;
                self.group_ws.script_trigger = script.trigger;
                self.group_ws.script_arg = script.trigger_arg;
                self.group_ws.script_code = script.code;
                self.group_ws.script_enabled = script.enabled;
            }
            Action::CloseScriptEditor => {
                self.group_ws.script_editor_open = false;
            }
            Action::ScriptNameChanged(v) => self.group_ws.script_name = v,
            Action::ScriptTriggerSelected(v) => self.group_ws.script_trigger = v,
            Action::ScriptArgChanged(v) => self.group_ws.script_arg = v,
            Action::ScriptCodeChanged(v) => self.group_ws.script_code = v,
            Action::ScriptEnabledToggled(v) => self.group_ws.script_enabled = v,
            Action::SaveScript => {
                let tid = self.group_ws.script_editor_thread_id.clone();
                let name = self.group_ws.script_name.trim().to_owned();
                if tid.is_empty() || name.is_empty() {
                    self.set_banner(BannerKind::Warning, "Vui lòng nhập tên script.");
                    return;
                }
                let edit_id = self.group_ws.script_editing_id;
                let code = self.group_ws.script_code.clone();
                let trigger = self.group_ws.script_trigger.clone();
                let arg = self.group_ws.script_arg.clone();
                let enabled = self.group_ws.script_enabled;
                let uin = self.user_uin.clone();
                let completion = context.completion();
                let _ = std::thread::Builder::new()
                    .name("winui-script-save".into())
                    .spawn(move || {
                        let db = crate::store::db_path_for_account(&uin);
                        let ok = crate::store::MessageStore::open(&db)
                            .and_then(|mut s| match edit_id {
                                Some(id) => s.update_thread_script(
                                    id, &tid, &name, &code, &trigger, &arg, enabled,
                                ),
                                None => s
                                    .save_thread_script(&tid, &name, &code, &trigger, &arg, enabled)
                                    .map(|new_id| new_id > 0),
                            })
                            .unwrap_or(false);
                        let _ = completion.complete(Message::GroupWs(Action::ScriptSaved {
                            thread_id: tid,
                            close_editor: ok,
                            ok,
                            toast: if ok {
                                "Đã lưu script hội thoại.".to_owned()
                            } else {
                                "Lưu script thất bại.".to_owned()
                            },
                        }));
                    });
            }
            Action::DeleteScript(id) => {
                let Some(tid) = self.selected_thread_id.clone() else {
                    return;
                };
                let uin = self.user_uin.clone();
                let completion = context.completion();
                let _ = std::thread::Builder::new()
                    .name("winui-script-del".into())
                    .spawn(move || {
                        let db = crate::store::db_path_for_account(&uin);
                        let ok = crate::store::MessageStore::open(&db)
                            .and_then(|mut s| s.delete_thread_script(id, &tid))
                            .is_ok();
                        let _ = completion.complete(Message::GroupWs(Action::ScriptSaved {
                            thread_id: tid,
                            close_editor: false,
                            ok,
                            toast: if ok {
                                "Đã xóa script.".to_owned()
                            } else {
                                "Xóa script thất bại.".to_owned()
                            },
                        }));
                    });
            }
            Action::ToggleScriptEnabled(id, enabled) => {
                let Some(tid) = self.selected_thread_id.clone() else {
                    return;
                };
                if let Some(list) = self.group_ws.scripts_cache.get_mut(&tid) {
                    if let Some(s) = list.iter_mut().find(|s| s.id == id) {
                        s.enabled = enabled;
                    }
                }
                let uin = self.user_uin.clone();
                let _ = std::thread::Builder::new()
                    .name("winui-script-toggle".into())
                    .spawn(move || {
                        let db = crate::store::db_path_for_account(&uin);
                        if let Ok(mut s) = crate::store::MessageStore::open(&db) {
                            let _ = s.set_thread_script_enabled(id, enabled);
                        }
                    });
            }
            Action::RunScript(id) => {
                let Some(tid) = self.selected_thread_id.clone() else {
                    return;
                };
                let Some(script) = self
                    .group_ws
                    .scripts_cache
                    .get(&tid)
                    .and_then(|list| list.iter().find(|s| s.id == id))
                    .cloned()
                else {
                    return;
                };
                let uin = self.user_uin.clone();
                let snapshot = self.threads.clone();
                let completion = context.completion();
                let _ = std::thread::Builder::new()
                    .name("winui-script-run".into())
                    .spawn(move || {
                        let db = crate::store::db_path_for_account(&uin);
                        let ev = crate::thread_script::ScriptEvent::test();
                        let (output, outbox, toasts, is_group) =
                            match crate::thread_script::run_script(
                                &db, &snapshot, &tid, &script, &ev,
                            ) {
                                Ok(out) => {
                                    let is_group = snapshot
                                        .iter()
                                        .find(|t| t.id == tid)
                                        .is_some_and(|t| t.is_group);
                                    let mut shown = out.output;
                                    if !out.outbox.is_empty() {
                                        shown.push_str(&format!(
                                            "\n{} tin đã xếp hàng gửi",
                                            out.outbox.len()
                                        ));
                                    }
                                    if shown.trim().is_empty() {
                                        shown = "(chạy xong, không có output)".to_owned();
                                    }
                                    (shown, out.outbox, out.toasts, is_group)
                                }
                                Err(e) => {
                                    crate::thread_script::persist_error_log(
                                        &db,
                                        &tid,
                                        &script.name,
                                        &e.to_string(),
                                    );
                                    (format!("Lỗi: {e}"), Vec::new(), Vec::new(), false)
                                }
                            };
                        let logs = crate::store::MessageStore::open(&db)
                            .map(|st| st.list_script_logs(&tid, 30))
                            .unwrap_or_default();
                        let _ = completion.complete(Message::GroupWs(Action::ScriptRunFinished {
                            thread_id: tid,
                            output,
                            outbox,
                            toasts,
                            is_group,
                            logs,
                        }));
                    });
            }
            Action::ClearScriptLogs => {
                let Some(tid) = self.selected_thread_id.clone() else {
                    return;
                };
                self.group_ws.script_logs.remove(&tid);
                let uin = self.user_uin.clone();
                let completion = context.completion();
                let _ = std::thread::Builder::new()
                    .name("winui-script-clear-logs".into())
                    .spawn(move || {
                        let db = crate::store::db_path_for_account(&uin);
                        if let Ok(mut st) = crate::store::MessageStore::open(&db) {
                            let _ = st.clear_script_logs(&tid);
                        }
                        let _ = completion.complete(Message::GroupWs(Action::ScriptLogsCleared {
                            thread_id: tid,
                        }));
                    });
            }
            Action::NoteLoaded {
                thread_id,
                uin,
                note,
                watch,
                error,
            } => {
                self.apply_group_note_loaded(thread_id, uin, Some(note), watch, error);
            }
            Action::NoteSaved {
                thread_id,
                saved_at_label,
                error,
            } => {
                self.apply_group_note_saved(thread_id, saved_at_label, error);
            }
            Action::StatsLoaded {
                thread_id,
                uin,
                stats,
            } => {
                self.apply_group_stats_ready(thread_id, uin, stats);
            }
            Action::SummaryLoaded { thread_id, message } => {
                self.group_ws.summary_loading.remove(&thread_id);
                self.group_ws.summary_text.insert(thread_id, message);
            }
            Action::ScriptsLoaded {
                thread_id,
                scripts,
                logs,
            } => {
                self.apply_thread_scripts_loaded(thread_id, scripts, logs);
            }
            Action::ScriptSaved {
                thread_id,
                close_editor,
                ok,
                toast,
            } => {
                self.apply_thread_script_saved(thread_id.clone(), close_editor, ok, Some(toast));
                self.spawn_load_scripts(&thread_id, context);
            }
            Action::ScriptRunFinished {
                thread_id,
                output,
                outbox,
                toasts,
                is_group,
                logs,
            } => {
                self.apply_script_run_result(thread_id, output, outbox, toasts, is_group, logs);
            }
            Action::ScriptLogsCleared { thread_id } => {
                self.group_ws.script_logs.remove(&thread_id);
            }
        }
    }

    pub(super) fn ensure_group_note_loaded(&mut self, tid: &str, context: &ComponentContext<Self>) {
        if self.group_ws.note_loaded.contains(tid) || self.group_ws.note_loading.contains(tid) {
            return;
        }
        let uin = self.user_uin.clone();
        if !crate::account_manager::is_safe_uin(&uin) {
            return;
        }
        let tid_owned = tid.to_owned();
        self.group_ws.note_loading.insert(tid_owned.clone());
        let completion = context.completion();
        let _ = std::thread::Builder::new()
            .name("winui-group-note-load".into())
            .spawn(move || {
                let db = crate::store::db_path_for_account(&uin);
                match crate::store::MessageStore::open(&db) {
                    Ok(store) => {
                        let note = store.get_group_note(&tid_owned);
                        let watch = store.list_group_watch(&tid_owned);
                        let _ = completion.complete(Message::GroupWs(Action::NoteLoaded {
                            thread_id: tid_owned,
                            uin,
                            note,
                            watch,
                            error: None,
                        }));
                    }
                    Err(e) => {
                        let _ = completion.complete(Message::GroupWs(Action::NoteLoaded {
                            thread_id: tid_owned,
                            uin,
                            note: String::new(),
                            watch: Vec::new(),
                            error: Some(e.to_string()),
                        }));
                    }
                }
            });
    }

    fn spawn_group_stats(&mut self, tid: &str, context: &ComponentContext<Self>) {
        if self.group_ws.stats_loading.contains(tid) {
            return;
        }
        let tid_owned = tid.to_owned();
        let uin = self.user_uin.clone();
        let thread_now = self.threads.iter().find(|t| t.id == tid).cloned();
        self.group_ws.stats_loading.insert(tid_owned.clone());
        let completion = context.completion();
        let _ = std::thread::Builder::new()
            .name("winui-group-stats".into())
            .spawn(move || {
                let db = crate::store::db_path_for_account(&uin);
                let store = crate::store::MessageStore::open(&db).ok();
                let stats =
                    crate::group_stats::compute_group_stats(store.as_ref(), thread_now.as_ref());
                let _ = completion.complete(Message::GroupWs(Action::StatsLoaded {
                    thread_id: tid_owned,
                    uin,
                    stats,
                }));
            });
    }

    pub(super) fn spawn_load_scripts(&mut self, tid: &str, context: &ComponentContext<Self>) {
        if self.group_ws.scripts_loading.contains(tid) {
            return;
        }
        let tid_owned = tid.to_owned();
        let uin = self.user_uin.clone();
        if !crate::account_manager::is_safe_uin(&uin) {
            return;
        }
        self.group_ws.scripts_loading.insert(tid_owned.clone());
        let completion = context.completion();
        let _ = std::thread::Builder::new()
            .name("winui-scripts-load".into())
            .spawn(move || {
                let db = crate::store::db_path_for_account(&uin);
                let (scripts, logs) = crate::store::MessageStore::open(&db)
                    .map(|s| {
                        (
                            s.list_thread_scripts(&tid_owned),
                            s.list_script_logs(&tid_owned, 30),
                        )
                    })
                    .unwrap_or_default();
                let _ = completion.complete(Message::GroupWs(Action::ScriptsLoaded {
                    thread_id: tid_owned,
                    scripts,
                    logs,
                }));
            });
    }

    pub(super) fn apply_group_note_loaded(
        &mut self,
        thread_id: String,
        uin: String,
        note: Option<String>,
        watch: Vec<String>,
        error: Option<String>,
    ) {
        if uin != self.user_uin {
            return;
        }
        self.group_ws.note_loading.remove(&thread_id);
        self.group_ws.note_loaded.insert(thread_id.clone());
        if let Some(n) = note {
            self.group_ws.note_drafts.entry(thread_id.clone()).or_insert(n);
        }
        self.group_ws.watch_cache.insert(thread_id.clone(), watch);
        if let Some(err) = error {
            self.group_ws
                .note_status
                .insert(thread_id, format!("Lỗi: {err}"));
        }
    }

    pub(super) fn apply_group_note_saved(
        &mut self,
        thread_id: String,
        saved_at_label: String,
        error: Option<String>,
    ) {
        if let Some(err) = error {
            self.group_ws
                .note_status
                .insert(thread_id, format!("Lỗi lưu: {err}"));
        } else {
            self.group_ws
                .note_status
                .insert(thread_id, format!("Đã lưu lúc {saved_at_label}"));
        }
    }

    pub(super) fn apply_group_stats_ready(
        &mut self,
        thread_id: String,
        uin: String,
        stats: crate::group_stats::GroupStats,
    ) {
        if uin != self.user_uin {
            return;
        }
        self.group_ws.stats_loading.remove(&thread_id);
        self.group_ws.stats_cache.insert(thread_id, stats);
    }

    pub(super) fn apply_group_summary_ready(&mut self, message: String) {
        if let Some(tid) = self.selected_thread_id.clone() {
            self.group_ws.summary_loading.remove(&tid);
            self.group_ws.summary_text.insert(tid, message);
        }
    }

    pub(super) fn apply_thread_scripts_loaded(
        &mut self,
        thread_id: String,
        scripts: Vec<crate::thread_script::ThreadScript>,
        logs: Vec<crate::thread_script::ScriptLog>,
    ) {
        self.group_ws.scripts_loading.remove(&thread_id);
        self.group_ws.scripts_cache.insert(thread_id.clone(), scripts);
        self.group_ws.script_logs.insert(thread_id, logs);
    }

    pub(super) fn apply_thread_script_saved(
        &mut self,
        _thread_id: String,
        close_editor: bool,
        ok: bool,
        toast: Option<String>,
    ) {
        if close_editor {
            self.group_ws.script_editor_open = false;
        }
        if let Some(text) = toast {
            self.set_banner(
                if ok {
                    BannerKind::Success
                } else {
                    BannerKind::Error
                },
                text,
            );
        }
    }

    pub(super) fn apply_script_run_result(
        &mut self,
        thread_id: String,
        output: String,
        outbox: Vec<crate::thread_script::OutboxMsg>,
        toasts: Vec<String>,
        is_group: bool,
        logs: Vec<crate::thread_script::ScriptLog>,
    ) {
        self.group_ws.script_output = output;
        self.group_ws.script_logs.insert(thread_id.clone(), logs);
        for msg in outbox {
            let target_id = if msg.thread_id.is_empty() {
                thread_id.clone()
            } else {
                msg.thread_id
            };
            let _ = Self::send_worker(WorkerCmd::SendMessage {
                to_id: target_id,
                text: msg.text,
                is_group,
            });
        }
        if let Some(last) = toasts.last() {
            self.set_banner(BannerKind::Info, last.clone());
        }
    }

    pub(super) fn render_group_workspace_sections(
        &self,
        thread: &Thread,
        palette: &Palette,
        context: &mut ViewContext<Self>,
    ) -> Vec<View> {
        let tid = &thread.id;
        let mut sections: Vec<View> = Vec::new();
        if thread.is_group {
            sections.push(self.render_group_notes_section(tid, palette, context));
            sections.push(self.render_group_stats_section(tid, palette, context));
            sections.push(self.render_group_watch_section(tid, palette, context));
            sections.push(self.render_group_summary_section(tid, palette, context));
        }
        sections.push(self.render_scripts_section(tid, palette, context));
        sections
    }

    fn render_group_notes_section(
        &self,
        tid: &str,
        palette: &Palette,
        context: &mut ViewContext<Self>,
    ) -> View {
        let mut children = vec![ws_section_header(
            "Ghi chú nhóm",
            self.group_ws.notes_expanded,
            Section::Notes,
            palette,
            context,
        )];
        if self.group_ws.notes_expanded {
            let draft = self
                .group_ws
                .note_drafts
                .get(tid)
                .map(String::as_str)
                .unwrap_or("");
            let status = self
                .group_ws
                .note_status
                .get(tid)
                .map(String::as_str)
                .unwrap_or("Lưu cục bộ trên thiết bị này.");
            children.push(
                Border::new()
                    .padding(Thickness::new(14.0, 2.0, 14.0, 10.0))
                    .content(
                        StackPanel::new().spacing(6.0).children((
                            TextBox::new()
                                .text(draft)
                                .placeholder_text("Ghi chú nhanh cho nhóm...")
                                .accepts_return(true)
                                .text_wrapping(TextWrapping::Wrap)
                                .min_height(72.0)
                                .max_height(140.0)
                                .on_text_changed(context.callback(|v: Rc<str>| {
                                    Message::GroupWs(Action::NoteDraftChanged(v.to_string()))
                                })),
                            Grid::new()
                                .columns([GridLength::STAR, GridLength::Auto])
                                .column_spacing(8.0)
                                .children((
                                    label(status, 11.5, palette.secondary(), FontWeight::NORMAL)
                                        .vertical_alignment(VerticalAlignment::Center)
                                        .max_lines(1)
                                        .text_trimming(TextTrimming::CharacterEllipsis),
                                    zalo_primary_button("Lưu", palette)
                                        .grid_column(1)
                                        .padding(Thickness::new(10.0, 4.0, 10.0, 4.0))
                                        .on_click(
                                            context.message(Message::GroupWs(Action::SaveNote)),
                                        ),
                                )),
                        )),
                    )
                    .into(),
            );
        }
        StackPanel::new().spacing(0.0).children(children).into()
    }

    fn render_group_stats_section(
        &self,
        tid: &str,
        palette: &Palette,
        context: &mut ViewContext<Self>,
    ) -> View {
        let mut children = vec![ws_section_header(
            "Thống kê nhóm",
            self.group_ws.stats_expanded,
            Section::Stats,
            palette,
            context,
        )];
        if self.group_ws.stats_expanded {
            let mut inner: Vec<View> = Vec::new();
            if self.group_ws.stats_loading.contains(tid) {
                inner.push(
                    label(
                        "Đang tính thống kê...",
                        12.0,
                        palette.secondary(),
                        FontWeight::NORMAL,
                    )
                    .into(),
                );
            } else if let Some(st) = self.group_ws.stats_cache.get(tid) {
                inner.push(
                    label(
                        &format!("Tổng {} tin · 7 ngày {} tin", st.total, st.last_7d),
                        12.5,
                        palette.primary(),
                        FontWeight::MEDIUM,
                    )
                    .into(),
                );
                let max_day = st.daily.iter().max().copied().unwrap_or(0);
                if max_day > 0 {
                    let bars: Vec<View> = st
                        .daily
                        .iter()
                        .enumerate()
                        .map(|(i, &count)| {
                            let h = ((count as f64 / max_day as f64) * 36.0)
                                .max(3.0)
                                .min(36.0);
                            Border::new()
                                .grid_column(i as i32)
                                .vertical_alignment(VerticalAlignment::Bottom)
                                .height(h)
                                .corner_radius(3.0)
                                .background(palette.accent)
                                .tooltip(format!("{count} tin"))
                        })
                        .collect();
                    inner.push(
                        Border::new()
                            .height(40.0)
                            .padding(Thickness::new(0.0, 2.0, 0.0, 2.0))
                            .content(
                                Grid::new()
                                    .columns([GridLength::STAR; 7])
                                    .column_spacing(4.0)
                                    .children(bars),
                            )
                            .into(),
                    );
                }
                inner.push(
                    label(
                        &format!(
                            "Ảnh/Video: {} · Tệp: {} · Link: {} · Thoại: {}",
                            st.photos, st.files, st.links, st.voices
                        ),
                        11.5,
                        palette.secondary(),
                        FontWeight::NORMAL,
                    )
                    .text_wrapping(TextWrapping::Wrap)
                    .into(),
                );
                if let Some(hour) = st.peak_hour {
                    inner.push(
                        label(
                            &format!("Giờ sôi động nhất: {hour:02}:00 ({} tin)", st.peak_hour_count),
                            11.5,
                            palette.secondary(),
                            FontWeight::NORMAL,
                        )
                        .into(),
                    );
                }
                if !st.top_senders.is_empty() {
                    inner.push(
                        label(
                            "Người gửi nhiều nhất",
                            12.0,
                            palette.primary(),
                            FontWeight::SEMI_BOLD,
                        )
                        .into(),
                    );
                    for (name, count) in st.top_senders.iter().take(5) {
                        inner.push(
                            Grid::new()
                                .columns([GridLength::STAR, GridLength::Auto])
                                .column_spacing(8.0)
                                .children((
                                    label(name, 11.5, palette.primary(), FontWeight::NORMAL)
                                        .max_lines(1)
                                        .text_trimming(TextTrimming::CharacterEllipsis),
                                    label(
                                        &format!("{count}"),
                                        11.5,
                                        palette.secondary(),
                                        FontWeight::SEMI_BOLD,
                                    )
                                    .grid_column(1),
                                ))
                                .into(),
                        );
                    }
                }
            }
            inner.push(
                zalo_neutral_button("Làm mới thống kê", palette)
                    .horizontal_alignment(HorizontalAlignment::Left)
                    .padding(Thickness::new(10.0, 4.0, 10.0, 4.0))
                    .on_click(context.message(Message::GroupWs(Action::RefreshStats)))
                    .into(),
            );
            children.push(
                Border::new()
                    .padding(Thickness::new(14.0, 2.0, 14.0, 10.0))
                    .content(StackPanel::new().spacing(6.0).children(inner))
                    .into(),
            );
        }
        StackPanel::new().spacing(0.0).children(children).into()
    }

    fn render_group_watch_section(
        &self,
        tid: &str,
        palette: &Palette,
        context: &mut ViewContext<Self>,
    ) -> View {
        let mut children = vec![ws_section_header(
            "Theo dõi từ khóa",
            self.group_ws.watch_expanded,
            Section::Watch,
            palette,
            context,
        )];
        if self.group_ws.watch_expanded {
            let mut inner: Vec<View> = vec![Grid::new()
                .columns([GridLength::STAR, GridLength::Auto])
                .column_spacing(6.0)
                .children((
                    TextBox::new()
                        .text(&self.group_ws.watch_input)
                        .placeholder_text("Nhập từ khóa...")
                        .on_text_changed(context.callback(|v: Rc<str>| {
                            Message::GroupWs(Action::WatchInputChanged(v.to_string()))
                        })),
                    zalo_primary_button("Thêm", palette)
                        .grid_column(1)
                        .padding(Thickness::new(10.0, 4.0, 10.0, 4.0))
                        .on_click(context.message(Message::GroupWs(Action::AddWatch))),
                ))
                .into()];
            let list = self
                .group_ws
                .watch_cache
                .get(tid)
                .map(Vec::as_slice)
                .unwrap_or(&[]);
            if list.is_empty() {
                inner.push(
                    label(
                        "Chưa có từ khóa theo dõi.",
                        12.0,
                        palette.secondary(),
                        FontWeight::NORMAL,
                    )
                    .into(),
                );
            } else {
                for kw in list {
                    inner.push(
                        Grid::new()
                            .columns([GridLength::STAR, GridLength::Auto])
                            .column_spacing(6.0)
                            .children((
                                Button::new()
                                    .style(ButtonStyle::Subtle)
                                    .resource_overrides(zalo_subtle_resources(palette))
                                    .horizontal_alignment(HorizontalAlignment::Stretch)
                                    .horizontal_content_alignment(HorizontalAlignment::Left)
                                    .padding(Thickness::new(6.0, 3.0, 6.0, 3.0))
                                    .on_click(context.message(Message::GroupWs(
                                        Action::JumpWatch(kw.clone()),
                                    )))
                                    .content(label(
                                        &format!("#{kw}"),
                                        12.0,
                                        Brush::Solid(palette.link),
                                        FontWeight::MEDIUM,
                                    ))
                                    .tooltip("Tìm tin mới nhất chứa từ khóa"),
                                zalo_icon_button(
                                    ZaloIcon::Close,
                                    11.0,
                                    palette.text_secondary,
                                    palette,
                                )
                                .grid_column(1)
                                .padding(Thickness::uniform(3.0))
                                .on_click(
                                    context.message(Message::GroupWs(Action::RemoveWatch(
                                        kw.clone(),
                                    ))),
                                )
                                .tooltip("Xóa từ khóa"),
                            ))
                            .into(),
                    );
                }
            }
            children.push(
                Border::new()
                    .padding(Thickness::new(14.0, 2.0, 14.0, 10.0))
                    .content(StackPanel::new().spacing(6.0).children(inner))
                    .into(),
            );
        }
        StackPanel::new().spacing(0.0).children(children).into()
    }

    fn render_group_summary_section(
        &self,
        tid: &str,
        palette: &Palette,
        context: &mut ViewContext<Self>,
    ) -> View {
        let mut children = vec![ws_section_header(
            "Tóm tắt nhóm (AI)",
            self.group_ws.summary_expanded,
            Section::Summary,
            palette,
            context,
        )];
        if self.group_ws.summary_expanded {
            let loading = self.group_ws.summary_loading.contains(tid);
            let mut inner: Vec<View> = vec![zalo_primary_button(
                if loading {
                    "Đang tổng hợp..."
                } else {
                    "Tóm tắt hội thoại"
                },
                palette,
            )
            .is_enabled(!loading)
            .horizontal_alignment(HorizontalAlignment::Left)
            .padding(Thickness::new(10.0, 4.0, 10.0, 4.0))
            .on_click(context.message(Message::GroupWs(Action::RunSummary)))
            .into()];
            if let Some(summary) = self.group_ws.summary_text.get(tid) {
                inner.push(
                    Border::new()
                        .background(palette.quote_bg)
                        .border_brush(palette.border_subtle_brush())
                        .border_thickness(1.0)
                        .corner_radius(6.0)
                        .padding(Thickness::uniform(8.0))
                        .content(
                            label(summary, 12.0, palette.primary(), FontWeight::NORMAL)
                                .text_wrapping(TextWrapping::Wrap)
                                .is_text_selection_enabled(true),
                        )
                        .into(),
                );
            }
            children.push(
                Border::new()
                    .padding(Thickness::new(14.0, 2.0, 14.0, 10.0))
                    .content(StackPanel::new().spacing(6.0).children(inner))
                    .into(),
            );
        }
        StackPanel::new().spacing(0.0).children(children).into()
    }

    fn render_scripts_section(
        &self,
        tid: &str,
        palette: &Palette,
        context: &mut ViewContext<Self>,
    ) -> View {
        let mut children = vec![ws_section_header(
            "Script tự động (Rhai)",
            self.group_ws.scripts_expanded,
            Section::Scripts,
            palette,
            context,
        )];
        if self.group_ws.scripts_expanded {
            let scripts = self
                .group_ws
                .scripts_cache
                .get(tid)
                .map(Vec::as_slice)
                .unwrap_or(&[]);
            let logs = self
                .group_ws
                .script_logs
                .get(tid)
                .map(Vec::as_slice)
                .unwrap_or(&[]);
            let mut inner: Vec<View> = vec![StackPanel::new()
                .orientation(Orientation::Horizontal)
                .spacing(6.0)
                .children((
                    zalo_primary_button("+ Mới", palette)
                        .padding(Thickness::new(10.0, 4.0, 10.0, 4.0))
                        .on_click(context.message(Message::GroupWs(Action::OpenNewScript))),
                    label(
                        &format!("{} script", scripts.len()),
                        12.0,
                        palette.secondary(),
                        FontWeight::NORMAL,
                    )
                    .vertical_alignment(VerticalAlignment::Center),
                ))
                .into()];
            let tpl_buttons: Vec<View> = crate::thread_script::builtin_templates()
                .into_iter()
                .take(4)
                .map(|(tpl_id, tpl_label, _, _)| {
                    zalo_neutral_button(tpl_label, palette)
                        .padding(Thickness::new(8.0, 3.0, 8.0, 3.0))
                        .on_click(context.message(Message::GroupWs(Action::OpenTemplateScript(
                            tpl_id,
                        ))))
                        .into()
                })
                .collect();
            if !tpl_buttons.is_empty() {
                inner.push(
                    ScrollView::new()
                        .content_orientation(ScrollingContentOrientation::Horizontal)
                        .horizontal_scroll_bar_visibility(ScrollingScrollBarVisibility::Hidden)
                        .vertical_scroll_bar_visibility(ScrollingScrollBarVisibility::Hidden)
                        .content(
                            StackPanel::new()
                                .orientation(Orientation::Horizontal)
                                .spacing(4.0)
                                .children(tpl_buttons),
                        )
                        .into(),
                );
            }
            for s in scripts {
                let sid = s.id;
                let enabled = s.enabled;
                inner.push(
                    Border::new()
                        .background(palette.quote_bg)
                        .border_brush(palette.border_subtle_brush())
                        .border_thickness(1.0)
                        .corner_radius(6.0)
                        .padding(Thickness::new(8.0, 6.0, 8.0, 6.0))
                        .content(
                            StackPanel::new().spacing(4.0).children((
                                Grid::new()
                                    .columns([GridLength::STAR, GridLength::Auto])
                                    .column_spacing(6.0)
                                    .children((
                                        label(
                                            &format!("{} · {}", s.name, s.trigger),
                                            12.0,
                                            if enabled {
                                                palette.primary()
                                            } else {
                                                palette.secondary()
                                            },
                                            FontWeight::SEMI_BOLD,
                                        )
                                        .max_lines(1)
                                        .text_trimming(TextTrimming::CharacterEllipsis)
                                        .vertical_alignment(VerticalAlignment::Center),
                                        Button::new()
                                            .grid_column(1)
                                            .style(ButtonStyle::Subtle)
                                            .resource_overrides(zalo_subtle_resources(palette))
                                            .padding(Thickness::new(6.0, 2.0, 6.0, 2.0))
                                            .on_click(context.message(Message::GroupWs(
                                                Action::ToggleScriptEnabled(sid, !enabled),
                                            )))
                                            .content(label(
                                                if enabled { "Bật" } else { "Tắt" },
                                                11.0,
                                                Brush::Solid(if enabled {
                                                    palette.success
                                                } else {
                                                    palette.text_secondary
                                                }),
                                                FontWeight::SEMI_BOLD,
                                            )),
                                    )),
                                StackPanel::new()
                                    .orientation(Orientation::Horizontal)
                                    .spacing(4.0)
                                    .children((
                                        zalo_neutral_button("Sửa", palette)
                                            .padding(Thickness::new(8.0, 2.0, 8.0, 2.0))
                                            .on_click(context.message(Message::GroupWs(
                                                Action::EditScript(sid),
                                            ))),
                                        zalo_neutral_button("Chạy thử", palette)
                                            .padding(Thickness::new(8.0, 2.0, 8.0, 2.0))
                                            .on_click(context.message(Message::GroupWs(
                                                Action::RunScript(sid),
                                            ))),
                                        zalo_danger_button("Xóa", palette, true)
                                            .padding(Thickness::new(8.0, 2.0, 8.0, 2.0))
                                            .on_click(context.message(Message::GroupWs(
                                                Action::DeleteScript(sid),
                                            ))),
                                    )),
                            )),
                        )
                        .into(),
                );
            }
            if !self.group_ws.script_output.trim().is_empty() {
                inner.push(
                    Border::new()
                        .background(palette.quote_bg)
                        .corner_radius(6.0)
                        .padding(Thickness::uniform(6.0))
                        .content(
                            label(
                                &self.group_ws.script_output,
                                11.5,
                                palette.primary(),
                                FontWeight::NORMAL,
                            )
                            .text_wrapping(TextWrapping::Wrap)
                            .is_text_selection_enabled(true),
                        )
                        .into(),
                );
            }
            if !logs.is_empty() {
                inner.push(
                    Grid::new()
                        .columns([GridLength::STAR, GridLength::Auto])
                        .children((
                            label(
                                &format!("Log ({})", logs.len()),
                                12.0,
                                palette.secondary(),
                                FontWeight::SEMI_BOLD,
                            )
                            .vertical_alignment(VerticalAlignment::Center),
                            zalo_neutral_button("Xóa log", palette)
                                .grid_column(1)
                                .padding(Thickness::new(8.0, 2.0, 8.0, 2.0))
                                .on_click(
                                    context.message(Message::GroupWs(Action::ClearScriptLogs)),
                                ),
                        ))
                        .into(),
                );
                for log in logs.iter().take(8) {
                    inner.push(
                        label(
                            &format!("[{}] {}: {}", log.level, log.name, log.msg),
                            11.0,
                            palette.secondary(),
                            FontWeight::NORMAL,
                        )
                        .text_wrapping(TextWrapping::Wrap)
                        .max_lines(2)
                        .into(),
                    );
                }
            }
            children.push(
                Border::new()
                    .padding(Thickness::new(14.0, 2.0, 14.0, 10.0))
                    .content(StackPanel::new().spacing(6.0).children(inner))
                    .into(),
            );
        }
        StackPanel::new().spacing(0.0).children(children).into()
    }

    pub(super) fn render_group_workspace_modals(
        &self,
        palette: &Palette,
        context: &mut ViewContext<Self>,
    ) -> Vec<View> {
        if !self.group_ws.script_editor_open {
            return Vec::new();
        }
        let triggers = ["manual", "message", "keyword", "interval"];
        let trigger_idx = triggers
            .iter()
            .position(|&t| t == self.group_ws.script_trigger.as_str())
            .unwrap_or(0);
        let body: View = ScrollView::new()
            .content_orientation(ScrollingContentOrientation::Vertical)
            .horizontal_scroll_bar_visibility(ScrollingScrollBarVisibility::Hidden)
            .content(
                Border::new()
                    .padding(Thickness::uniform(16.0))
                    .content(
                        StackPanel::new().spacing(8.0).children((
                            label("Tên script", 12.5, palette.secondary(), FontWeight::SEMI_BOLD),
                            TextBox::new()
                                .text(&self.group_ws.script_name)
                                .placeholder_text("Ví dụ: Chào thành viên")
                                .on_text_changed(context.callback(|v: Rc<str>| {
                                    Message::GroupWs(Action::ScriptNameChanged(v.to_string()))
                                })),
                            label("Kích hoạt", 12.5, palette.secondary(), FontWeight::SEMI_BOLD),
                            settings_combo(
                                "Kích hoạt script",
                                [
                                    "Thủ công (manual)",
                                    "Mọi tin nhắn (message)",
                                    "Từ khóa (keyword)",
                                    "Định kỳ (interval)",
                                ],
                                Some(trigger_idx),
                                context.callback(|idx: Option<usize>| {
                                    let val = match idx.unwrap_or(0) {
                                        1 => "message",
                                        2 => "keyword",
                                        3 => "interval",
                                        _ => "manual",
                                    };
                                    Message::GroupWs(Action::ScriptTriggerSelected(val.to_owned()))
                                }),
                            ),
                            label(
                                "Tham số trigger (từ khóa / số phút)",
                                12.5,
                                palette.secondary(),
                                FontWeight::SEMI_BOLD,
                            ),
                            TextBox::new()
                                .text(&self.group_ws.script_arg)
                                .placeholder_text("Tùy chọn...")
                                .on_text_changed(context.callback(|v: Rc<str>| {
                                    Message::GroupWs(Action::ScriptArgChanged(v.to_string()))
                                })),
                            super::views::zalo_switch(
                                "Bật script",
                                self.group_ws.script_enabled,
                                palette,
                                context.callback(|v: bool| {
                                    Message::GroupWs(Action::ScriptEnabledToggled(v))
                                }),
                            ),
                            label("Mã Rhai", 12.5, palette.secondary(), FontWeight::SEMI_BOLD),
                            TextBox::new()
                                .text(&self.group_ws.script_code)
                                .accepts_return(true)
                                .text_wrapping(TextWrapping::NoWrap)
                                .min_height(180.0)
                                .max_height(320.0)
                                .on_text_changed(context.callback(|v: Rc<str>| {
                                    Message::GroupWs(Action::ScriptCodeChanged(v.to_string()))
                                })),
                        )),
                    ),
            )
            .into();
        let footer: View = StackPanel::new()
            .orientation(Orientation::Horizontal)
            .horizontal_alignment(HorizontalAlignment::Right)
            .spacing(8.0)
            .children((
                zalo_neutral_button("Hủy", palette)
                    .on_click(context.message(Message::GroupWs(Action::CloseScriptEditor))),
                zalo_primary_button("Lưu script", palette)
                    .on_click(context.message(Message::GroupWs(Action::SaveScript))),
            ))
            .into();
        let title = if self.group_ws.script_editing_id.is_some() {
            "Chỉnh sửa script"
        } else {
            "Tạo script mới"
        };
        let modal_w = (self.window_width - 40.0).clamp(320.0, 560.0);
        let max_h = (self.window_height - 64.0).clamp(240.0, 640.0);
        vec![Grid::new()
            .horizontal_alignment(HorizontalAlignment::Stretch)
            .vertical_alignment(VerticalAlignment::Stretch)
            .children((
                Border::new()
                    .background(Brush::Solid(Color::argb(140, 0, 0, 0)))
                    .on_pointer_pressed(
                        context.callback(|_: PointerEventInfo| {
                            Message::GroupWs(Action::CloseScriptEditor)
                        }),
                    ),
                Border::new()
                    .width(modal_w)
                    .max_height(max_h)
                    .horizontal_alignment(HorizontalAlignment::Center)
                    .vertical_alignment(VerticalAlignment::Center)
                    .background(palette.header())
                    .border_brush(palette.border_brush())
                    .border_thickness(1.0)
                    .corner_radius(10.0)
                    .content(
                        Grid::new()
                            .rows([GridLength::Auto, GridLength::STAR, GridLength::Auto])
                            .children((
                                Border::new()
                                    .grid_row(0)
                                    .border_brush(palette.border_subtle_brush())
                                    .border_thickness(Thickness::new(0.0, 0.0, 0.0, 1.0))
                                    .padding(Thickness::new(16.0, 12.0, 12.0, 12.0))
                                    .content(
                                        Grid::new()
                                            .columns([GridLength::STAR, GridLength::Auto])
                                            .children((
                                                label(
                                                    title,
                                                    15.5,
                                                    palette.primary(),
                                                    FontWeight::SEMI_BOLD,
                                                )
                                                .vertical_alignment(VerticalAlignment::Center),
                                                zalo_icon_button(
                                                    ZaloIcon::Close,
                                                    14.0,
                                                    palette.text_secondary,
                                                    palette,
                                                )
                                                .grid_column(1)
                                                .on_click(context.message(Message::GroupWs(
                                                    Action::CloseScriptEditor,
                                                ))),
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
                    ),
            ))
            .into()]
    }
}

pub(super) fn vanish_label_and_secs() -> &'static [(&'static str, i64)] {
    &[
        ("Tắt", 0),
        ("30 giây", 30),
        ("5 phút", 300),
        ("1 giờ", 3600),
        ("24 giờ", 86400),
        ("7 ngày", 604800),
    ]
}

pub(super) fn vanish_index(setting: Option<&VanishSetting>) -> usize {
    let secs = setting.map_or(0, |s| s.duration_sec.max(0));
    vanish_label_and_secs()
        .iter()
        .position(|&(_, d)| d == secs)
        .unwrap_or(0)
}
