use super::*;

const ACCOUNT: &str = "987650001";
const THREAD: &str = "987650002";
const STICKER_THREAD: &str = "1000599";
const STICKER_MESSAGE: &str = "offline-sticker";
const STEPS: u8 = 35;

thread_local! {
    static RUNNING: Cell<bool> = const { Cell::new(false) };
    static ACCEPT_TEST_COMMANDS: Cell<bool> = const { Cell::new(false) };
    static QUEUED_STICKERS: Cell<u32> = const { Cell::new(0) };
    static QUEUED_REACTIONS: Cell<u32> = const { Cell::new(0) };
}

pub(super) fn is_running() -> bool {
    RUNNING.get()
}

pub(super) fn queue_test_command(cmd: &WorkerCmd) -> bool {
    if !ACCEPT_TEST_COMMANDS.get() {
        return false;
    }
    match cmd {
        WorkerCmd::SendSticker { to_id, .. } if to_id == STICKER_THREAD => {
            QUEUED_STICKERS.set(QUEUED_STICKERS.get() + 1);
            true
        }
        WorkerCmd::SuggestComposerStickers { keyword } => keyword == "hihi",
        WorkerCmd::React { to_id, msg, .. }
            if to_id == STICKER_THREAD && msg.id == STICKER_MESSAGE =>
        {
            QUEUED_REACTIONS.set(QUEUED_REACTIONS.get() + 1);
            true
        }
        WorkerCmd::SendAttachments {
            upload_batch_id, ..
        } => upload_batch_id.is_some(),
        _ => false,
    }
}

pub(in crate::winui) fn run() -> anyhow::Result<()> {
    RUNNING.set(true);
    let result = windows_reactor::App::run_component::<WinUiApp>(()).map_err(Into::into);
    RUNNING.set(false);
    result
}

fn fixture() -> Vec<Thread> {
    let text = format!("@Kiểm thử\n{}", "Nội dung thử\n".repeat(880));
    let messages = (0..480)
        .map(|index| ChatMessage {
            id: format!("message-{index}"),
            text: text.clone(),
            sender: "Thành viên".into(),
            ts: 1_700_000_000 + index,
            is_pinned: true,
            history_source: Some(serde_json::json!({"meta":{"mentionsList":[{"pos":0,"len":9}]}})),
            ..Default::default()
        })
        .collect();
    let mut threads = vec![Thread {
        id: THREAD.into(),
        name: "Probe conversation".into(),
        is_group: true,
        messages,
        ..Default::default()
    }];
    threads.extend((0..6_000).map(|index| Thread {
        id: (1_000_000 + index).to_string(),
        name: format!("Synthetic contact {index}"),
        presentation: crate::chat::SidebarPresentation {
            is_friend: Some(true),
            ..Default::default()
        },
        ..Default::default()
    }));
    if let Some(thread) = threads
        .iter_mut()
        .find(|thread| thread.id == STICKER_THREAD)
    {
        thread.name = "Nhãn dán thử nghiệm".into();
        thread.is_group = true;
        thread.messages.push(ChatMessage {
            id: STICKER_MESSAGE.into(),
            kind: crate::message_model::MessageKind::Sticker,
            sender: "Offline UI probe".into(),
            is_outgoing: true,
            time: "09:14".into(),
            ts: 1_700_000_000,
            delivery: crate::message_model::DeliveryState::Read,
            sticker_id: Some(999004),
            sticker_cate_id: Some(crate::gui::stickers::AMI_FAT_CAT_CATE_ID),
            ..Default::default()
        });
    }
    threads
}

impl WinUiApp {
    pub(super) fn start_fixture(&mut self, context: &ComponentContext<Self>) {
        self.settings.render_markdown = true;
        self.settings.enable_notifications = false;
        self.settings.suggest_stickers_while_typing = true;
        self.settings.enable_sticker_keyword_search = true;
        self.queue_fixture_step(0, context);
    }

    fn queue_fixture_step(&mut self, step: u8, context: &ComponentContext<Self>) {
        self.fixture_timer = Some(
            context.set_local_timeout(Duration::from_millis(750), move || Message::Fixture(step)),
        );
    }

    fn confirm_fixture_reaction(&mut self, code: &str, r_type: i32, sequence: i64) {
        self.handle_worker_event(WorkerEvent::ReactionEvents(vec![
            crate::reactions::ReactionEvent {
                message_id: STICKER_MESSAGE.into(),
                thread_id: STICKER_THREAD.into(),
                sender_id: ACCOUNT.into(),
                event_id: sequence.to_string(),
                r_type,
                emoji: code.into(),
                ts: 1_700_000_000 + sequence,
                ..Default::default()
            },
        ]));
    }

    pub(super) fn run_fixture_step(&mut self, step: u8, context: &ComponentContext<Self>) {
        self.fixture_timer = None;
        eprintln!("Fixture step {step}");
        let epoch = self.active_account_epoch;
        let sticker = || message_actions::Target::new(STICKER_THREAD, STICKER_MESSAGE, epoch);
        let escape = KeyEventInfo {
            key: VirtualKey::ESCAPE,
            original_key: VirtualKey::ESCAPE,
            status: PhysicalKeyStatus::default(),
            modifiers: InputModifiers::NONE,
        };
        match step {
            0 => self.handle_worker_event(WorkerEvent::LoginSuccess {
                name: "Offline UI probe".into(),
                uin: ACCOUNT.into(),
                avatar: None,
            }),
            1 => {
                self.handle_worker_event(WorkerEvent::ThreadsUpdated {
                    account: ACCOUNT.into(),
                    epoch: self.active_account_epoch,
                    threads: fixture(),
                    live: false,
                });
                self.mark_sidebar_dirty();
            }
            2 => {
                assert_eq!(self.threads.len(), 6001);
                assert_eq!(self.selected_thread_id.as_deref(), Some(THREAD));
                self.handle_worker_event(WorkerEvent::LoginSuccess {
                    name: "Offline UI probe refreshed".into(),
                    uin: ACCOUNT.into(),
                    avatar: None,
                });
                assert_eq!(self.threads.len(), 6001);
                self.dispatch_message(Message::LoadOlder, context);
            }
            3 => {
                assert_eq!(self.message_window, 160);
                self.message_window = 400;
                self.pinned_expanded = true;
            }
            4 => {
                assert_eq!(self.selected_thread().map(|t| t.messages.len()), Some(480));
                self.select_workspace(social::Workspace::Contacts);
            }
            5 => {
                self.select_workspace(social::Workspace::Chat);
                self.open_thread(STICKER_THREAD.into());
            }
            6 => {
                self.composer_text = "Still editing".into();
                let path = std::env::current_dir()
                    .unwrap_or_default()
                    .join("offline-drop.png");
                assert!(
                    image::RgbaImage::from_pixel(4, 4, image::Rgba([255, 0, 0, 255]))
                        .save(&path)
                        .is_ok()
                );
                let item = DroppedStorageItem {
                    name: "offline-drop.png".into(),
                    path: path.to_string_lossy().into(),
                };
                self.accept_attachment_drop(
                    attachments::DropZone::Preview,
                    self.attachment_revision,
                    DroppedData::StorageItems(vec![item]),
                    context,
                );
            }
            7 => {
                assert_eq!(self.pending_attachments.len(), 1);
                assert!(self.pending_attachments[0].preview.is_some());
                assert_eq!(self.composer_text, "Still editing");
                self.dispatch_message(Message::SendComposer, context);
                assert_eq!(self.pending_attachments.len(), 1);
                assert_eq!(self.composer_text, "Still editing");
                let path = self.pending_attachments[0].path.clone();
                let stale = self.attachment_revision;
                self.open_thread(THREAD.into());
                self.finish_attachment_input(
                    attachments::DropZone::QuickSend,
                    stale,
                    attachments::InputResult::Files(
                        vec![attachments::PendingFile {
                            path,
                            preview: None,
                        }],
                        0,
                    ),
                );
                assert!(self.pending_attachments.is_empty());
            }
            8 => {
                self.open_thread(STICKER_THREAD.into());
                self.info_sidebar.open = true;
                self.banner = None;
                self.seed_sticker_fixture();
                self.dispatch_message(Message::ComposerChanged("hihi".into()), context);
            }
            9 => {
                assert_eq!(self.composer_text, "hihi");
                assert!(self.suggested_stickers().len() > 4);
                self.dispatch_message(Message::HoverMessageActions(sticker(), true), context);
            }
            10 => {
                assert!(self.hovered_message_actions.as_ref() == Some(&sticker()));
                self.dispatch_message(Message::HoverMessageActions(sticker(), false), context);
                self.dispatch_message(Message::FocusMessageActions(sticker(), true), context);
            }
            11 => {
                assert!(self.focused_message_actions.as_ref() == Some(&sticker()));
                self.dispatch_message(Message::ShowReactionPicker(sticker(), true), context);
            }
            12 => {
                assert!(self.open_message_reactions.as_ref() == Some(&sticker()));
                assert!(self.root_key_down.call(escape));
            }
            13 => {
                assert!(self.open_message_reactions.is_none());
                assert!(self.selected_thread().is_some());
                assert!(!self.suggested_stickers().is_empty());
                assert_eq!(self.composer_text, "hihi");
                self.dispatch_message(Message::FocusMessageActions(sticker(), false), context);
                self.dispatch_message(Message::ComposerChanged("hihihi".into()), context);
            }
            14 => {
                assert!(!self.suggested_stickers().is_empty());
                self.dispatch_message(Message::ComposerChanged("hihi @".into()), context);
            }
            15 => {
                assert!(self.suggested_stickers().is_empty());
                self.dispatch_message(Message::ComposerChanged("/hihi".into()), context);
            }
            16 => {
                assert!(self.suggested_stickers().is_empty());
                self.dispatch_message(Message::ComposerChanged("hihi".into()), context);
                self.dispatch_message(
                    Message::ComposerTool(composer_tools::Action::TogglePopover(
                        composer_tools::Popover::StickerEmoji(composer_tools::PickerTab::Sticker),
                    )),
                    context,
                );
            }
            17 => {
                assert!(self.suggested_stickers().is_empty());
                assert!(self.root_key_down.call(escape));
            }
            18 => {
                let items = self.suggested_stickers();
                assert!(!items.is_empty());
                let item = &items[0];
                self.dispatch_message(
                    Message::ComposerTool(composer_tools::Action::SendSuggestedSticker {
                        thread_id: STICKER_THREAD.into(),
                        draft: "hihi".into(),
                        epoch,
                        sticker_id: item.sticker_id,
                        cate_id: item.cate_id,
                        sticker_type: item.sticker_type,
                    }),
                    context,
                );
                assert_eq!(self.composer_text, "hihi");
                assert!(self.banner.is_some());
                self.banner = None;
                if let Some(thread) = self.threads.iter_mut().find(|t| t.id == STICKER_THREAD) {
                    thread.messages[0].reactions.push("👍".into());
                }
            }
            19 => {
                assert!(self.root_key_down.call(escape));
            }
            20 => {
                assert!(self.selected_thread().is_none());
                assert!(self.suggested_stickers().is_empty());
                assert!(!self.info_sidebar.open);
                assert!(self.composer_text.is_empty());
                assert_eq!(
                    self.drafts.get(STICKER_THREAD).map(String::as_str),
                    Some("hihi")
                );
                assert!(!self.root_key_down.call(escape));
                self.handle_worker_event(WorkerEvent::ThreadsUpdated {
                    account: ACCOUNT.into(),
                    epoch,
                    threads: Vec::new(),
                    live: false,
                });
                self.ensure_selection();
                assert!(self.selected_thread().is_none());
            }
            21 => {
                self.dispatch_message(Message::SelectThread(STICKER_THREAD.into()), context);
                assert_eq!(self.selected_thread_id.as_deref(), Some(STICKER_THREAD));
                assert_eq!(self.composer_text, "hihi");
            }
            22 => {
                assert!(!self.suggested_stickers().is_empty());
            }
            23 => {
                let board_event =
                    |account: &str, epoch, result, user_initiated| WorkerEvent::BoardPinsUpdated {
                        account: account.into(),
                        epoch,
                        thread_id: STICKER_THREAD.into(),
                        result,
                        user_initiated,
                    };
                let topic = crate::chat::BoardTopic {
                    id: "history-pin".into(),
                    server_message_id: Some("456789".into()),
                    title: "Pinned before history".into(),
                    ..Default::default()
                };
                self.handle_worker_event(board_event(ACCOUNT, epoch, Ok(vec![topic]), true));
                let Some(thread) = self.selected_thread() else {
                    panic!("Missing sticker thread")
                };
                assert_eq!(
                    self.pinned_message_previews(thread, 80),
                    ["Pinned before history"]
                );
                assert!(thread.messages.iter().all(|message| !message.is_pinned));

                self.handle_worker_event(WorkerEvent::ThreadsUpdated {
                    account: ACCOUNT.into(),
                    epoch,
                    threads: vec![Thread {
                        id: STICKER_THREAD.into(),
                        is_group: true,
                        messages: vec![ChatMessage {
                            id: "456789".into(),
                            sender: "Offline user".into(),
                            text: "Loaded from history".into(),
                            ts: 1_600_000_000,
                            ..Default::default()
                        }],
                        ..Default::default()
                    }],
                    live: false,
                });
                self.banner = None;
                self.handle_worker_event(board_event(
                    ACCOUNT,
                    epoch,
                    Err("Lỗi thử nghiệm".into()),
                    false,
                ));
                assert!(self.banner.is_none());
                self.handle_worker_event(board_event(
                    ACCOUNT,
                    epoch,
                    Err("Lỗi thử nghiệm".into()),
                    true,
                ));
                assert!(self.banner.is_some());
                self.handle_worker_event(board_event("987650999", epoch, Ok(Vec::new()), false));
                self.handle_worker_event(board_event(
                    ACCOUNT,
                    epoch.wrapping_sub(1),
                    Ok(Vec::new()),
                    false,
                ));
                let Some(thread) = self.selected_thread() else {
                    panic!("Missing sticker thread")
                };
                assert_eq!(
                    self.pinned_message_previews(thread, 80),
                    ["Offline user: Loaded from history"]
                );
                assert!(thread
                    .messages
                    .iter()
                    .any(|message| message.board_topic_id == "history-pin"));

                self.handle_worker_event(board_event(ACCOUNT, epoch, Ok(Vec::new()), true));
                let Some(thread) = self.selected_thread() else {
                    panic!("Missing sticker thread")
                };
                assert!(self.pinned_message_previews(thread, 80).is_empty());
                assert!(thread.messages.iter().all(|message| !message.is_pinned));
            }
            24 => {
                ACCEPT_TEST_COMMANDS.set(true);
                self.request_sticker_suggestions("hihi".into());
                let fake = crate::chat::StickerItem {
                    sticker_id: 1,
                    cate_id: 888,
                    ..Default::default()
                };
                let suggestions =
                    |account: &str, epoch, keyword: &str| WorkerEvent::ComposerStickerSuggestions {
                        account: account.into(),
                        epoch,
                        keyword: keyword.into(),
                        items: vec![fake.clone()],
                    };
                self.handle_worker_event(suggestions("987650999", epoch, "hihi"));
                self.handle_worker_event(suggestions(ACCOUNT, epoch.wrapping_sub(1), "hihi"));
                assert!(self
                    .suggested_stickers()
                    .iter()
                    .all(|item| item.sticker_id != fake.sticker_id));
                self.dispatch_message(Message::ComposerChanged("/hihi".into()), context);
                self.sync_sticker_suggestions(context);
                self.handle_worker_event(suggestions(ACCOUNT, epoch, "hihi"));
                assert!(self.suggested_stickers().is_empty());
                self.dispatch_message(Message::ComposerChanged("hihi".into()), context);
                self.sync_sticker_suggestions(context);
                assert!(self
                    .suggested_stickers()
                    .iter()
                    .any(|item| item.sticker_id == fake.sticker_id));
                let item = self.suggested_stickers().remove(0);
                let suggestion = |draft: &str| {
                    Message::ComposerTool(composer_tools::Action::SendSuggestedSticker {
                        thread_id: STICKER_THREAD.into(),
                        draft: draft.into(),
                        epoch,
                        sticker_id: item.sticker_id,
                        cate_id: item.cate_id,
                        sticker_type: item.sticker_type,
                    })
                };
                self.dispatch_message(suggestion("hihihi"), context);
                assert_eq!(QUEUED_STICKERS.get(), 0);
                self.dispatch_message(
                    Message::ComposerTool(composer_tools::Action::SendSticker {
                        sticker_id: item.sticker_id,
                        cate_id: item.cate_id,
                        sticker_type: item.sticker_type,
                    }),
                    context,
                );
                assert_eq!(QUEUED_STICKERS.get(), 1);
                assert_eq!(self.composer_text, "hihi");
                self.dispatch_message(suggestion("hihi"), context);
                assert_eq!(QUEUED_STICKERS.get(), 2);
                assert!(self.composer_text.is_empty());
                ACCEPT_TEST_COMMANDS.set(false);
            }
            25 => {
                self.open_thread(STICKER_THREAD.into());
                self.pending_attachments.push(attachments::PendingFile {
                    path: PathBuf::from("fixture-video.mp4"),
                    preview: None,
                });
                ACCEPT_TEST_COMMANDS.set(true);
                self.dispatch_message(Message::SendComposer, context);
                ACCEPT_TEST_COMMANDS.set(false);
                assert!(self.pending_attachments.is_empty());
                assert_eq!(self.attachment_uploads.len(), 1);
                let Some((&id, upload)) = self.attachment_uploads.first_key_value() else {
                    panic!("Missing fixture upload");
                };
                assert_eq!(upload.thread_id, STICKER_THREAD);
                assert_eq!(upload.progress.total_bytes, 0);
                let event = GuiEvent::AttachmentUpload {
                    batch_id: id,
                    progress: Some(crate::gui::attachments::UploadProgress {
                        file_name: "fixture-video.mp4".into(),
                        file_number: 1,
                        file_count: 1,
                        confirmed_bytes: 1024,
                        total_bytes: 4096,
                    }),
                };
                if let Some(event) = prepare_gui_event(event) {
                    self.handle_worker_event(event);
                }
            }
            26 => {
                let Some((&id, upload)) = self.attachment_uploads.first_key_value() else {
                    panic!("Missing fixture upload");
                };
                assert_eq!(upload.progress.confirmed_bytes, 1024);
                self.open_thread(THREAD.into());
                assert!(self.attachment_uploads.contains_key(&id));
                self.handle_worker_event(WorkerEvent::AttachmentUpload {
                    batch_id: id.wrapping_add(1),
                    progress: None,
                });
                assert!(self.attachment_uploads.contains_key(&id));
                self.open_thread(STICKER_THREAD.into());
            }
            27 => {
                let Some((&batch_id, _)) = self.attachment_uploads.first_key_value() else {
                    panic!("Missing fixture upload");
                };
                self.handle_worker_event(WorkerEvent::AttachmentUpload {
                    batch_id,
                    progress: None,
                });
                assert!(self.attachment_uploads.is_empty());
            }
            28 => {
                self.info_sidebar.open = false;
                self.settings.animations_enabled = true;
                self.confirm_fixture_reaction("👍", 3, 1);
                self.dispatch_message(Message::ShowReactionPicker(sticker(), true), context);
                assert!(self.open_message_reactions.is_some());
            }
            29 | 31 => {
                let origin = message_actions::ReactionOrigin::Picker(1);
                let code = crate::gui::REACTION_LIST[1].0;
                let previous_id = self.reaction_burst_id;
                let enabled = step == 29;
                eprintln!("Fixture heart selection (animations enabled: {enabled})");
                ACCEPT_TEST_COMMANDS.set(true);
                self.dispatch_message(Message::QuickReact(sticker(), code, origin), context);
                ACCEPT_TEST_COMMANDS.set(false);
                let count = if enabled { 1 } else { 2 };
                assert_eq!(QUEUED_REACTIONS.get(), count);
                assert!(self.open_message_reactions.is_none());
                if enabled && !crate::winui::prefers_reduced_motion() {
                    assert!(self.reaction_burst.is_some());
                    assert!(self.reaction_burst_timer.is_some());
                    self.dispatch_message(Message::AdvanceReactionBurst(previous_id), context);
                    assert!(self.reaction_burst.is_some());
                } else {
                    assert!(self.reaction_burst.is_none());
                    assert!(self.reaction_burst_timer.is_none());
                }
                self.confirm_fixture_reaction(code, 5, i64::from(count) + 1);
                assert!(self.selected_thread().is_some_and(|thread| {
                    thread.messages.iter().any(|message| {
                        message.id == STICKER_MESSAGE
                            && message.reaction_summaries.iter().any(|summary| {
                                summary.emoji == code && summary.count == u64::from(count)
                            })
                    })
                }));
            }
            30 => {
                assert!(self.reaction_burst.is_none());
                assert!(self.reaction_burst_timer.is_none());
                self.settings.animations_enabled = false;
                self.dispatch_message(Message::ShowReactionPicker(sticker(), true), context);
                assert!(self.open_message_reactions.is_some());
            }
            32 => {
                assert!(self.reaction_burst.is_none());
                assert!(self.reaction_burst_timer.is_none());
                self.settings.animations_enabled = true;
                self.dispatch_message(Message::HoverMessageActions(sticker(), true), context);
            }
            33 => {
                let quick = || {
                    Message::QuickReact(sticker(), "👍", message_actions::ReactionOrigin::Trigger)
                };
                ACCEPT_TEST_COMMANDS.set(true);
                self.dispatch_message(quick(), context);
                let first_id = self.reaction_burst_id;
                self.dispatch_message(quick(), context);
                ACCEPT_TEST_COMMANDS.set(false);
                assert_eq!(QUEUED_REACTIONS.get(), 4);
                if !crate::winui::prefers_reduced_motion() {
                    assert_ne!(self.reaction_burst_id, first_id);
                    self.dispatch_message(Message::AdvanceReactionBurst(first_id), context);
                    assert!(self.reaction_burst.is_some());
                }
            }
            34 => {
                assert!(self.reaction_burst.is_none());
                assert!(self.reaction_burst_timer.is_none());
                eprintln!("Offline fixture completed");
                assert!(context.close_window());
            }
            _ => unreachable!(),
        }
        if step + 1 < STEPS {
            self.queue_fixture_step(step + 1, context);
        }
    }

    fn seed_sticker_fixture(&mut self) {
        let Some((_, items)) = crate::gui::stickers::instant_contextual_stickers("hihi") else {
            panic!("Missing sticker presets");
        };
        for (index, item) in items.iter().enumerate() {
            if let Some((_, png, _)) =
                crate::gui::stickers::get_ami_fat_cat_gif(999001 + index as u64 % 15)
            {
                self.images.insert(
                    format!("stk_{}_{}", item.cate_id, item.sticker_id),
                    EncodedImage::from_static(png),
                );
            }
        }
        if let Some((_, png, _)) = crate::gui::stickers::get_ami_fat_cat_gif(999004) {
            self.images.insert(
                format!("stk_{}_999004", crate::gui::stickers::AMI_FAT_CAT_CATE_ID),
                EncodedImage::from_static(png),
            );
        }
    }
}
