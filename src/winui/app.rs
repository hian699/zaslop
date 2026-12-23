use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, TryRecvError};
use std::sync::Arc;
use std::time::{Duration, Instant};

use windows_reactor::*;

use crate::chat::{ChatMessage, Thread};
use crate::gui::{AppSettings, GuiEvent, GuiTx, LocalHistoryRequest, UpdateCheckResult, WorkerCmd};
use std::cell::Cell;
use std::rc::Rc;

use super::take_bootstrap;
use super::util::{now_unix, truncate_chars, Palette};
use super::WinUiBootstrap;

pub(super) struct PendingJumpScroll {
    pub(super) seq: u64,
    pub(super) thread_id: String,
    pub(super) message_id: String,
    pub(super) from_pin: bool,
    pub(super) history_requested: bool,
    pub(super) retries: u8,
}

const MY_DOCUMENTS: &str = "My Documents";

mod assets;
mod attachments;
mod calls;
mod chat_tools_ui;
mod composer_tools;
mod devtools;
mod events;
mod group_workspace;
mod info_sidebar;
mod lock;
mod media;
mod media_window;
mod message_actions;
mod message_search;
#[cfg(feature = "winui-offline-fixture")]
pub(super) mod offline_fixture;
mod popup_menu;
mod rich_messages;
mod settings_views;
mod shell;
mod sidebar_org;
mod social;
mod sync;
mod toast;
mod video;
mod viewers;
mod views;

pub(super) struct PendingToast {
    pub(super) thread_id: String,
    pub(super) is_group: bool,
    pub(super) title: Option<String>,
    pub(super) subtitle: Option<String>,
    pub(super) body: String,
    pub(super) avatar_key: Option<String>,
    pub(super) photo_key: Option<String>,
    pub(super) allow_reply: bool,
    pub(super) deadline: Instant,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum LoginTab {
    Qr,
    Password,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum ThreadFilter {
    All,
    Unread,
    Personal,
    Group,
    Other,
    Strangers,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum QrState {
    Loading,
    Ready,
    Scanned,
    Failed,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum BannerKind {
    Info,
    Success,
    Warning,
    Error,
}

#[derive(Clone)]
pub(super) struct Banner {
    pub(super) kind: BannerKind,
    pub(super) text: String,
    pub(super) expires_at: Option<Instant>,
}

pub(super) enum WorkerEvent {
    ChatToolsFinished(String, u64, Result<super::chat_tools::Snapshot, String>),
    MessageSearchFinished(String, u64, u64, message_search::SearchResult),
    ScheduledListUpdated(String, u64),
    ScheduledMessageSent {
        uin: String,
        epoch: u64,
        client_message_id: String,
        thread_id: String,
        text: String,
        msg_id: String,
    },
    QrReady {
        timeout_secs: u64,
        png: Option<EncodedImage>,
    },
    QrScanned(String),
    QrFailed(String),
    LoginSuccess {
        name: String,
        uin: String,
        avatar: Option<String>,
    },
    LoginFailed(String),
    FriendsLoaded {
        account: String,
        epoch: u64,
        ids: HashSet<String>,
    },
    TimelineLoaded {
        account: String,
        epoch: u64,
        result: social::TimelineResult,
    },
    ProfileLoaded(
        String,
        u64,
        String,
        Result<crate::feed::SocialUserProfile, String>,
    ),
    SocialAvatarsLoaded(String, u64, Result<Vec<crate::feed::FeedMedia>, String>),
    ThreadsUpdated {
        account: String,
        epoch: u64,
        threads: Vec<Thread>,
        live: bool,
    },
    HistoryThreadsLoaded {
        account: String,
        epoch: u64,
        threads: Vec<Thread>,
        user_initiated: bool,
        window_edge_ts: Option<i64>,
    },
    LocalHistoryLoaded {
        request: LocalHistoryRequest,
        thread: Option<Thread>,
    },
    MessageSent {
        client_message_id: String,
        thread_id: String,
        text: String,
        msg_id: String,
    },
    QuoteSent {
        client_message_id: String,
        thread_id: String,
        text: String,
        msg_id: String,
        quoted: ChatMessage,
    },
    SendFailed {
        thread_id: String,
        text: String,
        error: String,
    },
    AttachmentSent {
        thread_id: String,
        message: ChatMessage,
    },
    AttachmentUpload {
        batch_id: u64,
        progress: Option<crate::gui::attachments::UploadProgress>,
    },
    ForwardFinished(String, Option<String>),
    BackupImageFetched {
        scope: Arc<crate::gui::BackupMediaScope>,
        key: String,
        png: Option<EncodedImage>,
    },
    VoiceStarted(crate::audio::VoicePlaybackHandle),
    VoiceFailed(String, String),
    MediaSaved(String, Result<(String, String), String>),
    ImageReady {
        key: String,
        png: Option<EncodedImage>,
    },
    CallVideoFrame {
        key: String,
        png: EncodedImage,
    },
    ImageFailed {
        key: String,
    },
    Disconnected,
    SessionExpired(String),
    SessionUnreachable(String),
    LoggedOut,
    StatusUpdate(String),
    Typing(Vec<crate::chat::TypingEvent>),
    RefreshFinished {
        threads: usize,
        messages: usize,
        errors: Vec<String>,
        manual: bool,
    },
    UpdateCheckFinished {
        result: Result<UpdateCheckResult, String>,
        silent: bool,
    },
    UpdateDownloadStatus {
        downloading: bool,
        message: String,
    },
    UpdateDownloadProgress {
        downloaded: u64,
        total: u64,
    },
    UpdateAppliedAndRestarting(String),
    ReactionEvents(Vec<crate::reactions::ReactionEvent>),
    ReactionFinished {
        uin: String,
        epoch: u64,
        thread_id: String,
        msg_id: String,
        ts: i64,
        result: Result<String, String>,
    },
    MessageDeleted {
        thread_id: String,
        msg_id: String,
        ts: i64,
    },
    MessageDeletionsSynced {
        account: String,
        epoch: u64,
        deletions: Vec<crate::chat::MessageDeletion>,
    },
    MessageRecalled {
        thread_id: String,
        msg_id: String,
        ts: i64,
    },
    MessagePinResult {
        account: String,
        epoch: u64,
        thread_id: String,
        msg_id: String,
        pin: bool,
        topic_id: String,
        error: Option<String>,
    },
    ThreadRenamed {
        uin: String,
        epoch: u64,
        thread_id: String,
        new_name: String,
        removed: bool,
        error: Option<String>,
    },
    StickerStoreLoaded(Vec<crate::chat::StickerPackInfo>),
    StickerPackItemsLoaded {
        cate_id: u64,
        items: Vec<crate::chat::StickerItem>,
    },
    StickerSearchResults {
        keyword: String,
        items: Vec<crate::chat::StickerItem>,
    },
    ComposerStickerSuggestions {
        account: String,
        epoch: u64,
        keyword: String,
        items: Vec<crate::chat::StickerItem>,
    },
    GifTrendingLoaded(Vec<crate::chat::GifItem>),
    GifSearchResults {
        keyword: String,
        items: Vec<crate::chat::GifItem>,
    },
    StickerSent {
        client_message_id: String,
        thread_id: String,
        msg_id: String,
        sticker_id: u64,
        cate_id: u64,
        sticker_type: u32,
    },
    QuickMessagesLoaded(Vec<crate::chat::QuickMessageItem>),
    BankAccountsLoaded {
        accounts: Vec<crate::chat::BankAccountItem>,
        banks: Vec<crate::chat::BankInfo>,
    },
    ComposerToolResult {
        kind: String,
        ok: bool,
        message: String,
    },
    BoardPinsUpdated {
        account: String,
        epoch: u64,
        thread_id: String,
        result: Result<Vec<crate::chat::BoardTopic>, String>,
        user_initiated: bool,
    },
    MessageEdited {
        thread_id: String,
        old_msg_id: String,
        new_text: String,
        new_msg_id: String,
        new_ts: i64,
    },
    VanishExpired {
        thread_id: String,
        expired_ids: Vec<String>,
    },
    MuteSnapshot {
        account: String,
        epoch: u64,
        mute_map: HashMap<String, i64>,
    },
    PinnedSnapshot {
        account: String,
        epoch: u64,
        pinned_ids: Vec<String>,
    },
    ConversationLabelsSynced {
        account: String,
        epoch: u64,
        snapshot: crate::chat::ConversationLabelsSnapshot,
    },
    ConversationLabelUpdateFailed {
        account: String,
        epoch: u64,
        error: String,
    },
    AttachmentsPrepared {
        files: Vec<attachments::PendingFile>,
        truncated: usize,
    },
    HistoryLoadFinished {
        thread_id: String,
        account_uin: String,
        completed: bool,
    },
    HistoryReachedStart {
        thread_id: String,
        account_uin: String,
    },
    ProxyUpdated(Result<Option<String>, String>),
    AccountSwitched {
        uin: String,
        epoch: u64,
        name: String,
        avatar: Option<String>,
        threads: Vec<Thread>,
    },
    AccountSwitchFailed(String),
    ScriptToast(String),
    SettingsSaveFailed,
    SettingsFlushed,
    SystemWakeDetected,
    PhoneLookupFinished(String, u64, Result<crate::chat::PhoneLookupResult, String>),
    FriendRequestFinished {
        uin: String,
        epoch: u64,
        user_id: String,
        result: Result<crate::chat::FriendshipStatus, String>,
        feedback: String,
    },
    GroupMembersLoaded(String, u64, String, Vec<crate::chat::SidebarMember>),
    CallStateChanged(String),
    IncomingCall(calls::Incoming),
    CallRejected(i64, String),
    ForgotLockSignedOut,
    LocalDataWiped,
    PhoneSyncProgress {
        uin: String,
        progress: f32,
        status: String,
    },
    PhoneSyncFinished(sync::PhoneSyncFinished),
    SyncFinished {
        added: usize,
        errors: Vec<String>,
        cancelled: bool,
    },
    BackupFileSelected {
        operation: Arc<crate::gui::BackupOperation>,
        path: Option<PathBuf>,
    },
    BackupKeyRecovered {
        operation: Arc<crate::gui::BackupOperation>,
        result: Result<zeroize::Zeroizing<String>, String>,
    },
    BackupProgress {
        operation: Arc<crate::gui::BackupOperation>,
        phase: String,
    },
    BackupImportFinished {
        operation: Arc<crate::gui::BackupOperation>,
        result: Result<(crate::backup::BackupImportSummary, Vec<Thread>, bool), String>,
    },
    SeenEventsReceived(Vec<crate::chat::SeenEvent>),
    ReadPointsSynced {
        account: String,
        epoch: u64,
        points: Vec<crate::unread::ClearUnreadEvent>,
    },
    MuteEventsReceived {
        account: String,
        epoch: u64,
        events: Vec<crate::chat::MuteControlEvent>,
    },
    BackgroundAccountActivity(crate::background_accounts::BackgroundActivity),
    HistoryStatusUpdate {
        text: String,
        account_uin: String,
    },
    VoicePlaybackFallback {
        msg_id: String,
        notice: String,
    },
    StickerSuggestKeywordsLoaded(Vec<String>),
    FriendStatusChecked {
        uin: String,
        epoch: u64,
        user_id: String,
        status: crate::chat::FriendshipStatus,
        online: Option<(bool, String)>,
        is_oa: bool,
    },
    ArchivedChatStatusSynced {
        uin: String,
        activation_gen: u64,
        enabled: bool,
    },
    ArchivedChatStatusUpdated {
        uin: String,
        activation_gen: u64,
        enabled: bool,
        previous: bool,
        op_seq: u64,
        error: Option<String>,
    },
    ArchivedChatListSynced {
        uin: String,
        activation_gen: u64,
        items: Option<Vec<crate::chat::ArchivedChatItem>>,
        version: i64,
    },
    ArchivedThreadUpdated {
        uin: String,
        activation_gen: u64,
        thread_id: String,
        is_group: bool,
        archived: bool,
        previous_archived: bool,
        op_seq: u64,
        version: i64,
        synced_snapshot: Option<(Vec<crate::chat::ArchivedChatItem>, i64)>,
        error: Option<String>,
    },
    VanishSettingChanged {
        thread_id: String,
        duration_sec: i64,
        started_at_sec: i64,
    },
    GroupLeft {
        uin: String,
        activation_gen: u64,
        group_id: String,
        success: bool,
        error: Option<String>,
    },
    ReminderDue(Vec<crate::store::ReminderItem>),
    ReminderListUpdated,
    PollDetailLoaded {
        poll_id: String,
        result: Result<crate::poll::PollDetail, String>,
    },
    PollVoted {
        poll_id: String,
        result: Result<Vec<crate::poll::PollOption>, String>,
    },
    ZInstantCardLoaded {
        msg_id: String,
        card: crate::chat::OaRichCard,
    },
    LinkPreviewReady(crate::chat::LinkMetadata),
    MapImageReady {
        key: String,
        png: Option<EncodedImage>,
    },
    MapImageFailed {
        key: String,
        error: String,
    },
    MessageTranslated {
        thread_id: String,
        msg_id: String,
        text: String,
        generation: u64,
    },
    ScreenshotCaptured {
        path: PathBuf,
        width: u32,
        height: u32,
        png: Option<EncodedImage>,
    },
    PrintImageReady {
        request_id: u64,
        printers: Vec<crate::image_print::PrinterInfo>,
        image_bytes: Arc<Vec<u8>>,
        image_dims: (u32, u32),
        preview_png: Option<EncodedImage>,
    },
    PrintImageFailed {
        request_id: u64,
        printers: Vec<crate::image_print::PrinterInfo>,
        error: String,
    },
    ImagePrintFinished {
        request_id: u64,
        result: Result<String, String>,
    },
    PrintPageExported {
        request_id: u64,
        result: Result<(String, String), String>,
    },
    AlbumSaved {
        album_key: String,
        result: Result<(usize, usize, String), String>,
    },
    FileDownloaded(Result<(String, String), String>),
    DocPreviewReady {
        msg_id: String,
        text: String,
        thumb_png: Option<EncodedImage>,
        pages_png: Vec<Box<[u8]>>,
    },
    DocPreviewFailed {
        msg_id: String,
        err: String,
    },
    GroupNoteLoaded {
        thread_id: String,
        uin: String,
        note: Option<String>,
        watch: Vec<String>,
        error: Option<String>,
    },
    GroupNoteSaved {
        thread_id: String,
        saved_at_label: String,
        error: Option<String>,
    },
    GroupStatsReady {
        thread_id: String,
        uin: String,
        stats: crate::group_stats::GroupStats,
    },
    GroupSummaryReady {
        message: String,
    },
    ScriptLogsUpdated {
        thread_id: String,
    },
    ThreadScriptsLoaded {
        thread_id: String,
        scripts: Vec<crate::thread_script::ThreadScript>,
        logs: Vec<crate::thread_script::ScriptLog>,
    },
    ThreadScriptSaved {
        thread_id: String,
        close_editor: bool,
        ok: bool,
        toast: Option<String>,
        logs: Option<Vec<crate::thread_script::ScriptLog>>,
    },
    ThreadScriptRunResult {
        thread_id: String,
        output: String,
        outbox: Vec<crate::thread_script::OutboxMsg>,
        toasts: Vec<String>,
        is_group: bool,
        logs: Vec<crate::thread_script::ScriptLog>,
    },
}

pub(super) struct SidebarRowData {
    pub(super) key: String,
    pub(super) id: String,
    pub(super) display_name: String,
    pub(super) preview_prefix: String,
    pub(super) preview_kind: assets::PreviewIconKind,
    pub(super) preview: String,
    pub(super) time_text: String,
    pub(super) selected: bool,
    pub(super) pinned: bool,
    pub(super) muted: bool,
    pub(super) unread_badge: Option<String>,
    pub(super) marked_unread: bool,
    pub(super) is_typing: bool,
    pub(super) avatar: Option<EncodedImage>,
    pub(super) is_cloud: bool,
    pub(super) is_group: bool,
    pub(super) is_oa: bool,
    pub(super) is_system_zalo: bool,
    pub(super) label_color: Option<Color>,
    pub(super) label_name: Option<String>,
    pub(super) current_label_id: Option<i64>,
    pub(super) label_options: Vec<(i64, String)>,
    pub(super) is_archived: bool,
    pub(super) split_priority_enabled: bool,
    pub(super) folder_options: Vec<(String, bool)>,
}

#[derive(Clone)]
pub(super) enum Message {
    Tick,
    WorkerReady,
    #[cfg(feature = "winui-offline-fixture")]
    Fixture(u8),
    ShellEvent,
    DownloadFolderPicked(Option<PathBuf>),
    DismissSettingsBackdrop,
    ShellReady(usize),
    CloseToTrayToggled(bool),
    ColorSchemeChanged(ColorScheme),
    WindowSizeChanged(WindowSize),
    ChatViewportChanged(ScrollViewMetrics),
    ScrollToLatest,
    ClearHoveredMessageActions,
    FocusComposer,
    OpenExternalUrl(String),
    LoginTab(LoginTab),
    PhoneChanged(String),
    PasswordChanged(String),
    SubmitPassword,
    RequestQr,
    UnlockPasscodeChanged(String),
    TryUnlock,
    ConfirmLockReset,
    LockResetClosed(ContentDialogResult),
    LockSettings(lock::LockSettingsAction),
    ToggleSettings,
    AddAccount,
    SwitchAccount(String),
    DismissBanner,
    SearchChanged(String),
    FilterChanged(ThreadFilter),
    ToggleLabelFilter(i64),
    ClearLabelFilters,
    RefreshConversationLabels,
    AssignThreadLabel(String, bool, Option<i64>),
    SelectThread(String),
    ChatEscape,
    WorkspaceSelected(social::Workspace),
    Sync(sync::Action),
    SidebarRowMenu(String, String),
    TogglePinnedExpanded,
    SendQuickLike,
    ChatTools(chat_tools_ui::Action),
    InfoSidebar(info_sidebar::Action),
    GroupWs(group_workspace::Action),
    DevTools(devtools::Action),
    SettingsExt(settings_views::Action),
    ComposerTool(composer_tools::Action),
    MessageSearch(message_search::Action),
    SidebarOrg(sidebar_org::Action),
    RichMessage(rich_messages::Action),
    Viewer(viewers::Action),
    DraftsLoaded(String, u64, HashMap<String, String>),
    ContactSearchChanged(String),
    PhoneLookupChanged(String),
    FindContactByPhone,
    ChatWithFoundContact,
    ContactRequest(social::ContactRequest, String),
    ContactsSubtab(social::ContactsSubtab),
    TimelineSubtab(social::TimelineSubtab),
    TimelineFriendFilter(Option<String>),
    OpenTimelineLightbox(String, String),
    CloseTimelineLightbox,
    ReloadTimeline,
    OpenProfile(String, String),
    OpenMentionProfile(String, String, String),
    JumpScrollMeasured(u64),
    CloseProfile,
    ProfileCall(String),
    ProfileChat(String, String),
    ProfileCopyId(String),
    CopyPhone(String),
    ProfileOpenSettings,
    ReloadSocialAvatars,
    StartCall(String, bool),
    AnswerCall(bool),
    AnswerCallWithOptions(bool, bool),
    DeclineCallWithMessage(String),
    ToggleCallStageExpanded,
    ToggleCallSpeakerView,
    ToggleCallQuickReply,
    EndCall,
    ToggleMicrophone,
    ToggleCamera,
    ShowCallInvites,
    FilterCallInvites(String),
    InviteGroupMember(String),
    RefreshThreads,
    ThreadPin(String, bool),
    ThreadMute(String, bool),
    ThreadMarkUnread(String),
    ThreadHide(String),
    ComposerChanged(String),
    RequestStickerSuggestions(String),
    SendComposer,
    AttachImages,
    AttachFiles,
    AttachmentDrag(attachments::DropZone, bool),
    AttachmentDrop(attachments::DropZone, u64, DroppedData),
    PasteImage,
    AttachmentInputReady(attachments::DropZone, u64, attachments::InputResult),
    ClearAttachments,
    SaveMedia(String),
    ImageCopyPrepared(Arc<()>, u64, Result<media::ClipboardImage, String>),
    OpenPhoto(String),
    OpenVideo(String),
    MediaWindowAction(Arc<()>, media_window::Action),
    MediaWindowClosed(Arc<()>),
    VoiceToggle(String),
    VoiceStop,
    OpenDownloadFolder,
    RevealFileOrDownloadFolder(Option<PathBuf>),
    ChooseDownloadFolder,
    CancelReply,
    PickMention(String),
    MessageMenuAction(message_actions::Target, String),
    ShowReactionPicker(message_actions::Target, bool),
    AdvanceReactionPicker(u64),
    HoverMessageActions(message_actions::Target, bool),
    FocusMessageActions(message_actions::Target, bool),
    QuickReact(
        message_actions::Target,
        &'static str,
        message_actions::ReactionOrigin,
    ),
    AdvanceReactionBurst(u64),
    SelectSettingsCategory(usize),
    AutostartToggled(bool),
    RememberLoginToggled(bool),
    LanguageSelected(Option<usize>),
    DoubleClickReplyToggled(bool),
    ShowTypingToggled(bool),
    RenderMarkdownToggled(bool),
    SendKeySelected(Option<usize>),
    AutoCheckUpdatesToggled(bool),
    ReceiveBetaUpdatesToggled(bool),
    CallFromSelected(Option<usize>),
    MicGainChanged(f64),
    CallDeviceSelected(bool, Option<String>),
    AccountMenu(String),
    LoadOlder,
    ThemeSelected(Option<usize>),
    FontScaleChanged(f64),
    NotificationsToggled(bool),
    SoundToggled(bool),
    BlockTypingToggled(bool),
    BlockDeliveredToggled(bool),
    BlockSeenToggled(bool),
    ProxyChanged(String),
    ApplyProxy,
    CheckUpdates,
    DownloadUpdate,
    LogoutConfirmOpen,
    LogoutDialogClosed(ContentDialogResult),
    WipeConfirmOpen,
    WipeDialogClosed(ContentDialogResult),
    DeleteMessageDialogClosed(ContentDialogResult),
    RecallMessageDialogClosed(ContentDialogResult),
    SidebarResizeHover(bool),
    SidebarResizeStart(PointerEventInfo),
    SidebarResizeMove(PointerEventInfo),
    SidebarResizeEnd,
    SidebarResizeReset,
    TriggerScreenshot,
    ComposerNavKey(i8),
    ComposerNavCommit,
}

pub(super) struct WinUiApp {
    pub(super) is_logged_in: bool,
    pub(super) user_name: String,
    pub(super) user_uin: String,
    pub(super) user_phone: String,
    pub(super) user_avatar: Option<String>,
    pub(super) active_account_epoch: u64,
    pub(super) dev_mode: bool,
    pub(super) status_msg: String,
    connection_warning: Option<String>,

    pub(super) settings: AppSettings,
    pub(super) settings_open: bool,
    pub(super) settings_category: usize,
    settings_close_ref: ElementRef<Button>,
    settings_gear_ref: ElementRef<Button>,
    settings_focus_pending: bool,
    account_popup_revision: u64,
    pub(super) proxy_input: String,
    pub(super) logout_confirm_open: bool,
    pub(super) wipe_confirm_open: bool,
    pending_delete_message: Option<(String, bool, ChatMessage)>,
    pending_recall_message: Option<(String, bool, ChatMessage)>,
    saved_accounts: Vec<crate::account_manager::AccountProfile>,
    account_switch_in_flight: bool,

    pub(super) login_tab: LoginTab,
    pub(super) phone_input: String,
    pub(super) password_input: String,
    pub(super) login_in_progress: bool,
    pub(super) login_status_msg: String,
    pub(super) qr_state: QrState,
    pub(super) qr_scanned_name: String,
    pub(super) qr_status: String,
    pub(super) qr_timeout_secs: u64,
    pub(super) qr_expires_at: Option<Instant>,
    pub(super) qr_png: Option<EncodedImage>,

    pub(super) threads: Vec<Thread>,
    social: social::Social,
    sync: sync::SyncState,
    chat_tools: chat_tools_ui::State,
    info_sidebar: info_sidebar::State,
    group_ws: group_workspace::State,
    devtools: devtools::State,
    settings_ext: settings_views::State,
    pub(super) sidebar_width_override: Option<f64>,
    pub(super) sidebar_resize_drag: Option<(f64, f64)>,
    pub(super) sidebar_resize_hovered: bool,
    composer_tools: composer_tools::State,
    message_search: message_search::State,
    sidebar_org: sidebar_org::State,
    rich: rich_messages::State,
    viewers: viewers::State,
    background_unread: HashMap<String, usize>,
    call: Option<calls::Call>,
    pub(super) selected_thread_id: Option<String>,
    stay_on_welcome: bool,
    pub(super) thread_filter: ThreadFilter,
    pub(super) conversation_labels: Vec<crate::chat::ConversationLabel>,
    pub(super) selected_label_ids: HashSet<i64>,
    pub(super) label_filter_popup_revision: u64,
    pub(super) search_query: String,
    pub(super) hydrating: HashSet<String>,
    pub(super) hydrated_threads: HashSet<String>,
    pub(super) loading_older: HashSet<String>,
    pub(super) fetching_group_members: HashSet<String>,
    pub(super) history_start_reached: HashSet<String>,
    pub(super) message_window: usize,
    pub(super) local_history_seq: u64,
    pub(super) local_history_request: Option<LocalHistoryRequest>,
    pub(super) last_sent_seen: HashMap<String, String>,

    pub(super) composer_text: String,
    hovered_message_actions: Option<message_actions::Target>,
    open_message_reactions: Option<message_actions::Target>,
    reaction_picker_revealed: usize,
    reaction_picker_anim_id: u64,
    reaction_picker_timer: Option<ComponentTimer>,
    reaction_burst: Option<message_actions::ReactionBurst>,
    reaction_burst_timer: Option<ComponentTimer>,
    reaction_burst_id: u64,
    focused_message_actions: Option<message_actions::Target>,
    elevated_transcript_row: Option<message_actions::Target>,
    active_message_popup_host: Option<message_actions::Target>,
    composer_ref: ElementRef<TextBox>,
    focus_reply_composer: bool,
    transcript_ref: ElementRef<ScrollView>,
    _transcript_observation: ElementObservation,
    transcript_height: f64,
    transcript_width: f64,
    transcript_at_latest: bool,
    scroll_to_latest: bool,
    pub(super) scroll_to_latest_animated: bool,
    scroll_to_latest_sent_y: Option<f64>,
    pub(super) message_entrances: HashMap<
        String,
        (
            crate::winui::MessageEntranceKind,
            crate::winui::MessageEntrancePhase,
        ),
    >,
    settings_focus_retries: u8,
    scroll_to_latest_retries: u8,
    pub(super) jump_scroll_seq: u64,
    pub(super) jump_active_seq: Rc<Cell<u64>>,
    pub(super) jump_rendered_row_idx: Rc<Cell<Option<(u64, usize)>>>,
    pub(super) jump_prefix_ref: ElementRef<Grid>,
    pub(super) jump_target_ref: ElementRef<Grid>,
    pub(super) jump_prefix_height: Rc<Cell<Option<(u64, f64)>>>,
    pub(super) jump_target_height: Rc<Cell<Option<(u64, f64)>>>,
    _jump_prefix_observation: ElementObservation,
    _jump_target_observation: ElementObservation,
    pub(super) pending_jump_scroll: Option<PendingJumpScroll>,
    pub(super) replying_to: Option<ChatMessage>,
    pending_attachments: Vec<attachments::PendingFile>,
    attachment_uploads: BTreeMap<u64, attachments::ActiveUpload>,
    attachment_drag: Option<attachments::DropZone>,
    attachment_revision: u64,
    media: media::Media,
    pub(super) drafts: HashMap<String, String>,
    pub(super) last_typing_sent: Option<Instant>,
    pub(super) typing: HashMap<String, (String, Instant)>,

    pub(super) reaction_inbox: crate::reactions::ReactionInbox,
    pub(super) own_reaction_overrides: HashMap<(String, String), (Option<&'static str>, usize)>,
    pub(super) synced_deletions: HashMap<String, Vec<crate::chat::MessageDeletion>>,
    pub(super) pinned_expanded: bool,
    board_pins: HashMap<String, Vec<crate::chat::BoardTopic>>,
    pending_message_pins: HashSet<(String, String)>,
    pub(super) images: HashMap<String, EncodedImage>,
    pub(super) pending_images: HashSet<String>,
    pub(super) failed_images: HashSet<String>,

    pub(super) app_lock_config: crate::app_lock::AppLockConfig,
    pub(super) app_locked: bool,
    pub(super) lock_corrupted: bool,
    pub(super) lock_input: String,
    pub(super) lock_message: String,
    lock_settings: lock::LockSettings,
    lock_reset_open: bool,
    lock_reset_pending: bool,
    last_activity: Rc<Cell<Instant>>,
    shell: shell::Shell,

    pub(super) update_checking: bool,
    pub(super) update_downloading: bool,
    pub(super) update_progress: f64,
    pub(super) update_status: String,
    pub(super) update_info: Option<UpdateCheckResult>,

    pub(super) banner: Option<Banner>,
    pub(super) pending_toasts: Vec<PendingToast>,
    pub(super) last_chime_at: Option<Instant>,
    pub(super) system_dark: bool,
    window_width: f64,
    window_height: f64,
    pub(super) worker_disconnected: bool,
    prepared_rx: Receiver<WorkerEvent>,
    worker_wake_pending: Arc<AtomicBool>,
    #[cfg(feature = "winui-offline-fixture")]
    fixture_timer: Option<ComponentTimer>,
    poll_timer: Option<ComponentTimer>,
    poll_timer_deadline: Option<Instant>,
    sidebar_dirty: bool,
    sidebar_key_revision: u64,
    sidebar_keys: Vec<String>,
    sidebar_avatar_keys: HashSet<String>,
    sidebar_source: Option<VirtualSource>,
    idle_lock_enabled: Rc<Cell<bool>>,
    dismiss_settings_on_esc: Rc<Cell<bool>>,
    dismiss_profile_on_esc: Rc<Cell<bool>>,
    chat_escape_enabled: Rc<Cell<bool>>,
    ctrl_to_send: Rc<Cell<bool>>,
    composer_popup_active: Rc<Cell<bool>>,
    pointer_over_transcript: Rc<Cell<bool>>,
    transcript_wheel_active: Rc<Cell<bool>>,
    transcript_metrics: Rc<Cell<Option<ScrollViewMetrics>>>,
    transcript_bounds: Rc<Cell<(f64, f64, f64, f64)>>,
    window_size_dips: Rc<Cell<(f64, f64)>>,
    transcript_target_y: Rc<Cell<Option<(f64, Instant)>>>,
    last_transcript_scroll_at: Rc<Cell<Option<Instant>>>,
    transcript_pin_to_latest: Rc<Cell<bool>>,
    hover_actions_mounted: Rc<Cell<bool>>,
    transcript_scroll_speed: Rc<Cell<f32>>,
    root_pointer_moved: RoutedCallback<PointerEventInfo>,
    root_key_down: RoutedCallback<KeyEventInfo>,
    composer_key_down: RoutedCallback<KeyEventInfo>,
}

impl WinUiApp {
    pub(super) fn send_worker(cmd: WorkerCmd) -> bool {
        #[cfg(feature = "winui-offline-fixture")]
        if offline_fixture::queue_test_command(&cmd) {
            return true;
        }
        crate::gui::winui_bridge::send_cmd(cmd)
    }

    pub(super) fn effective_dark(&self) -> bool {
        match self.settings.theme_mode.as_str() {
            "light" => false,
            "system" => self.system_dark,
            _ => true,
        }
    }

    pub(super) fn set_banner(&mut self, kind: BannerKind, text: impl Into<String>) {
        let secs = if matches!(kind, BannerKind::Info | BannerKind::Success) {
            4
        } else {
            6
        };
        let expires_at = Some(Instant::now() + Duration::from_secs(secs));
        self.banner = Some(Banner {
            kind,
            text: text.into(),
            expires_at,
        });
    }

    fn save_settings(&mut self) {
        self.settings.winui_save();
    }

    fn mark_sidebar_dirty(&mut self) {
        self.sidebar_dirty = true;
    }

    pub(super) fn schedule_load_drafts(&self, context: &ComponentContext<Self>) {
        let uin = self.user_uin.clone();
        if !crate::account_manager::is_safe_uin(&uin) {
            return;
        }
        let epoch = self.active_account_epoch;
        let completion = context.completion();
        let _ = std::thread::Builder::new()
            .name("winui-draft-load".into())
            .spawn(move || {
                let drafts = crate::gui::winui_bridge::load_account_drafts(&uin);
                if !drafts.is_empty() {
                    let _ = completion.complete(Message::DraftsLoaded(uin, epoch, drafts));
                }
            });
    }

    pub(super) fn effective_sidebar_width(&self) -> f64 {
        crate::winui::clamp_sidebar_width(self.sidebar_width_override, self.window_width)
    }

    pub(super) fn main_pane_width(&self) -> f64 {
        (self.window_width - 64.0 - self.effective_sidebar_width()).max(0.0)
    }

    pub(super) fn info_sidebar_uses_drawer(&self) -> bool {
        self.main_pane_width() < 632.0
    }

    fn sync_callback_flags(&self) {
        self.idle_lock_enabled
            .set(!self.app_locked && self.app_lock_config.idle_timeout_secs > 0);
        self.dismiss_settings_on_esc
            .set(self.settings_open && !self.logout_confirm_open && !self.wipe_confirm_open);
        self.dismiss_profile_on_esc
            .set(self.social.is_profile_open() && !self.app_locked);
        self.chat_escape_enabled.set(self.can_escape_chat());
        self.ctrl_to_send
            .set(self.settings.send_message_key == "cmd_enter");
        let popup_active = !self.app_locked
            && self.is_logged_in
            && self.social.workspace == social::Workspace::Chat
            && (!self.active_mention_candidates().is_empty()
                || !self.active_quick_reply_matches().is_empty());
        self.composer_popup_active.set(popup_active);
        let drawer_open = self.info_sidebar_uses_drawer() && self.info_sidebar.is_mounted();
        let wheel_active = self.is_logged_in
            && !self.app_locked
            && !self.account_switch_in_flight
            && !self.settings_open
            && self.composer_tools.open.is_none()
            && !self.social.is_profile_open()
            && self.social.workspace == social::Workspace::Chat
            && self.selected_thread_id.is_some()
            && !drawer_open;
        self.transcript_wheel_active.set(wheel_active);
        self.window_size_dips
            .set((self.window_width, self.window_height));
        let bounds = if wheel_active {
            let left = 64.0 + self.effective_sidebar_width();
            let top = 32.0
                + 68.0
                + if self.call.is_some() { 44.0 } else { 0.0 }
                + if self.worker_disconnected || self.connection_warning.is_some() {
                    36.0
                } else {
                    0.0
                }
                + if self.selected_thread().is_some_and(|t| {
                    self.board_pins
                        .get(&t.id)
                        .is_some_and(|pins| !pins.is_empty())
                        || t.messages.iter().any(|m| m.is_pinned)
                }) {
                    38.0
                } else {
                    0.0
                };
            match self.transcript_metrics.get() {
                Some(m) if m.viewport_width > 0.0 && m.viewport_height > 0.0 => (
                    left,
                    top,
                    left + m.viewport_width,
                    (top + m.viewport_height).min(self.window_height),
                ),
                _ => (0.0, 0.0, 0.0, 0.0),
            }
        } else {
            (0.0, 0.0, 0.0, 0.0)
        };
        self.transcript_bounds.set(bounds);
        self.shell.sync_wheel_screen_bounds(
            wheel_active,
            bounds,
            (self.window_width, self.window_height),
        );
        self.hover_actions_mounted
            .set(self.hovered_message_actions.is_some() || self.open_message_reactions.is_some());
        self.transcript_scroll_speed
            .set(self.settings.normalized_scroll_speed());
    }

    fn refresh_sidebar_cache(&mut self, sender: &LocalSender<Message>) {
        if !self.sidebar_dirty {
            return;
        }
        self.sidebar_dirty = false;
        let visible = self.visible_thread_indices();
        let mut rows = Vec::with_capacity(visible.len());
        let mut keys = Vec::with_capacity(visible.len());
        let mut avatar_keys = HashSet::new();
        for idx in visible {
            let Some(thread) = self.threads.get(idx) else {
                continue;
            };
            let key = if thread.id.is_empty() {
                format!("thread-empty-{idx}")
            } else {
                format!("thread-{}", thread.id)
            };
            let avatar_key = WinUiApp::thread_avatar_key(thread);
            let avatar = avatar_key.as_ref().and_then(|k| {
                avatar_keys.insert(k.clone());
                self.images.get(k).cloned()
            });
            let display_name = self.thread_display_name(thread).to_owned();
            let preview_source = if thread.preview.trim().is_empty() {
                thread
                    .messages
                    .last()
                    .map(|msg| msg.text.as_str())
                    .unwrap_or_default()
            } else {
                thread.preview.as_str()
            };
            let unread_badge = thread.unread.badge(thread.is_group);
            let is_typing = self.settings.show_typing_indicator
                && self
                    .typing
                    .get(&thread.id)
                    .is_some_and(|(_, until)| *until > Instant::now());
            let (preview_prefix, preview_kind, preview_text) = if is_typing {
                (
                    String::new(),
                    assets::PreviewIconKind::Plain,
                    "Đang soạn tin…".to_owned(),
                )
            } else {
                classify_sidebar_preview(preview_source)
            };
            let is_cloud = crate::chat::is_cloud_thread(thread, &self.user_uin);
            let is_group = thread.is_group;
            let is_oa = crate::chat::is_oa_or_system_thread(thread);
            let is_system_zalo = is_oa
                && (thread.id == "0"
                    || thread.name.trim().eq_ignore_ascii_case("zalo")
                    || thread.name.trim().eq_ignore_ascii_case("zalo oa"));
            let active_label = crate::chat::find_label_for_thread(
                &self.conversation_labels,
                &thread.id,
                thread.is_group,
            );
            let label_color = active_label.map(|lbl| {
                let (r, g, b) = crate::chat::normalize_zalo_label_color_rgb(&lbl.color);
                Color::rgb(r, g, b)
            });
            let label_name = active_label.map(|lbl| lbl.text.clone());
            let current_label_id = active_label.map(|lbl| lbl.id);
            let label_options: Vec<(i64, String)> = self
                .conversation_labels
                .iter()
                .map(|lbl| (lbl.id, lbl.text.clone()))
                .collect();
            let is_archived = self
                .sidebar_org
                .archived_state
                .is_archived(&thread.id, thread.is_group);
            let folder_options: Vec<(String, bool)> = self
                .settings
                .chat_folders
                .iter()
                .map(|f| (f.name.clone(), f.thread_ids.iter().any(|x| x == &thread.id)))
                .collect();
            keys.push(key.clone());
            rows.push(SidebarRowData {
                key,
                id: thread.id.clone(),
                display_name,
                preview_prefix,
                preview_kind,
                preview: truncate_chars(&preview_text, 80),
                time_text: thread.time.clone(),
                selected: self.selected_thread_id.as_deref() == Some(thread.id.as_str()),
                pinned: thread.presentation.pinned,
                muted: thread.presentation.muted || thread.unread.muted,
                unread_badge,
                marked_unread: thread.unread.marked_unread,
                is_typing,
                avatar,
                is_cloud,
                is_group,
                is_oa,
                is_system_zalo,
                label_color,
                label_name,
                current_label_id,
                label_options,
                is_archived,
                split_priority_enabled: self.settings.split_priority_inbox,
                folder_options,
            });
        }
        if keys != self.sidebar_keys {
            self.sidebar_key_revision = self.sidebar_key_revision.wrapping_add(1);
            self.sidebar_keys = keys;
        }
        self.sidebar_avatar_keys = avatar_keys;
        if rows.is_empty() {
            self.sidebar_source = None;
            return;
        }
        let rows = Rc::new(rows);
        let palette = Palette::for_mode_with_settings(self.effective_dark(), &self.settings);
        let selected_row_resources = ResourceOverrides::new()
            .set("SubtleFillColorSecondary", palette.selected)
            .set("SubtleFillColorTertiary", palette.selected)
            .set("ControlCornerRadius", CornerRadius::uniform(0.0));
        let normal_row_resources = ResourceOverrides::new()
            .set("SubtleFillColorSecondary", palette.hover_bg)
            .set("SubtleFillColorTertiary", palette.selected)
            .set("ControlCornerRadius", CornerRadius::uniform(0.0));
        let key_rows = Rc::clone(&rows);
        let view_rows = Rc::clone(&rows);
        let row_sender = sender.clone();
        self.sidebar_source = Some(VirtualSource::new(
            self.sidebar_key_revision,
            rows.len(),
            move |index| {
                key_rows
                    .get(index)
                    .map_or_else(|| Key::from(index), |row| Key::from(row.key.as_str()))
            },
            move |index| match view_rows.get(index) {
                Some(row) => views::render_sidebar_row(
                    row,
                    palette,
                    if row.selected {
                        &selected_row_resources
                    } else {
                        &normal_row_resources
                    },
                    &row_sender,
                ),
                None => Border::new().into(),
            },
        ));
    }

    fn open_settings(&mut self, category: usize) {
        self.settings_open = true;
        self.seed_settings_ext_drafts();
        self.settings_focus_pending = true;
        self.settings_focus_retries = 0;
        self.select_settings_category(category.min(9));
        self.proxy_input = self.settings.proxy_url.clone();
        self.reset_lock_settings();
        self.reload_saved_accounts();
        self.logout_confirm_open = false;
        self.wipe_confirm_open = false;
        self.pending_delete_message = None;
        self.pending_recall_message = None;
    }

    fn select_settings_category(&mut self, category: usize) {
        self.settings_category = category;
        if category == 4 {
            crate::storage_manager::trigger_scan();
        } else if category == 8 {
            let _ = crate::media::list_media_devices_nonblocking(true);
        }
    }

    fn close_settings(&mut self) {
        self.settings_open = false;
        self.settings_focus_pending = true;
        self.settings_focus_retries = 0;
        self.lock_settings = lock::LockSettings::default();
        self.logout_confirm_open = false;
        self.wipe_confirm_open = false;
    }

    fn apply_privacy_blocker(&self) {
        crate::session::set_privacy_blocker(
            self.settings.block_typing,
            self.settings.block_delivered,
            self.settings.block_seen,
        );
    }

    pub(super) fn visible_thread_indices(&self) -> Vec<usize> {
        let query = self.search_query.trim().to_lowercase();
        let pinned = &self.settings.pinned_threads;
        let mut seen_ids: HashSet<&str> = HashSet::new();
        let mut ranked: Vec<(usize, bool, i64)> = self
            .threads
            .iter()
            .enumerate()
            .filter(|(_, thread)| {
                if thread.id.is_empty() && thread.name.is_empty() {
                    return false;
                }
                if self.is_thread_hidden(thread)
                    && !self.sidebar_org.unlocked_hidden_threads.contains(&thread.id)
                {
                    return false;
                }
                if !thread.id.is_empty() && !seen_ids.insert(thread.id.as_str()) {
                    return false;
                }
                let is_archived = self
                    .sidebar_org
                    .archived_state
                    .is_archived(&thread.id, thread.is_group);
                match self.thread_filter {
                    ThreadFilter::All => {
                        !self.settings.split_priority_inbox || !is_archived
                    }
                    ThreadFilter::Other => is_archived,
                    ThreadFilter::Strangers => self.is_thread_stranger(thread),
                    ThreadFilter::Unread => {
                        thread.unread.count() > 0 || thread.unread.marked_unread
                    }
                    ThreadFilter::Personal => !thread.is_group,
                    ThreadFilter::Group => thread.is_group,
                }
            })
            .filter(|(_, thread)| {
                let active_folder = self.settings.active_chat_folder.trim();
                if active_folder.is_empty() {
                    return true;
                }
                self.settings
                    .chat_folders
                    .iter()
                    .find(|f| f.name == active_folder)
                    .is_none_or(|folder| {
                        sidebar_org::folder_matches_thread(
                            folder,
                            thread,
                            &self.settings.thread_labels,
                        )
                    })
            })
            .filter(|(_, thread)| {
                if self.selected_label_ids.is_empty() {
                    return true;
                }
                self.conversation_labels.iter().any(|lbl| {
                    self.selected_label_ids.contains(&lbl.id)
                        && lbl.contains_thread(&thread.id, thread.is_group)
                })
            })
            .filter(|(_, thread)| {
                if query.is_empty() {
                    return true;
                }
                self.thread_display_name(thread).to_lowercase().contains(&query)
                    || thread.name.to_lowercase().contains(&query)
                    || thread.preview.to_lowercase().contains(&query)
            })
            .map(|(idx, thread)| {
                let is_pinned = thread.presentation.pinned || pinned.contains(&thread.id);
                (idx, is_pinned, thread_activity_ts(thread))
            })
            .collect();
        ranked.sort_unstable_by(|a, b| b.1.cmp(&a.1).then_with(|| b.2.cmp(&a.2)));
        ranked.into_iter().map(|(idx, _, _)| idx).collect()
    }

    pub(super) fn selected_thread(&self) -> Option<&Thread> {
        let id = self.selected_thread_id.as_deref()?;
        self.threads.iter().find(|thread| thread.id == id)
    }

    pub(super) fn ensure_selection(&mut self) {
        if self.stay_on_welcome {
            return;
        }
        let still_exists = self
            .selected_thread_id
            .as_deref()
            .is_some_and(|id| self.threads.iter().any(|thread| thread.id == id));
        if still_exists {
            return;
        }
        self.selected_thread_id = None;
        self.hovered_message_actions = None;
        self.close_reaction_picker();
        self.clear_reaction_burst();
        self.focused_message_actions = None;
        self.elevated_transcript_row = None;
        self.active_message_popup_host = None;
        self.info_sidebar.reset_for_thread();
        self.group_ws.reset_for_thread();
        self.mark_sidebar_dirty();
        self.composer_text.clear();
        self.replying_to = None;
        self.reset_attachment_input();
        let visible = self.visible_thread_indices();
        if let Some(idx) = visible.first().copied() {
            if let Some(thread) = self.threads.get(idx) {
                let id = thread.id.clone();
                self.open_thread(id);
            }
        }
    }

    fn clear_unread(&mut self, tid: &str) {
        if let Some(thread) = self.threads.iter_mut().find(|thread| thread.id == tid) {
            thread.unread.read_visible(&thread.messages);
            thread.unread.unread_ids.clear();
            thread.unread.mention_ids.clear();
            thread.unread.marked_unread = false;
        }
    }

    fn send_seen_for(&mut self, tid: &str) {
        if self.settings.block_seen {
            return;
        }
        let Some(thread) = self.threads.iter().find(|thread| thread.id == tid) else {
            return;
        };
        let Some(target) = crate::chat::seen_receipt_target_for_thread(thread, &self.user_uin)
        else {
            return;
        };
        if target.gmi.is_empty() {
            return;
        }
        if self
            .last_sent_seen
            .get(tid)
            .is_some_and(|prev| prev == &target.gmi)
        {
            return;
        }
        if self.last_sent_seen.len() > 2048 {
            self.last_sent_seen.clear();
        }
        self.last_sent_seen
            .insert(tid.to_string(), target.gmi.clone());
        Self::send_worker(WorkerCmd::SendSeen { target });
    }

    fn request_local_history(&mut self, tid: &str) {
        if !self.is_logged_in || tid.is_empty() || self.user_uin.is_empty() {
            return;
        }
        let epoch = crate::account_manager::account_epoch();
        self.local_history_seq = self.local_history_seq.wrapping_add(1);
        let request = LocalHistoryRequest::new(&self.user_uin, tid, epoch, self.local_history_seq);
        if Self::send_worker(WorkerCmd::LoadLocalHistory(request.clone())) {
            self.local_history_request = Some(request);
        }
    }

    fn request_group_history(&mut self, tid: &str, user_initiated: bool) {
        if !self.is_logged_in {
            return;
        }
        if !user_initiated && self.hydrating.contains(tid) {
            return;
        }
        let Some(thread) = self.threads.iter().find(|thread| thread.id == tid) else {
            return;
        };
        let group_id = thread.id.clone();
        let is_group = thread.is_group;
        let have = thread.messages.len();
        if Self::send_worker(WorkerCmd::LoadGroupHistory {
            group_id,
            is_group,
            have,
            user_initiated,
        }) {
            if user_initiated {
                self.loading_older.insert(tid.to_string());
            } else {
                self.hydrating.insert(tid.to_string());
            }
        }
    }

    fn remember_composer_draft(&mut self, thread_id: &str) {
        if self.composer_text.trim().is_empty() {
            self.drafts.remove(thread_id);
        } else {
            self.drafts
                .insert(thread_id.to_owned(), self.composer_text.clone());
        }
        let uin = self.user_uin.clone();
        if crate::account_manager::is_safe_uin(&uin) {
            let tid = thread_id.to_owned();
            let text = self.composer_text.clone();
            let _ = std::thread::Builder::new()
                .name("winui-draft-save".into())
                .spawn(move || {
                    crate::gui::winui_bridge::save_account_draft(&uin, &tid, &text);
                });
        }
    }

    fn can_escape_chat(&self) -> bool {
        self.is_logged_in
            && !self.app_locked
            && !self.account_switch_in_flight
            && !self.settings_open
            && !self.social.is_profile_open()
            && self.pending_delete_message.is_none()
            && self.pending_recall_message.is_none()
            && self.social.workspace == social::Workspace::Chat
            && self.selected_thread_id.is_some()
    }

    fn escape_chat(&mut self) {
        if !self.can_escape_chat() {
            return;
        }
        if let Some(rec) = self.composer_tools.recorder.take() {
            rec.cancel();
            return;
        }
        if self.composer_tools.open.is_some() {
            self.composer_tools.close_all();
            self.focus_reply_composer = true;
            return;
        }
        if self.composer_tools.format_bar_open {
            self.composer_tools.format_bar_open = false;
            self.focus_reply_composer = true;
            return;
        }
        if self.open_message_reactions.is_some() {
            self.close_reaction_picker();
            self.sync_elevated_transcript_row();
            return;
        }
        if let Some(tid) = self.selected_thread_id.take() {
            self.remember_composer_draft(&tid);
        }
        self.stay_on_welcome = true;
        self.composer_text.clear();
        self.replying_to = None;
        self.focus_reply_composer = false;
        self.reset_attachment_input();
        self.info_sidebar.close_immediately();
        self.info_sidebar.reset_for_thread();
        self.hovered_message_actions = None;
        self.focused_message_actions = None;
        self.elevated_transcript_row = None;
        self.active_message_popup_host = None;
        self.local_history_request = None;
        self.message_entrances.clear();
        self.clear_reaction_burst();
        self.scroll_to_latest = false;
        self.transcript_target_y.set(None);
        self.cancel_pending_jump_scroll();
        self.mark_sidebar_dirty();
    }

    pub(super) fn open_thread(&mut self, tid: String) {
        if self.app_locked || self.account_switch_in_flight {
            return;
        }
        if self.selected_thread_id.as_deref() == Some(tid.as_str()) {
            let has_badge = self
                .threads
                .iter()
                .find(|t| t.id == tid)
                .is_some_and(|t| t.unread.has_badge());
            if has_badge {
                self.clear_unread(&tid);
                self.send_seen_for(&tid);
                self.mark_sidebar_dirty();
            }
            return;
        }
        if let Some(old) = self.selected_thread_id.clone() {
            self.remember_composer_draft(&old);
        }
        if let Some(rec) = self.composer_tools.recorder.take() {
            rec.cancel();
        }
        self.composer_tools.link_preview = None;
        self.composer_tools.last_preview_url.clear();
        self.composer_tools.mention_cursor = 0;
        self.composer_tools.quick_reply_cursor = 0;
        self.stay_on_welcome = false;
        self.composer_text = self.drafts.remove(&tid).unwrap_or_default();
        self.replying_to = None;
        self.focus_reply_composer = true;
        self.hovered_message_actions = None;
        self.close_reaction_picker();
        self.clear_reaction_burst();
        self.focused_message_actions = None;
        self.elevated_transcript_row = None;
        self.active_message_popup_host = None;
        self.info_sidebar.reset_for_thread();
        self.group_ws.reset_for_thread();
        self.mark_sidebar_dirty();
        self.shell.clear_thread_notifications(&tid);
        self.pinned_expanded = false;
        self.reset_attachment_input();
        self.message_window = 80;
        self.selected_thread_id = Some(tid.clone());
        self.transcript_at_latest = true;
        self.transcript_pin_to_latest.set(true);
        self.scroll_to_latest = true;
        self.scroll_to_latest_animated = false;
        self.scroll_to_latest_sent_y = None;
        self.scroll_to_latest_retries = 0;
        self.cancel_pending_jump_scroll();
        self.message_entrances.clear();
        self.transcript_target_y.set(None);
        self.clear_unread(&tid);
        self.send_seen_for(&tid);
        self.maybe_check_friend_status(&tid);
        self.request_local_history(&tid);
        let thread_info = self
            .threads
            .iter()
            .find(|thread| thread.id == tid)
            .map(|thread| {
                (
                    thread.is_group,
                    thread.presentation.members.is_empty(),
                    thread.messages.len(),
                )
            });
        let (is_group, needs_members, msg_len) = thread_info.unwrap_or((false, false, 0));
        let needs_remote = crate::history_sync::should_auto_hydrate_thread(
            true,
            msg_len,
            self.hydrated_threads.contains(&tid),
            self.history_start_reached.contains(&tid),
        );
        if is_group && needs_members && !self.fetching_group_members.contains(&tid) {
            self.fetching_group_members.insert(tid.clone());
            if !Self::send_worker(WorkerCmd::FetchGroupMembers {
                group_id: tid.clone(),
            }) {
                self.fetching_group_members.remove(&tid);
            }
        }
        let _ = Self::send_worker(WorkerCmd::RefreshBoardPins {
            thread_id: tid.clone(),
            is_group,
            user_initiated: false,
        });
        if needs_remote {
            self.request_group_history(&tid, false);
        }
        self.schedule_assets();
    }

    pub(super) fn request_image(&mut self, key: String, url: String) {
        if key.is_empty()
            || url.is_empty()
            || self.images.contains_key(&key)
            || self.pending_images.contains(&key)
            || self.failed_images.contains(&key)
        {
            return;
        }
        self.pending_images.insert(key.clone());
        let command = if let Some(media_id) = url.strip_prefix("backup-media:") {
            WorkerCmd::FetchBackupImage {
                scope: crate::gui::winui_bridge::media_scope(),
                key: key.clone(),
                media_id: media_id.to_owned(),
            }
        } else {
            WorkerCmd::FetchStickerImage {
                key: key.clone(),
                url,
            }
        };
        if !Self::send_worker(command) {
            self.pending_images.remove(&key);
        }
    }

    fn request_avatar(&mut self, url: Option<&str>) {
        let Some(url) = url.filter(|value| !value.trim().is_empty()) else {
            return;
        };
        let Some(key) = crate::gui::avatar_cache_key(url) else {
            return;
        };
        self.request_image(key, url.to_string());
    }

    pub(super) fn schedule_assets(&mut self) {
        let own_avatar = self.user_avatar.clone();
        self.request_avatar(own_avatar.as_deref());
        let visible = self.visible_thread_indices();
        let avatars: Vec<Option<String>> = visible
            .into_iter()
            .take(60)
            .filter_map(|idx| self.threads.get(idx).map(|thread| thread.avatar.clone()))
            .collect();
        for avatar in avatars {
            self.request_avatar(avatar.as_deref());
        }
        let mut requests: Vec<(String, String)> = Vec::new();
        let mut video_thumb_requests: Vec<(String, String)> = Vec::new();
        if let Some(thread) = self.selected_thread() {
            for url in thread
                .presentation
                .members
                .iter()
                .filter_map(|member| member.avatar.as_deref())
                .take(40)
            {
                if let Some(key) = crate::gui::avatar_cache_key(url) {
                    requests.push((key, url.to_owned()));
                }
            }
            let window = self.message_window.max(80);
            for msg in thread.messages.iter().rev().take(window) {
                if let Some((key, url)) = crate::gui::winui_bridge::sticker_target(msg) {
                    requests.push((key, url));
                    continue;
                }
                if let Some(url) = crate::gui::winui_bridge::photo_url(msg) {
                    let key = crate::gui::thumb_cache_key(&url);
                    requests.push((key, url));
                }
                if let Some(url) = crate::gui::winui_bridge::video_thumb_url(msg) {
                    let key = crate::gui::thumb_cache_key(&url);
                    requests.push((key, url));
                } else if crate::gui::winui_bridge::attachment_kind_id(msg) == Some("video") {
                    if let Some(url) = crate::gui::winui_bridge::attachment_url(msg) {
                        let key = crate::gui::thumb_cache_key(url);
                        video_thumb_requests.push((key, url.to_owned()));
                    }
                }
                if let Some(card) = crate::gui::winui_bridge::contact_card(msg) {
                    if let Some(avatar) = card.avatar_url.as_deref() {
                        if let Some(key) = crate::gui::avatar_cache_key(avatar) {
                            requests.push((key, avatar.to_owned()));
                        }
                    }
                    if let Some(qr) = card.qr_code_url.as_deref() {
                        let key = crate::gui::thumb_cache_key(qr);
                        requests.push((key, qr.to_owned()));
                    }
                }
                if thread.is_group && !msg.is_outgoing {
                    if let Some(avatar) = self.resolve_member_display_name(thread, msg).1 {
                        if let Some(key) = crate::gui::avatar_cache_key(&avatar) {
                            requests.push((key, avatar));
                        }
                    }
                }
                let quoted_target = msg
                    .reply_to_id
                    .as_deref()
                    .and_then(|qid| thread.messages.iter().find(|candidate| candidate.id == qid));
                if let Some((_, Some(reply_thumb))) =
                    crate::gui::winui_bridge::resolve_quote(msg, quoted_target)
                {
                    let key = crate::gui::thumb_cache_key(&reply_thumb);
                    requests.push((key, reply_thumb));
                }
            }
        }
        let mut poll_msgs: Vec<ChatMessage> = Vec::new();
        let mut oa_msgs: Vec<ChatMessage> = Vec::new();
        let mut map_coords: Vec<(f64, f64)> = Vec::new();
        if let Some(thread) = self.selected_thread() {
            for msg in thread.messages.iter().rev().take(self.message_window.max(80)) {
                if crate::poll::poll_ref(msg).is_some() {
                    poll_msgs.push(msg.clone());
                }
                if !msg.id.is_empty() && !self.rich.oa_cards.contains_key(&msg.id) {
                    oa_msgs.push(msg.clone());
                }
                if let Some(loc) = msg.resolved_location() {
                    map_coords.push((loc.lat, loc.lon));
                }
            }
        }
        for msg in poll_msgs {
            self.request_poll_if_needed(&msg);
        }
        for msg in oa_msgs {
            self.request_oa_card_if_needed(&msg);
        }
        for (lat, lon) in map_coords {
            self.ensure_map_preview(lat, lon, 15, 320, 180);
        }
        for (key, url) in requests {
            self.request_image(key, url);
        }
        for (key, url) in video_thumb_requests {
            if !self.images.contains_key(&key)
                && !self.pending_images.contains(&key)
                && !self.failed_images.contains(&key)
            {
                self.pending_images.insert(key.clone());
                if !Self::send_worker(WorkerCmd::FetchVideoThumbnail {
                    key: key.clone(),
                    url,
                }) {
                    self.pending_images.remove(&key);
                }
            }
        }
        self.schedule_info_sidebar_assets();
    }

    pub(super) fn cancel_pending_jump_scroll(&mut self) {
        self.pending_jump_scroll = None;
        self.jump_active_seq.set(0);
        self.jump_rendered_row_idx.set(None);
        self.jump_prefix_height.set(None);
        self.jump_target_height.set(None);
    }

    pub(super) fn ensure_jump_target_in_window(&mut self, tid: &str, msg_id: &str) -> bool {
        let Some(thread) = self.threads.iter().find(|t| t.id == tid) else {
            return false;
        };
        let Some(pos) = thread
            .messages
            .iter()
            .position(|m| crate::message_navigation::message_matches_reference(m, msg_id))
        else {
            return false;
        };
        let from_end = thread.messages.len().saturating_sub(pos);
        if from_end >= self.message_window {
            self.message_window = from_end.saturating_add(16).min(2000);
        }
        true
    }

    pub(super) fn start_jump_scroll(&mut self, tid: String, msg_id: String, from_pin: bool) {
        if msg_id.trim().is_empty() {
            return;
        }
        if self.selected_thread_id.as_deref() != Some(tid.as_str()) {
            self.open_thread(tid.clone());
        }
        self.select_workspace(social::Workspace::Chat);
        self.transcript_pin_to_latest.set(false);
        self.scroll_to_latest = false;
        self.scroll_to_latest_animated = false;
        self.scroll_to_latest_sent_y = None;
        self.scroll_to_latest_retries = 0;
        self.transcript_target_y.set(None);
        let found = self.ensure_jump_target_in_window(&tid, &msg_id);
        self.jump_scroll_seq = self.jump_scroll_seq.wrapping_add(1).max(1);
        let seq = self.jump_scroll_seq;
        self.jump_active_seq.set(seq);
        self.jump_rendered_row_idx.set(None);
        self.jump_prefix_height.set(None);
        self.jump_target_height.set(None);
        self.pending_jump_scroll = Some(PendingJumpScroll {
            seq,
            thread_id: tid.clone(),
            message_id: msg_id.clone(),
            from_pin,
            history_requested: false,
            retries: 0,
        });
        self.rich.highlighted_message = Some((
            tid.clone(),
            msg_id,
            Instant::now() + Duration::from_secs(4),
        ));
        if !found && self.local_history_request.is_none() {
            if !self.history_start_reached.contains(&tid) {
                if let Some(pending) = self.pending_jump_scroll.as_mut() {
                    pending.history_requested = true;
                }
                self.request_group_history(&tid, true);
                self.set_banner(
                    BannerKind::Info,
                    "Đang tải tin nhắn cũ hơn để cuộn tới vị trí cần xem…",
                );
            } else {
                self.cancel_pending_jump_scroll();
                self.set_banner(
                    BannerKind::Warning,
                    "Không tìm thấy tin nhắn trong lịch sử hiện có.",
                );
            }
        }
    }

    pub(super) fn try_execute_jump_scroll(&mut self) {
        let Some((seq, tid, msg_id, from_pin, history_requested)) =
            self.pending_jump_scroll.as_ref().map(|p| {
                (
                    p.seq,
                    p.thread_id.clone(),
                    p.message_id.clone(),
                    p.from_pin,
                    p.history_requested,
                )
            })
        else {
            return;
        };
        if self.app_locked
            || self.social.workspace != social::Workspace::Chat
            || self.local_history_request.is_some()
            || self.selected_thread_id.as_deref() != Some(tid.as_str())
        {
            return;
        }
        let Some((rseq, target_row_idx)) = self.jump_rendered_row_idx.get().filter(|(s, _)| *s == seq)
        else {
            if !self.ensure_jump_target_in_window(&tid, &msg_id) {
                if !history_requested && !self.history_start_reached.contains(&tid) {
                    if let Some(pending) = self.pending_jump_scroll.as_mut() {
                        pending.history_requested = true;
                    }
                    self.request_group_history(&tid, true);
                } else if self.history_start_reached.contains(&tid) {
                    self.cancel_pending_jump_scroll();
                    self.set_banner(
                        BannerKind::Warning,
                        "Không tìm thấy tin nhắn trong lịch sử hiện có.",
                    );
                }
            }
            return;
        };
        let _ = rseq;
        let Some(metrics) = self.transcript_metrics.get() else {
            return;
        };
        if metrics.viewport_height <= 0.5 || metrics.extent_height <= 0.5 {
            return;
        }
        let prefix_h = if target_row_idx == 0 {
            0.0
        } else {
            let Some((_, h)) = self.jump_prefix_height.get().filter(|(s, _)| *s == seq) else {
                return;
            };
            h
        };
        let Some((_, target_h)) = self.jump_target_height.get().filter(|(s, _)| *s == seq) else {
            return;
        };
        let target_y = crate::winui::compute_transcript_jump_offset(
            target_row_idx,
            prefix_h,
            target_h,
            metrics.viewport_height,
            metrics.extent_height,
        );
        let max_y = (metrics.extent_height - metrics.viewport_height).max(0.0);
        let at_latest = max_y <= 0.5 || (max_y - target_y) <= 16.0;
        self.transcript_pin_to_latest.set(at_latest);
        self.transcript_at_latest = at_latest;
        self.transcript_target_y.set(Some((target_y, Instant::now())));
        let animate = !crate::winui::prefers_reduced_motion();
        let _ = self
            .transcript_ref
            .request_scroll_to(0.0, target_y, animate, |_| {});
        self.rich.highlighted_message = Some((tid, msg_id, Instant::now() + Duration::from_secs(4)));
        self.set_banner(
            BannerKind::Info,
            if from_pin {
                "Đã cuộn tới tin nhắn đã ghim."
            } else {
                "Đã cuộn tới tin nhắn được tham chiếu."
            },
        );
        self.cancel_pending_jump_scroll();
    }

    pub(super) fn check_pending_jump_after_history(&mut self) {
        let Some((tid, msg_id)) = self
            .pending_jump_scroll
            .as_ref()
            .map(|p| (p.thread_id.clone(), p.message_id.clone()))
        else {
            return;
        };
        if self.selected_thread_id.as_deref() != Some(tid.as_str()) {
            return;
        }
        if self.ensure_jump_target_in_window(&tid, &msg_id) {
            if let Some(pending) = self.pending_jump_scroll.as_mut() {
                pending.history_requested = false;
                pending.retries = 0;
            }
            self.try_execute_jump_scroll();
        } else if self.history_start_reached.contains(&tid) {
            self.cancel_pending_jump_scroll();
            self.set_banner(
                BannerKind::Warning,
                "Không tìm thấy tin nhắn trong lịch sử hiện có.",
            );
        }
    }

    pub(super) fn open_mention_profile(&mut self, tid: String, msg_id: String, mention_text: String) {
        let resolved = self.threads.iter().find(|t| t.id == tid).and_then(|thread| {
            let msg = thread
                .messages
                .iter()
                .find(|m| crate::message_navigation::message_matches_reference(m, &msg_id))?;
            let found = crate::winui::resolve_mention_user_profile(
                thread,
                &self.threads,
                &self.user_uin,
                &self.user_name,
                msg,
                &msg.text,
                &mention_text,
            )
            .or_else(|| {
                let caption = crate::gui::winui_bridge::photo_caption(msg)
                    .or_else(|| crate::gui::winui_bridge::video_caption(msg))?;
                crate::winui::resolve_mention_user_profile(
                    thread,
                    &self.threads,
                    &self.user_uin,
                    &self.user_name,
                    msg,
                    &caption,
                    &mention_text,
                )
            });
            Some((found, thread.is_group, thread.presentation.members.is_empty()))
        });
        match resolved {
            Some((Some((uid, display_name)), _, _)) => self.open_profile(uid, display_name),
            Some((None, true, true)) => {
                if !self.fetching_group_members.contains(&tid) {
                    self.fetching_group_members.insert(tid.clone());
                    if !Self::send_worker(WorkerCmd::FetchGroupMembers { group_id: tid }) {
                        self.fetching_group_members.clear();
                    }
                }
                self.set_banner(
                    BannerKind::Info,
                    "Đang tải danh sách thành viên nhóm, vui lòng thử lại sau.",
                );
            }
            _ => self.set_banner(
                BannerKind::Warning,
                format!("Không tìm thấy thông tin cá nhân cho {mention_text}."),
            ),
        }
    }

    pub(super) fn resolve_member_display_name(
        &self,
        thread: &Thread,
        msg: &ChatMessage,
    ) -> (String, Option<String>) {
        let sender_id = crate::chat::sidebar_sender_id(msg);
        let sender_trimmed = msg.sender.trim();
        let sender_lower = sender_trimmed.to_lowercase();
        let member = if let Some(uid) = sender_id.as_deref() {
            thread.presentation.members.iter().find(|m| m.id == uid)
        } else if !sender_lower.is_empty() {
            thread
                .presentation
                .members
                .iter()
                .find(|m| m.name.trim().to_lowercase() == sender_lower)
        } else {
            None
        };
        let lookup_uid = sender_id.as_deref().or_else(|| member.map(|m| m.id.as_str()));
        let friend = if let Some(uid) = lookup_uid {
            self.threads
                .iter()
                .find(|c| !c.is_group && c.id == uid)
        } else if !sender_lower.is_empty() {
            self.threads
                .iter()
                .find(|c| !c.is_group && c.name.trim().to_lowercase() == sender_lower)
        } else {
            None
        };
        let name = friend
            .map(|c| c.name.trim())
            .filter(|n| crate::gui::winui_bridge::is_displayable_sender(n))
            .or_else(|| {
                member
                    .map(|m| m.name.trim())
                    .filter(|n| crate::gui::winui_bridge::is_displayable_sender(n))
            })
            .unwrap_or(sender_trimmed);
        let avatar = member
            .and_then(|m| m.avatar.clone())
            .filter(|u| !u.trim().is_empty())
            .or_else(|| {
                friend
                    .and_then(|f| f.avatar.clone())
                    .filter(|u| !u.trim().is_empty())
            });
        (name.to_string(), avatar)
    }

    pub(super) fn thread_display_name<'a>(&self, thread: &'a Thread) -> &'a str {
        if crate::chat::is_cloud_thread(thread, &self.user_uin) {
            MY_DOCUMENTS
        } else if thread.name.trim().is_empty() {
            "(Không tên)"
        } else {
            &thread.name
        }
    }

    pub(super) fn thread_avatar_key(thread: &Thread) -> Option<String> {
        let url = thread.avatar.as_deref()?;
        crate::gui::avatar_cache_key(url)
    }

    pub(super) fn user_avatar_key(&self) -> Option<String> {
        let url = self.user_avatar.as_deref()?;
        crate::gui::avatar_cache_key(url)
    }

    pub(super) fn register_message_entrance(
        &mut self,
        key: String,
        kind: crate::winui::MessageEntranceKind,
    ) {
        if self.message_entrances.len() >= 12 {
            self.message_entrances.clear();
        }
        self.message_entrances
            .entry(key)
            .or_insert((kind, crate::winui::MessageEntrancePhase::Entering));
    }

    pub(super) fn thread_window_message_keys(&self, thread: &Thread) -> Vec<(String, bool, i64)> {
        let window = self.message_window.max(80);
        let skip = thread.messages.len().saturating_sub(window);
        let mut seen: HashSet<String> = HashSet::new();
        thread.messages[skip..]
            .iter()
            .map(|msg| {
                let key = crate::winui::stable_message_key(
                    &msg.id,
                    &msg.client_message_id,
                    msg.ts,
                    msg.is_outgoing,
                    &mut seen,
                );
                (key, msg.is_outgoing, crate::clock::normalize_ts_ms(msg.ts))
            })
            .collect()
    }

    fn submit_composer(&mut self) {
        let Some(tid) = self.selected_thread_id.clone() else {
            return;
        };
        let Some(thread) = self.threads.iter().find(|thread| thread.id == tid) else {
            return;
        };
        let to_id = thread.id.clone();
        let is_group = thread.is_group;
        if !self.pending_attachments.is_empty() {
            let paths: Vec<PathBuf> = self
                .pending_attachments
                .iter()
                .map(|file| file.path.clone())
                .collect();
            let caption = self.composer_text.trim().to_string();
            if self.send_attachments(to_id, is_group, paths, caption) {
                self.reset_attachment_input();
                self.composer_text.clear();
                self.composer_tools.link_preview = None;
                self.composer_tools.last_preview_url.clear();
                self.replying_to = None;
                self.drafts.remove(&tid);
                self.focus_reply_composer = true;
            }
            return;
        }
        let text = self.composer_text.trim().to_string();
        if text.is_empty() {
            return;
        }
        self.composer_text.clear();
        self.composer_tools.link_preview = None;
        self.composer_tools.last_preview_url.clear();
        let quoted = self.replying_to.take();
        let sent = if let Some(ref msg) = quoted {
            Self::send_worker(WorkerCmd::SendQuote {
                to_id,
                text: text.clone(),
                quoted: msg.clone(),
                is_group,
            })
        } else {
            Self::send_worker(WorkerCmd::SendMessage {
                to_id,
                text: text.clone(),
                is_group,
            })
        };
        if sent {
            self.drafts.remove(&tid);
            self.focus_reply_composer = true;
            self.status_msg = "Đang gửi tin nhắn...".into();
        } else {
            self.composer_text = text;
            self.replying_to = quoted;
            self.set_banner(BannerKind::Error, "Không thể gửi tin nhắn lúc này.");
        }
    }

    fn reset_after_logout(&mut self) {
        self.reset_for_login();
        self.update_checking = false;
        self.update_downloading = false;
        self.update_progress = 0.0;
        self.update_info = None;
        self.update_status.clear();
    }

    fn reset_for_login(&mut self) {
        self.close_media_window();
        self.settings
            .switch_account_preferences(Some(&self.user_uin), "", now_unix());
        self.reset_workspace_state();
        self.is_logged_in = false;
        self.user_name.clear();
        self.user_uin.clear();
        self.user_phone.clear();
        self.user_avatar = None;
        self.settings_open = false;
        self.account_switch_in_flight = false;
        self.login_tab = LoginTab::Qr;
        self.phone_input.clear();
        self.password_input.clear();
        self.login_in_progress = false;
        self.login_status_msg.clear();
        self.qr_state = QrState::Loading;
        self.qr_scanned_name.clear();
        self.qr_png = None;
        self.qr_expires_at = None;
        self.qr_status = "Đang tạo mã QR đăng nhập…".into();
        self.banner = None;
        self.status_msg.clear();
        self.logout_confirm_open = false;
        self.wipe_confirm_open = false;
        self.pending_delete_message = None;
        self.pending_recall_message = None;
        self.reset_lock_settings();
        crate::account_manager::set_active_uin("");
        crate::gui::winui_bridge::reset_media_scope("");
        self.active_account_epoch = crate::account_manager::account_epoch();
        self.reload_saved_accounts();
        if !self.app_locked {
            self.request_login_qr();
        }
        self.save_settings();
    }

    fn request_login_qr(&mut self) {
        self.qr_state = QrState::Loading;
        self.qr_status = "Đang tạo mã QR đăng nhập…".into();
        self.qr_scanned_name.clear();
        self.qr_png = None;
        self.qr_expires_at = None;
        if !Self::send_worker(WorkerCmd::RequestQr) {
            self.qr_state = QrState::Failed;
            self.qr_status = "Không thể yêu cầu mã QR mới.".into();
        }
    }

    fn reload_saved_accounts(&mut self) {
        self.saved_accounts = crate::account_manager::list_saved_accounts(if self.is_logged_in {
            &self.user_uin
        } else {
            ""
        });
    }

    fn switch_account(&mut self, target_uin: String) {
        if self.app_locked
            || self.login_in_progress
            || self.account_switch_in_flight
            || !self
                .saved_accounts
                .iter()
                .any(|account| !account.is_current && account.uin == target_uin)
        {
            return;
        }
        if Self::send_worker(WorkerCmd::SwitchAccount { target_uin }) {
            self.close_media_window();
            self.stop_voice();
            self.reset_call();
            self.account_switch_in_flight = true;
            self.set_banner(BannerKind::Info, "Đang mở tài khoản đã lưu…");
        } else {
            self.set_banner(BannerKind::Error, "Không thể mở tài khoản đã lưu.");
        }
    }

    fn verify_unlock(&mut self) {
        let now = now_unix();
        if self.lock_corrupted
            || self.lock_reset_pending
            || self.lock_reset_open
            || self.lock_input.is_empty()
        {
            return;
        }
        let previous = self.app_lock_config.clone();
        match self.app_lock_config.verify_attempt(&self.lock_input, now) {
            crate::app_lock::VerifyOutcome::Unlocked => {
                self.app_locked = false;
                self.last_activity.set(Instant::now());
                self.lock_input.clear();
                self.lock_message.clear();
                let _ = self.app_lock_config.save_default();
                self.status_msg = "Đã mở khóa ứng dụng.".into();
                if !self.is_logged_in && self.qr_state == QrState::Loading {
                    self.request_login_qr();
                }
                self.ensure_selection();
                self.schedule_assets();
            }
            crate::app_lock::VerifyOutcome::Wrong { remaining_attempts } => {
                self.lock_input.clear();
                self.lock_message = format!(
                    "Mã không đúng. Bạn còn {remaining_attempts} lần thử trước khi bị tạm khóa."
                );
                let _ = self.app_lock_config.save_default();
            }
            crate::app_lock::VerifyOutcome::LockedOut { remaining_secs } => {
                self.lock_input.clear();
                if self.app_lock_config != previous {
                    let _ = self.app_lock_config.save_default();
                }
                self.lock_message = format!(
                    "Đã tạm khóa do nhập sai nhiều lần. Vui lòng thử lại sau {remaining_secs} giây."
                );
            }
        }
    }

    fn drain_worker_events(&mut self, context: &ComponentContext<Self>) {
        self.worker_wake_pending.store(false, Ordering::Release);
        let mut processed = 0usize;
        let mut call_frames = HashMap::new();
        let mut settings_flushed = false;
        loop {
            match self.prepared_rx.try_recv() {
                Ok(event) => {
                    processed += 1;
                    let affects_sidebar = event_affects_sidebar(&event, &self.sidebar_avatar_keys);
                    if affects_sidebar {
                        self.mark_sidebar_dirty();
                    }
                    if matches!(event, WorkerEvent::SettingsFlushed) {
                        settings_flushed = true;
                    }
                    let handled =
                        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| match event {
                            WorkerEvent::CallVideoFrame { key, png } => {
                                call_frames.insert(key, png);
                            }
                            event => self.handle_worker_event(event),
                        }));
                    if let Err(payload) = handled {
                        let detail = payload
                            .downcast_ref::<&str>()
                            .copied()
                            .or_else(|| payload.downcast_ref::<String>().map(String::as_str))
                            .unwrap_or("non-string panic payload");
                        crate::logger::log_error(
                            "winui::worker_event",
                            &format!("Worker event processing panicked: {detail}"),
                        );
                        eprintln!("WinUI worker event panic: {detail}");
                        self.status_msg =
                            "Đã xảy ra lỗi khi xử lý dữ liệu tài khoản; ứng dụng vẫn đang chạy."
                                .into();
                        self.set_banner(
                            BannerKind::Error,
                            "Gặp lỗi khi tải dữ liệu sau đăng nhập. Vui lòng thử làm mới hội thoại.",
                        );
                    }
                    if processed >= 256 {
                        break;
                    }
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    if !self.worker_disconnected {
                        self.worker_disconnected = true;
                        self.attachment_uploads.clear();
                        self.status_msg = "Mất kết nối với tiến trình nền.".into();
                    }
                    break;
                }
            }
        }
        self.update_call_frames(call_frames);
        if settings_flushed {
            self.tick_shell(context);
        }
        if processed >= 256 {
            let _ = context.sender().send(Message::WorkerReady);
        }
    }

    fn handle_timer_tick(&mut self, context: &ComponentContext<Self>) {
        self.poll_timer = None;
        self.poll_timer_deadline = None;
        let idle_timeout = self.app_lock_config.idle_timeout_secs;
        if !self.app_locked
            && idle_timeout > 0
            && self.last_activity.get().elapsed() >= Duration::from_secs(idle_timeout)
        {
            self.lock_now();
        }
        let now = Instant::now();
        let _ = crate::winui::advance_message_entrances(
            &mut self.message_entrances,
            now,
            crate::winui::prefers_reduced_motion(),
        );
        let _ = crate::winui::advance_right_sidebar_phase(&mut self.info_sidebar.phase, now);
        let typing_before = self.typing.len();
        self.typing.retain(|_, (_, until)| *until > now);
        if self.typing.len() != typing_before {
            self.mark_sidebar_dirty();
        }
        if self
            .banner
            .as_ref()
            .and_then(|banner| banner.expires_at)
            .is_some_and(|exp| now >= exp)
        {
            self.banner = None;
        }
        if !self.is_logged_in && self.qr_state == QrState::Ready {
            if let Some(expires) = self.qr_expires_at {
                if now >= expires {
                    self.qr_state = QrState::Failed;
                    self.qr_status = "Mã QR đã hết hạn. Nhấn “Tạo mã QR mới” để thử lại.".into();
                    self.qr_expires_at = None;
                }
            }
        }
        self.tick_shell(context);
        self.flush_pending_toasts();
        if self.settings_focus_pending && self.is_logged_in && !self.app_locked {
            let focus = if self.settings_open {
                &self.settings_close_ref
            } else {
                &self.settings_gear_ref
            };
            if focus.request_focus() {
                self.settings_focus_pending = false;
                self.settings_focus_retries = 0;
            } else {
                self.settings_focus_retries = self.settings_focus_retries.saturating_add(1);
                if self.settings_focus_retries >= 12 {
                    self.settings_focus_pending = false;
                }
            }
        }
        if std::mem::take(&mut self.focus_reply_composer)
            && !self.app_locked
            && self.social.workspace == social::Workspace::Chat
        {
            let _ = self.composer_ref.request_focus();
        }
        if self.scroll_to_latest && !self.transcript_pin_to_latest.get() {
            self.scroll_to_latest = false;
            self.scroll_to_latest_animated = false;
            self.scroll_to_latest_sent_y = None;
            self.scroll_to_latest_retries = 0;
        }
        if self
            .rich
            .highlighted_message
            .as_ref()
            .is_some_and(|(_, _, until)| now >= *until)
        {
            self.rich.highlighted_message = None;
        }
        if self.pending_jump_scroll.is_some() {
            self.try_execute_jump_scroll();
            let exhausted = if let Some(pending) = self.pending_jump_scroll.as_mut() {
                if !pending.history_requested && self.local_history_request.is_none() {
                    pending.retries = pending.retries.saturating_add(1);
                    pending.retries >= 24
                } else {
                    false
                }
            } else {
                false
            };
            if exhausted {
                self.cancel_pending_jump_scroll();
            }
        }
        if self.scroll_to_latest
            && !self.app_locked
            && self.social.workspace == social::Workspace::Chat
            && self.local_history_request.is_none()
        {
            let metrics = self.transcript_metrics.get();
            let target_y = metrics
                .map(|m| (m.extent_height - m.viewport_height).max(0.0))
                .filter(|&y| y > 0.5)
                .unwrap_or(1_000_000.0);
            let settled = metrics.is_some_and(|m| {
                m.extent_height > 0.0
                    && (m.extent_height <= m.viewport_height + 1.0 || transcript_at_latest(m))
            });
            let animate = self.scroll_to_latest_animated && !crate::winui::prefers_reduced_motion();
            if settled {
                self.scroll_to_latest = false;
                self.scroll_to_latest_animated = false;
                self.scroll_to_latest_sent_y = None;
                self.scroll_to_latest_retries = 0;
                self.transcript_at_latest = true;
            } else {
                let should_send = !animate
                    || self
                        .scroll_to_latest_sent_y
                        .is_none_or(|prev| (prev - target_y).abs() > 1.0);
                if should_send
                    && self
                        .transcript_ref
                        .request_scroll_to(0.0, target_y, animate, |_| {})
                {
                    self.scroll_to_latest_sent_y = Some(target_y);
                }
                self.scroll_to_latest_retries = self.scroll_to_latest_retries.saturating_add(1);
                if self.scroll_to_latest_retries >= 12 {
                    self.scroll_to_latest = false;
                    self.scroll_to_latest_animated = false;
                    self.scroll_to_latest_sent_y = None;
                }
            }
        }
        if let Some(err) = self
            .composer_tools
            .recorder
            .as_ref()
            .and_then(|rec| rec.take_error())
        {
            if let Some(rec) = self.composer_tools.recorder.take() {
                rec.cancel();
            }
            self.set_banner(BannerKind::Error, format!("Lỗi micro: {err}"));
        }
        if self
            .media
            .voice
            .as_ref()
            .is_some_and(|voice| voice.is_finished())
        {
            self.media.voice = None;
        }
    }

    fn sync_timer(&mut self, context: &ComponentContext<Self>) {
        let now = Instant::now();
        let pending_post_render = (self.settings_focus_pending
            && self.is_logged_in
            && !self.app_locked
            && self.settings_focus_retries < 12)
            || (self.scroll_to_latest
                && !self.app_locked
                && self.social.workspace == social::Workspace::Chat
                && self.local_history_request.is_none()
                && self.scroll_to_latest_retries < 12)
            || self.pending_jump_scroll.as_ref().is_some_and(|p| {
                !p.history_requested
                    && p.retries < 24
                    && !self.app_locked
                    && self.social.workspace == social::Workspace::Chat
                    && self.local_history_request.is_none()
            })
            || (self.focus_reply_composer
                && !self.app_locked
                && self.social.workspace == social::Workspace::Chat);
        let idle_lock_remaining = if !self.app_locked && self.app_lock_config.idle_timeout_secs > 0
        {
            Some(
                Duration::from_secs(self.app_lock_config.idle_timeout_secs)
                    .saturating_sub(self.last_activity.get().elapsed()),
            )
        } else {
            None
        };
        let needs = super::TimerNeeds {
            shell_unrequested: !self.shell.is_requested(),
            pending_post_render,
            voice_active: self.media.voice.is_some(),
            voice_recording: self.composer_tools.recorder.is_some(),
            call_active: self.call_is_connected(),
            sync_active: self.is_sync_active(),
            quit_deadline: self.shell.quit_deadline(),
            next_typing_expiry: self.typing.values().map(|(_, until)| *until).min(),
            qr_countdown_active: !self.is_logged_in
                && !self.app_locked
                && self.qr_state == QrState::Ready,
            qr_expires_at: self.qr_expires_at,
            banner_expires_at: self.banner.as_ref().and_then(|banner| banner.expires_at),
            highlight_expires_at: self
                .rich
                .highlighted_message
                .as_ref()
                .map(|(_, _, until)| *until),
            next_toast_deadline: self.pending_toasts.iter().map(|toast| toast.deadline).min(),
            idle_lock_remaining,
            message_entrance_delay: crate::winui::next_entrance_delay(&self.message_entrances, now),
            info_sidebar_delay: crate::winui::next_right_sidebar_delay(
                self.info_sidebar.phase,
                now,
            ),
        };
        let Some(delay) = super::next_timer_delay(now, needs) else {
            self.poll_timer = None;
            self.poll_timer_deadline = None;
            return;
        };
        let deadline = now + delay;
        let should_reset = self.poll_timer.is_none()
            || self.poll_timer_deadline.is_none_or(|current| {
                deadline + Duration::from_millis(8) < current || current <= now
            });
        if should_reset {
            self.poll_timer_deadline = Some(deadline);
            self.poll_timer = Some(context.set_timeout(delay, Message::Tick));
        }
    }
}

fn classify_sidebar_preview(raw: &str) -> (String, assets::PreviewIconKind, String) {
    let cleaned = crate::gui::winui_bridge::sanitize_preview_text(raw);
    let trimmed = cleaned.trim();
    let is_media_or_call = |s: &str| -> bool {
        let t = s.trim();
        t.starts_with("Hình ảnh")
            || t.starts_with("Nhãn dán")
            || t.starts_with("Sticker")
            || t.starts_with("Video")
            || t.starts_with("Tin nhắn thoại")
            || t.starts_with("Tập tin")
            || t.starts_with("Cuộc gọi")
            || t.starts_with("Bạn bị nhỡ")
            || t.starts_with("Bạn đã hủy")
            || t.starts_with("📞")
            || t.starts_with("📹")
            || t.starts_with("http://")
            || t.starts_with("https://")
    };
    let (prefix, body) = match trimmed.split_once(": ") {
        Some((p, rest))
            if p.chars().count() <= 36
                && !p.contains("http://")
                && !p.contains("https://")
                && is_media_or_call(rest) =>
        {
            (format!("{p}: "), rest.trim())
        }
        _ => (String::new(), trimmed),
    };
    if body.starts_with("Hình ảnh") || body.starts_with("GIF") || body.starts_with("[GIF]") {
        return (prefix, assets::PreviewIconKind::Image, body.to_string());
    }
    if body.starts_with("Nhãn dán") || body.starts_with("Sticker") {
        return (prefix, assets::PreviewIconKind::Sticker, body.to_string());
    }
    if body.starts_with("Video") {
        return (prefix, assets::PreviewIconKind::Video, body.to_string());
    }
    if body.starts_with("Tin nhắn thoại") {
        return (prefix, assets::PreviewIconKind::Voice, body.to_string());
    }
    if body.starts_with("Tập tin") {
        return (prefix, assets::PreviewIconKind::File, body.to_string());
    }
    if body.starts_with("http://") || body.starts_with("https://") {
        return (prefix, assets::PreviewIconKind::Link, body.to_string());
    }
    if body.starts_with("Cuộc gọi")
        || body.starts_with("Bạn bị nhỡ")
        || body.starts_with("Bạn đã hủy")
        || body.starts_with("📞")
        || body.starts_with("📹")
    {
        let stripped = body.trim_start_matches(['📞', '📹']).trim();
        let lower = stripped.to_lowercase();
        let is_video = body.starts_with("📹") || lower.contains("video");
        let is_missed = lower.contains("nhỡ") || lower.contains("hủy");
        let is_incoming = lower.contains("đến") || lower.contains("bị nhỡ");
        let kind = match (is_video, is_incoming, is_missed) {
            (false, _, true) => assets::PreviewIconKind::CallMissedAudio,
            (false, true, false) => assets::PreviewIconKind::CallIncomingAudio,
            (false, false, false) => assets::PreviewIconKind::CallOutgoingAudio,
            (true, _, true) => assets::PreviewIconKind::CallMissedVideo,
            (true, true, false) => assets::PreviewIconKind::CallIncomingVideo,
            (true, false, false) => assets::PreviewIconKind::CallOutgoingVideo,
        };
        return (prefix, kind, stripped.to_string());
    }
    (prefix, assets::PreviewIconKind::Plain, body.to_string())
}

fn event_affects_sidebar(event: &WorkerEvent, avatar_keys: &HashSet<String>) -> bool {
    match event {
        WorkerEvent::LoginSuccess { .. }
        | WorkerEvent::ThreadsUpdated { .. }
        | WorkerEvent::HistoryThreadsLoaded { .. }
        | WorkerEvent::LocalHistoryLoaded { .. }
        | WorkerEvent::MessageSent { .. }
        | WorkerEvent::QuoteSent { .. }
        | WorkerEvent::AttachmentSent { .. }
        | WorkerEvent::StickerSent { .. }
        | WorkerEvent::ScheduledMessageSent { .. }
        | WorkerEvent::MessageDeleted { .. }
        | WorkerEvent::MessageDeletionsSynced { .. }
        | WorkerEvent::MessageRecalled { .. }
        | WorkerEvent::MessageEdited { .. }
        | WorkerEvent::VanishExpired { .. }
        | WorkerEvent::VanishSettingChanged { .. }
        | WorkerEvent::MuteSnapshot { .. }
        | WorkerEvent::PinnedSnapshot { .. }
        | WorkerEvent::MuteEventsReceived { .. }
        | WorkerEvent::SeenEventsReceived(_)
        | WorkerEvent::Typing(_)
        | WorkerEvent::ReadPointsSynced { .. }
        | WorkerEvent::ArchivedChatStatusSynced { .. }
        | WorkerEvent::ArchivedChatStatusUpdated { .. }
        | WorkerEvent::ArchivedChatListSynced { .. }
        | WorkerEvent::ArchivedThreadUpdated { .. }
        | WorkerEvent::FriendStatusChecked { .. }
        | WorkerEvent::GroupLeft { .. }
        | WorkerEvent::BackgroundAccountActivity(_)
        | WorkerEvent::ConversationLabelsSynced { .. }
        | WorkerEvent::ConversationLabelUpdateFailed { .. }
        | WorkerEvent::AccountSwitched { .. }
        | WorkerEvent::PhoneSyncFinished(_)
        | WorkerEvent::SyncFinished { .. }
        | WorkerEvent::BackupImportFinished { .. }
        | WorkerEvent::ForgotLockSignedOut
        | WorkerEvent::LocalDataWiped
        | WorkerEvent::SessionExpired(_)
        | WorkerEvent::LoggedOut => true,
        WorkerEvent::ImageReady { key, png } => png.is_some() && avatar_keys.contains(key),
        WorkerEvent::BackupImageFetched { key, png, .. } => {
            png.is_some() && avatar_keys.contains(key)
        }
        WorkerEvent::HistoryLoadFinished { completed, .. } => *completed,
        _ => false,
    }
}

fn prepare_gui_event(event: GuiEvent) -> Option<WorkerEvent> {
    match event {
        GuiEvent::AttachmentsPrepared(batch) => Some(attachments::prepared_files(batch)),
        GuiEvent::QrReady { qr_login, qr_image } => Some(WorkerEvent::QrReady {
            timeout_secs: u64::try_from(qr_login.qr_timeout.max(10)).unwrap_or(180),
            png: super::util::color_image_to_png(&qr_image),
        }),
        GuiEvent::StickerImageReady { key, image } => {
            let png = if super::util::is_avatar_image_key(&key) {
                super::util::color_image_to_circular_avatar_png(&image)
            } else {
                super::util::color_image_to_png(&image)
            };
            if calls::is_frame_key(&key) {
                png.map(|png| WorkerEvent::CallVideoFrame { key, png })
            } else {
                Some(WorkerEvent::ImageReady { key, png })
            }
        }
        GuiEvent::AnimatedImageReady {
            key,
            gif_bytes,
            first_frame,
        } => {
            let png = if super::util::is_avatar_image_key(&key) {
                super::util::color_image_to_circular_avatar_png(&first_frame)
            } else {
                Some(EncodedImage::new(gif_bytes))
            };
            Some(WorkerEvent::ImageReady { key, png })
        }
        GuiEvent::BackupImageFetched { scope, key, result } => {
            if !Arc::ptr_eq(&scope, &crate::gui::winui_bridge::media_scope()) {
                return None;
            }
            let png = result.ok().and_then(|(image, permit)| {
                let encoded = super::util::color_image_to_png(&image);
                drop(permit);
                encoded
            });
            Some(WorkerEvent::BackupImageFetched { scope, key, png })
        }
        GuiEvent::MapImageReady { key, image } => Some(WorkerEvent::MapImageReady {
            key,
            png: super::util::color_image_to_png(&image),
        }),
        GuiEvent::ScreenshotCaptured {
            path,
            width,
            height,
            image,
        } => Some(WorkerEvent::ScreenshotCaptured {
            path,
            width,
            height,
            png: super::util::color_image_to_png(&image),
        }),
        GuiEvent::PrintImageReady {
            request_id,
            printers,
            image_bytes,
            image_dims,
            preview,
        } => Some(WorkerEvent::PrintImageReady {
            request_id,
            printers,
            image_bytes,
            image_dims,
            preview_png: super::util::color_image_to_png(&preview),
        }),
        GuiEvent::DocPreviewReady {
            msg_id,
            text,
            thumb,
            pages_png,
        } => Some(WorkerEvent::DocPreviewReady {
            msg_id,
            text,
            thumb_png: thumb.as_ref().and_then(super::util::color_image_to_png),
            pages_png,
        }),
        other => convert_event(other),
    }
}

fn spawn_event_bridge(
    raw_rx: Receiver<GuiEvent>,
    prepared_tx: std::sync::mpsc::Sender<WorkerEvent>,
    wake_pending: Arc<AtomicBool>,
    completion: ComponentCompletion<Message>,
) {
    let _ = std::thread::Builder::new()
        .name("winui-event-bridge".into())
        .spawn(move || {
            let mut batch: Vec<GuiEvent> = Vec::with_capacity(64);
            while let Ok(first) = raw_rx.recv() {
                batch.clear();
                batch.push(first);
                while batch.len() < 64 {
                    match raw_rx.try_recv() {
                        Ok(next) => batch.push(next),
                        Err(TryRecvError::Empty) | Err(TryRecvError::Disconnected) => break,
                    }
                }
                let mut latest_frames: HashMap<String, usize> = HashMap::new();
                for (idx, ev) in batch.iter().enumerate() {
                    if let GuiEvent::StickerImageReady { key, .. } = ev {
                        if calls::is_frame_key(key) {
                            latest_frames.insert(key.clone(), idx);
                        }
                    }
                }
                let mut queued_any = false;
                for (idx, ev) in batch.drain(..).enumerate() {
                    if let GuiEvent::StickerImageReady { ref key, .. } = ev {
                        if calls::is_frame_key(key) && latest_frames.get(key) != Some(&idx) {
                            continue;
                        }
                    }
                    if let Some(prepared) = prepare_gui_event(ev) {
                        if prepared_tx.send(prepared).is_err() {
                            return;
                        }
                        queued_any = true;
                    }
                }
                if queued_any
                    && !wake_pending.swap(true, Ordering::AcqRel)
                    && !completion.clone().complete(Message::WorkerReady)
                {
                    return;
                }
            }
            let _ = prepared_tx.send(WorkerEvent::Disconnected);
            if !wake_pending.swap(true, Ordering::AcqRel) {
                let _ = completion.complete(Message::WorkerReady);
            }
        });
}

fn transcript_at_latest(view: ScrollViewMetrics) -> bool {
    view.extent_height - view.viewport_height - view.vertical_offset <= 16.0
}

pub(super) fn thread_activity_ts(thread: &Thread) -> i64 {
    let msg_ts = thread
        .messages
        .iter()
        .map(|msg| crate::clock::normalize_ts_ms(msg.ts))
        .max()
        .unwrap_or(0);
    let sidebar_ts = crate::clock::normalize_ts_ms(thread.presentation.last_message_ts);
    let preview_ts =
        crate::clock::normalize_ts_ms(thread.messages.last().map(|m| m.ts).unwrap_or(0));
    msg_ts.max(sidebar_ts).max(preview_ts)
}

fn convert_event(event: GuiEvent) -> Option<WorkerEvent> {
    use WorkerEvent as W;
    match event {
        GuiEvent::WinUiChatToolsFinished { uin, epoch, result } => {
            Some(W::ChatToolsFinished(uin, epoch, result))
        }
        GuiEvent::WinUiMessageSearchFinished {
            uin,
            epoch,
            request_id,
            result,
        } => Some(W::MessageSearchFinished(uin, epoch, request_id, result)),
        GuiEvent::ScheduledListUpdated { uin, epoch } => Some(W::ScheduledListUpdated(uin, epoch)),
        GuiEvent::SocialProfileLoaded {
            uin,
            epoch,
            target_uid,
            result,
        } => Some(W::ProfileLoaded(uin, epoch, target_uid, result)),
        GuiEvent::SocialAvatarsLoaded { uin, epoch, result } => {
            Some(W::SocialAvatarsLoaded(uin, epoch, result))
        }
        GuiEvent::ScheduledMessageSent {
            uin,
            epoch,
            client_message_id,
            thread_id,
            text,
            msg_id,
        } => Some(W::ScheduledMessageSent {
            uin,
            epoch,
            client_message_id,
            thread_id,
            text,
            msg_id,
        }),
        GuiEvent::QrReady { .. } => None,
        GuiEvent::QrScanned { name } => Some(W::QrScanned(name)),
        GuiEvent::QrFailed(err) => Some(W::QrFailed(err)),
        GuiEvent::LoginSuccess { name, uin, avatar } => Some(W::LoginSuccess { name, uin, avatar }),
        GuiEvent::FriendsLoaded {
            account,
            epoch,
            ids,
        } => Some(W::FriendsLoaded {
            account,
            epoch,
            ids,
        }),
        GuiEvent::SocialTimelineLoaded {
            account,
            epoch,
            result,
        } => Some(W::TimelineLoaded {
            account,
            epoch,
            result,
        }),
        GuiEvent::LoginFailed(err) => Some(W::LoginFailed(err)),
        GuiEvent::ThreadsUpdated {
            account,
            epoch,
            threads,
        }
        | GuiEvent::StartupThreadsLoaded {
            account,
            epoch,
            threads,
        }
        | GuiEvent::SyncThreadsUpdated {
            account,
            epoch,
            threads,
        } => Some(W::ThreadsUpdated {
            account,
            epoch,
            threads,
            live: false,
        }),
        GuiEvent::LiveThreadsUpdated {
            account,
            epoch,
            threads,
        } => Some(W::ThreadsUpdated {
            account,
            epoch,
            threads,
            live: true,
        }),
        GuiEvent::HistoryThreadsLoaded {
            threads,
            account_uin,
            epoch,
            user_initiated,
            window_edge_ts,
        } => Some(W::HistoryThreadsLoaded {
            account: account_uin,
            epoch,
            threads,
            user_initiated,
            window_edge_ts,
        }),
        GuiEvent::LocalHistoryLoaded { request, thread } => {
            Some(W::LocalHistoryLoaded { request, thread })
        }
        GuiEvent::MessageSent {
            client_message_id,
            thread_id,
            text,
            msg_id,
        } => Some(W::MessageSent {
            client_message_id,
            thread_id,
            text,
            msg_id,
        }),
        GuiEvent::QuoteSent {
            client_message_id,
            thread_id,
            text,
            msg_id,
            quoted,
        } => Some(W::QuoteSent {
            client_message_id,
            thread_id,
            text,
            msg_id,
            quoted,
        }),
        GuiEvent::SendFailed {
            thread_id,
            text,
            error,
        } => Some(W::SendFailed {
            thread_id,
            text,
            error,
        }),
        GuiEvent::AttachmentSent { thread_id, msg } => Some(W::AttachmentSent {
            thread_id,
            message: msg,
        }),
        GuiEvent::AttachmentUpload { batch_id, progress } => {
            Some(W::AttachmentUpload { batch_id, progress })
        }
        GuiEvent::StickerImageReady { .. }
        | GuiEvent::AnimatedImageReady { .. }
        | GuiEvent::BackupImageFetched { .. } => None,
        GuiEvent::VoicePlaybackStarted { handle } => Some(W::VoiceStarted(handle)),
        GuiEvent::VoicePlaybackFailed { msg_id, error } => Some(W::VoiceFailed(msg_id, error)),
        GuiEvent::MediaSaved { url, result } => Some(W::MediaSaved(url, result)),
        GuiEvent::StickerImageFailed { key, .. } => Some(W::ImageFailed { key }),
        GuiEvent::SessionExpired(reason) => Some(W::SessionExpired(reason)),
        GuiEvent::PhoneLookupFinished { uin, epoch, result } => {
            Some(W::PhoneLookupFinished(uin, epoch, result))
        }
        GuiEvent::FriendRequestFinished {
            uin,
            epoch,
            user_id,
            result,
            feedback,
        } => Some(W::FriendRequestFinished {
            uin,
            epoch,
            user_id,
            result,
            feedback,
        }),
        GuiEvent::GroupMembersLoaded {
            uin,
            epoch,
            group_id,
            members,
        } => Some(W::GroupMembersLoaded(uin, epoch, group_id, members)),
        GuiEvent::CallStateChanged(state) => Some(W::CallStateChanged(state)),
        GuiEvent::IncomingCall {
            caller_id,
            caller_name,
            is_video,
            is_group,
            ..
        } => Some(W::IncomingCall(calls::Incoming {
            caller_id,
            caller_name,
            is_video,
            is_group,
        })),
        GuiEvent::CallRejected { code, reason } => Some(W::CallRejected(code, reason)),
        GuiEvent::SessionUnreachable(reason) => Some(W::SessionUnreachable(reason)),
        GuiEvent::LoggedOut => Some(W::LoggedOut),
        GuiEvent::StatusUpdate(text) => Some(W::StatusUpdate(text)),
        GuiEvent::TypingEventsReceived(events) => Some(W::Typing(events)),
        GuiEvent::RefreshFinished {
            threads,
            messages,
            errors,
            manual,
        } => Some(W::RefreshFinished {
            threads,
            messages,
            errors,
            manual,
        }),
        GuiEvent::UpdateCheckFinished { result, silent } => {
            Some(W::UpdateCheckFinished { result, silent })
        }
        GuiEvent::UpdateDownloadStatus {
            downloading,
            message,
        } => Some(W::UpdateDownloadStatus {
            downloading,
            message,
        }),
        GuiEvent::UpdateDownloadProgress { downloaded, total } => {
            Some(W::UpdateDownloadProgress { downloaded, total })
        }
        GuiEvent::UpdateAppliedAndRestarting(message) => {
            Some(W::UpdateAppliedAndRestarting(message))
        }
        GuiEvent::ReactionEventsReceived(events) => Some(W::ReactionEvents(events)),
        GuiEvent::ReactionFinished {
            uin,
            epoch,
            thread_id,
            msg_id,
            ts,
            result,
        } => Some(W::ReactionFinished {
            uin,
            epoch,
            thread_id,
            msg_id,
            ts,
            result,
        }),
        GuiEvent::MessageDeletionsSynced { account, epoch, deletions } => {
            Some(W::MessageDeletionsSynced { account, epoch, deletions })
        }
        GuiEvent::MessageDeleted {
            thread_id,
            msg_id,
            ts,
        } => Some(W::MessageDeleted {
            thread_id,
            msg_id,
            ts,
        }),
        GuiEvent::MessageRecalled {
            thread_id,
            msg_id,
            ts,
        } => Some(W::MessageRecalled {
            thread_id,
            msg_id,
            ts,
        }),
        GuiEvent::MessagePinResult {
            account,
            epoch,
            thread_id,
            msg_id,
            pin,
            topic_id,
            error,
        } => Some(W::MessagePinResult {
            account,
            epoch,
            thread_id,
            msg_id,
            pin,
            topic_id,
            error,
        }),
        GuiEvent::ThreadRenamed {
            uin,
            epoch,
            thread_id,
            new_name,
            removed,
            error,
        } => Some(W::ThreadRenamed {
            uin,
            epoch,
            thread_id,
            new_name,
            removed,
            error,
        }),
        GuiEvent::StickerStoreLoaded(packs) => Some(W::StickerStoreLoaded(packs)),
        GuiEvent::StickerPackItemsLoaded { cate_id, items, .. } => {
            Some(W::StickerPackItemsLoaded { cate_id, items })
        }
        GuiEvent::StickerSearchResults { keyword, items } => {
            Some(W::StickerSearchResults { keyword, items })
        }
        GuiEvent::ComposerStickerSuggestions {
            account,
            epoch,
            keyword,
            items,
        } => Some(W::ComposerStickerSuggestions {
            account,
            epoch,
            keyword,
            items,
        }),
        GuiEvent::GifTrendingLoaded(items) => Some(W::GifTrendingLoaded(items)),
        GuiEvent::GifSearchResults { keyword, items } => {
            Some(W::GifSearchResults { keyword, items })
        }
        GuiEvent::StickerSent {
            client_message_id,
            thread_id,
            msg_id,
            sticker_id,
            cate_id,
            sticker_type,
        } => Some(W::StickerSent {
            client_message_id,
            thread_id,
            msg_id,
            sticker_id,
            cate_id,
            sticker_type,
        }),
        GuiEvent::QuickMessagesLoaded(items) => Some(W::QuickMessagesLoaded(items)),
        GuiEvent::BankAccountsLoaded { accounts, banks } => {
            Some(W::BankAccountsLoaded { accounts, banks })
        }
        GuiEvent::ComposerToolResult { kind, ok, message } => {
            Some(W::ComposerToolResult { kind, ok, message })
        }
        GuiEvent::BoardPinsUpdated {
            account,
            epoch,
            thread_id,
            result,
            user_initiated,
        } => Some(W::BoardPinsUpdated {
            account,
            epoch,
            thread_id,
            result,
            user_initiated,
        }),
        GuiEvent::ForwardFinished { target_name, error } => {
            Some(W::ForwardFinished(target_name, error))
        }
        GuiEvent::MessageEdited {
            thread_id,
            old_msg_id,
            new_text,
            new_msg_id,
            new_ts,
            ..
        } => Some(W::MessageEdited {
            thread_id,
            old_msg_id,
            new_text,
            new_msg_id,
            new_ts,
        }),
        GuiEvent::VanishExpired {
            thread_id,
            expired_ids,
        } => Some(W::VanishExpired {
            thread_id,
            expired_ids,
        }),
        GuiEvent::MuteSnapshotSynced {
            account,
            epoch,
            mute_map,
        } => Some(W::MuteSnapshot {
            account,
            epoch,
            mute_map,
        }),
        GuiEvent::PinnedSnapshotSynced {
            account,
            epoch,
            pinned_ids,
        } => Some(W::PinnedSnapshot {
            account,
            epoch,
            pinned_ids,
        }),
        GuiEvent::ConversationLabelsSynced {
            uin,
            activation_gen,
            snapshot,
        } => Some(W::ConversationLabelsSynced {
            account: uin,
            epoch: activation_gen,
            snapshot,
        }),
        GuiEvent::ConversationLabelUpdateFailed {
            uin,
            activation_gen,
            error,
        } => Some(W::ConversationLabelUpdateFailed {
            account: uin,
            epoch: activation_gen,
            error,
        }),
        GuiEvent::HistoryLoadFinished {
            thread_id,
            account_uin,
            completed,
        } => Some(W::HistoryLoadFinished {
            thread_id,
            account_uin,
            completed,
        }),
        GuiEvent::HistoryReachedStart {
            thread_id,
            account_uin,
        } => Some(W::HistoryReachedStart {
            thread_id,
            account_uin,
        }),
        GuiEvent::ProxyUpdated(result) => Some(W::ProxyUpdated(result)),
        GuiEvent::AccountSwitched {
            uin,
            epoch,
            name,
            avatar,
            threads,
            ..
        } => Some(W::AccountSwitched {
            uin,
            epoch,
            name,
            avatar,
            threads,
        }),
        GuiEvent::AccountSwitchFailed(err) => Some(W::AccountSwitchFailed(err)),
        GuiEvent::ScriptToast { message, .. } => Some(W::ScriptToast(message)),
        GuiEvent::SettingsSaveFailed => Some(W::SettingsSaveFailed),
        GuiEvent::SettingsFlushed => Some(W::SettingsFlushed),
        GuiEvent::SystemWakeDetected { .. } => Some(W::SystemWakeDetected),
        GuiEvent::ForgotLockSignedOut => Some(W::ForgotLockSignedOut),
        GuiEvent::LocalDataWiped => Some(W::LocalDataWiped),
        GuiEvent::PhoneSyncProgress {
            uin,
            progress,
            status,
        } => Some(W::PhoneSyncProgress {
            uin,
            progress,
            status,
        }),
        GuiEvent::PhoneSyncFinished {
            uin,
            threads,
            protocol,
            added,
            phone_added,
            cloud_added,
            active_threads,
            conversations_discovered,
            cancelled,
            failure_reason,
            error,
            phone_error,
            warnings,
        } => Some(W::PhoneSyncFinished(sync::PhoneSyncFinished {
            uin,
            threads,
            protocol,
            added,
            phone_added,
            cloud_added,
            active_threads,
            conversations_discovered,
            cancelled,
            failure_reason,
            error,
            phone_error,
            warnings,
        })),
        GuiEvent::SyncFinished {
            added,
            errors,
            cancelled,
        } => Some(W::SyncFinished {
            added,
            errors,
            cancelled,
        }),
        GuiEvent::BackupFileSelected { operation, path } => {
            Some(W::BackupFileSelected { operation, path })
        }
        GuiEvent::BackupKeyRecovered { operation, result } => {
            Some(W::BackupKeyRecovered { operation, result })
        }
        GuiEvent::BackupProgress { operation, phase } => {
            Some(W::BackupProgress { operation, phase })
        }
        GuiEvent::BackupImportFinished { operation, result } => {
            Some(W::BackupImportFinished { operation, result })
        }
        GuiEvent::SeenEventsReceived(events) => Some(W::SeenEventsReceived(events)),
        GuiEvent::ReadPointsSynced {
            account,
            epoch,
            points,
        } => Some(W::ReadPointsSynced {
            account,
            epoch,
            points,
        }),
        GuiEvent::MuteEventsReceived {
            account,
            epoch,
            events,
        } => Some(W::MuteEventsReceived {
            account,
            epoch,
            events,
        }),
        GuiEvent::BackgroundAccountActivity(activity) => {
            Some(W::BackgroundAccountActivity(activity))
        }
        GuiEvent::HistoryStatusUpdate { text, account_uin } => {
            Some(W::HistoryStatusUpdate { text, account_uin })
        }
        GuiEvent::VoicePlaybackFallback { msg_id, notice } => {
            Some(W::VoicePlaybackFallback { msg_id, notice })
        }
        GuiEvent::StickerSuggestKeywordsLoaded(keywords) => {
            Some(W::StickerSuggestKeywordsLoaded(keywords))
        }
        GuiEvent::FriendStatusChecked {
            uin,
            epoch,
            user_id,
            status,
            online,
            is_oa,
        } => Some(W::FriendStatusChecked {
            uin,
            epoch,
            user_id,
            status,
            online,
            is_oa,
        }),
        GuiEvent::ArchivedChatStatusSynced {
            uin,
            activation_gen,
            enabled,
        } => Some(W::ArchivedChatStatusSynced {
            uin,
            activation_gen,
            enabled,
        }),
        GuiEvent::ArchivedChatStatusUpdated {
            uin,
            activation_gen,
            enabled,
            previous,
            op_seq,
            error,
        } => Some(W::ArchivedChatStatusUpdated {
            uin,
            activation_gen,
            enabled,
            previous,
            op_seq,
            error,
        }),
        GuiEvent::ArchivedChatListSynced {
            uin,
            activation_gen,
            items,
            version,
        } => Some(W::ArchivedChatListSynced {
            uin,
            activation_gen,
            items,
            version,
        }),
        GuiEvent::ArchivedThreadUpdated {
            uin,
            activation_gen,
            thread_id,
            is_group,
            archived,
            previous_archived,
            op_seq,
            version,
            synced_snapshot,
            error,
        } => Some(W::ArchivedThreadUpdated {
            uin,
            activation_gen,
            thread_id,
            is_group,
            archived,
            previous_archived,
            op_seq,
            version,
            synced_snapshot,
            error,
        }),
        GuiEvent::VanishSettingChanged {
            thread_id,
            duration_sec,
            started_at_sec,
        } => Some(W::VanishSettingChanged {
            thread_id,
            duration_sec,
            started_at_sec,
        }),
        GuiEvent::GroupLeft {
            uin,
            activation_gen,
            group_id,
            success,
            error,
        } => Some(W::GroupLeft {
            uin,
            activation_gen,
            group_id,
            success,
            error,
        }),
        GuiEvent::ReminderDue(items) => Some(W::ReminderDue(items)),
        GuiEvent::ReminderListUpdated => Some(W::ReminderListUpdated),
        GuiEvent::PollDetailLoaded { poll_id, result } => {
            Some(W::PollDetailLoaded { poll_id, result })
        }
        GuiEvent::PollVoted { poll_id, result } => Some(W::PollVoted { poll_id, result }),
        GuiEvent::ZInstantCardLoaded { msg_id, card } => {
            Some(W::ZInstantCardLoaded { msg_id, card })
        }
        GuiEvent::LinkPreviewReady(meta) => Some(W::LinkPreviewReady(meta)),
        GuiEvent::MapImageFailed { key, error } => Some(W::MapImageFailed { key, error }),
        GuiEvent::MessageTranslated {
            thread_id,
            msg_id,
            text,
            generation,
        } => Some(W::MessageTranslated {
            thread_id,
            msg_id,
            text,
            generation,
        }),
        GuiEvent::PrintImageFailed {
            request_id,
            printers,
            error,
        } => Some(W::PrintImageFailed {
            request_id,
            printers,
            error,
        }),
        GuiEvent::ImagePrintFinished { request_id, result } => {
            Some(W::ImagePrintFinished { request_id, result })
        }
        GuiEvent::PrintPageExported { request_id, result } => {
            Some(W::PrintPageExported { request_id, result })
        }
        GuiEvent::AlbumSaved { album_key, result } => Some(W::AlbumSaved { album_key, result }),
        GuiEvent::FileDownloaded(result) => Some(W::FileDownloaded(result)),
        GuiEvent::DocPreviewFailed { msg_id, err } => Some(W::DocPreviewFailed { msg_id, err }),
        GuiEvent::GroupNoteLoaded {
            thread_id,
            uin,
            note,
            watch,
            error,
        } => Some(W::GroupNoteLoaded {
            thread_id,
            uin,
            note,
            watch,
            error,
        }),
        GuiEvent::GroupNoteSaved {
            thread_id,
            saved_at_label,
            error,
        } => Some(W::GroupNoteSaved {
            thread_id,
            saved_at_label,
            error,
        }),
        GuiEvent::GroupStatsReady {
            thread_id,
            uin,
            stats,
        } => Some(W::GroupStatsReady {
            thread_id,
            uin,
            stats,
        }),
        GuiEvent::GroupSummaryReady { message } => Some(W::GroupSummaryReady { message }),
        GuiEvent::ScriptLogsUpdated { thread_id } => Some(W::ScriptLogsUpdated { thread_id }),
        GuiEvent::ThreadScriptsLoaded {
            thread_id,
            scripts,
            logs,
        } => Some(W::ThreadScriptsLoaded {
            thread_id,
            scripts,
            logs,
        }),
        GuiEvent::ThreadScriptSaved {
            thread_id,
            close_editor,
            ok,
            toast,
            logs,
        } => Some(W::ThreadScriptSaved {
            thread_id,
            close_editor,
            ok,
            toast,
            logs,
        }),
        GuiEvent::ThreadScriptRunResult {
            thread_id,
            output,
            outbox,
            toasts,
            is_group,
            logs,
        } => Some(W::ThreadScriptRunResult {
            thread_id,
            output,
            outbox,
            toasts,
            is_group,
            logs,
        }),
        _ => None,
    }
}

impl Component for WinUiApp {
    type Input = ();
    type Message = Message;

    fn create(_input: &(), context: &ComponentContext<Self>) -> Self {
        let mut settings = AppSettings::winui_load();
        settings.autostart_on_boot = shell::autostart_enabled().unwrap_or(false);
        crate::media::set_selected_mic_device(&settings.selected_mic_device);
        crate::media::set_selected_camera_device(&settings.selected_camera_device);
        crate::media::set_mic_gain_percent(settings.mic_gain_percent);
        let boot = take_bootstrap();
        let (tx, rx) = channel();
        let mut is_logged_in = false;
        let mut user_name = String::new();
        let mut user_uin = String::new();
        let mut user_phone = String::new();
        let mut user_avatar: Option<String> = None;
        let mut dev_mode = false;
        let mut app_locked = false;
        let mut lock_corrupted = false;
        let mut app_lock_config = crate::app_lock::AppLockConfig::default();

        if let Some(WinUiBootstrap {
            mut session,
            dev_mode: boot_dev_mode,
        }) = boot
        {
            dev_mode = boot_dev_mode;
            if session.proxy_url.is_none() && !settings.proxy_url.trim().is_empty() {
                let _ = session.set_proxy(Some(&settings.proxy_url));
            } else if let Some(ref proxy) = session.proxy_url {
                if settings.proxy_url.trim().is_empty() {
                    settings.proxy_url = proxy.clone();
                }
            }
            crate::session::set_privacy_blocker(
                settings.block_typing,
                settings.block_delivered,
                settings.block_seen,
            );
            is_logged_in = session.login.is_some() && !session.is_expired_marked();
            if let Some(login) = session.login.as_ref() {
                user_name = login.display_name.clone();
                user_uin = login.uin.clone();
                user_phone = login.phone.clone();
                user_avatar = (!login.avatar.is_empty()).then(|| login.avatar.clone());
            }
            crate::account_manager::set_active_uin(&user_uin);
            crate::gui::winui_bridge::reset_media_scope(&user_uin);
            settings.switch_account_preferences(None, &user_uin, now_unix());
            let cfg_res = crate::app_lock::AppLockConfig::load_default();
            let has_creds = crate::account_manager::has_any_saved_credentials();
            let (start_locked, corrupted) =
                crate::app_lock::should_lock_on_startup(&cfg_res, has_creds);
            app_locked = start_locked;
            lock_corrupted = corrupted;
            app_lock_config = cfg_res.ok().flatten().unwrap_or_default();
            let gui_tx = GuiTx::new(tx.clone(), eframe::egui::Context::default());
            crate::gui::winui_bridge::spawn_worker(session, gui_tx, settings.receive_beta_updates);
        }

        let (prepared_tx, prepared_rx) = channel();
        let worker_wake_pending = Arc::new(AtomicBool::new(false));
        spawn_event_bridge(
            rx,
            prepared_tx,
            Arc::clone(&worker_wake_pending),
            context.completion(),
        );
        #[cfg(windows)]
        {
            let show_completion = context.completion();
            crate::single_instance::set_show_wake(Some(Box::new(move || {
                let _ = show_completion.clone().complete(Message::ShellEvent);
            })));
        }
        let idle_lock_enabled = Rc::new(Cell::new(
            app_lock_config.idle_timeout_secs > 0 && !app_locked,
        ));
        let dismiss_settings_on_esc = Rc::new(Cell::new(false));
        let dismiss_profile_on_esc = Rc::new(Cell::new(false));
        let chat_escape_enabled = Rc::new(Cell::new(false));
        let ctrl_to_send = Rc::new(Cell::new(settings.send_message_key == "cmd_enter"));
        let composer_popup_active = Rc::new(Cell::new(false));
        let last_activity = Rc::new(Cell::new(Instant::now()));
        let root_pointer_moved = {
            let idle = Rc::clone(&idle_lock_enabled);
            let activity = Rc::clone(&last_activity);
            RoutedCallback::new(move |_: PointerEventInfo| {
                if idle.get() && activity.get().elapsed() >= Duration::from_secs(1) {
                    activity.set(Instant::now());
                }
                false
            })
        };
        let root_key_down = {
            let idle = Rc::clone(&idle_lock_enabled);
            let activity = Rc::clone(&last_activity);
            let dismiss = Rc::clone(&dismiss_settings_on_esc);
            let dismiss_profile = Rc::clone(&dismiss_profile_on_esc);
            let chat_escape_enabled = Rc::clone(&chat_escape_enabled);
            let key_sender = context.sender();
            RoutedCallback::new(move |event: KeyEventInfo| {
                if idle.get() && activity.get().elapsed() >= Duration::from_secs(1) {
                    activity.set(Instant::now());
                }
                if event.key == VirtualKey::ESCAPE {
                    let message = if dismiss_profile.get() {
                        Message::CloseProfile
                    } else if dismiss.get() {
                        Message::ToggleSettings
                    } else if chat_escape_enabled.get() {
                        Message::ChatEscape
                    } else {
                        return false;
                    };
                    if !event.status.was_down {
                        let _ = key_sender.send(message);
                    }
                    return true;
                }
                if event.key == VirtualKey::L && event.modifiers.contains(InputModifiers::CONTROL) {
                    let _ =
                        key_sender.send(Message::LockSettings(lock::LockSettingsAction::LockNow));
                    return true;
                }
                if event.key == VirtualKey::Q && event.modifiers.contains(InputModifiers::CONTROL) {
                    if !event.status.was_down {
                        let _ = key_sender.send(Message::AccountMenu("quit".to_owned()));
                    }
                    return true;
                }
                if event.key == VirtualKey::P
                    && event.modifiers.contains(InputModifiers::CONTROL)
                    && event.modifiers.contains(InputModifiers::SHIFT)
                {
                    if !event.status.was_down {
                        let _ = key_sender.send(Message::SelectSettingsCategory(2));
                    }
                    return true;
                }
                let ctrl = event.modifiers.contains(InputModifiers::CONTROL);
                let shift = event.modifiers.contains(InputModifiers::SHIFT);
                let alt = event.modifiers.contains(InputModifiers::ALT);
                if (alt && !ctrl && !shift && event.key == VirtualKey::A)
                    || (ctrl && shift && !alt && matches!(event.key, VirtualKey::A | VirtualKey::X))
                {
                    if !event.status.was_down {
                        let _ = key_sender.send(Message::TriggerScreenshot);
                    }
                    return true;
                }
                false
            })
        };
        let composer_key_down = {
            let ctrl = Rc::clone(&ctrl_to_send);
            let popup = Rc::clone(&composer_popup_active);
            let composer_sender = context.sender();
            RoutedCallback::new(move |info: KeyEventInfo| {
                if popup.get() && !info.modifiers.contains(InputModifiers::ALT) {
                    if info.key == VirtualKey::UP {
                        let _ = composer_sender.send(Message::ComposerNavKey(-1));
                        return true;
                    }
                    if info.key == VirtualKey::DOWN {
                        let _ = composer_sender.send(Message::ComposerNavKey(1));
                        return true;
                    }
                    if info.key == VirtualKey::TAB
                        || (info.original_key == VirtualKey::ENTER
                            && info.key == VirtualKey::ENTER
                            && !info.modifiers.contains(InputModifiers::SHIFT)
                            && !info.modifiers.contains(InputModifiers::CONTROL))
                    {
                        let _ = composer_sender.send(Message::ComposerNavCommit);
                        return true;
                    }
                }
                if ((info.key == VirtualKey::V && info.modifiers.contains(InputModifiers::CONTROL))
                    || (info.key == VirtualKey::INSERT
                        && info.modifiers.contains(InputModifiers::SHIFT)))
                    && !info.modifiers.contains(InputModifiers::ALT)
                    && (crate::gui::messages::clipboard_has_image()
                        || crate::gui::attachments::clipboard_has_file_list())
                {
                    let _ = composer_sender.send(Message::PasteImage);
                    return true;
                }
                if info.original_key == VirtualKey::ENTER
                    && info.key == VirtualKey::ENTER
                    && !info.modifiers.contains(InputModifiers::SHIFT)
                    && (!ctrl.get() || info.modifiers.contains(InputModifiers::CONTROL))
                {
                    let _ = composer_sender.send(Message::SendComposer);
                    return true;
                }
                false
            })
        };
        let transcript_ref = ElementRef::<ScrollView>::new();
        let pointer_over_transcript = Rc::new(Cell::new(false));
        let transcript_wheel_active = Rc::new(Cell::new(false));
        let transcript_metrics = Rc::new(Cell::new(None));
        let transcript_bounds = Rc::new(Cell::new((0.0_f64, 0.0_f64, 0.0_f64, 0.0_f64)));
        let window_size_dips = Rc::new(Cell::new((0.0_f64, 0.0_f64)));
        let transcript_target_y = Rc::new(Cell::new(None::<(f64, Instant)>));
        let last_transcript_scroll_at = Rc::new(Cell::new(None));
        let transcript_pin_to_latest = Rc::new(Cell::new(true));
        let hover_actions_mounted = Rc::new(Cell::new(false));
        let transcript_scroll_speed = Rc::new(Cell::new(settings.normalized_scroll_speed()));
        let sender = context.sender();
        let last_view = Cell::new(None);
        let last_offset = Cell::new(None::<f64>);
        let last_extent = Cell::new(0.0_f64);
        let last_viewport = Cell::new(0.0_f64);
        let obs_metrics = Rc::clone(&transcript_metrics);
        let obs_last_scroll = Rc::clone(&last_transcript_scroll_at);
        let obs_hover = Rc::clone(&hover_actions_mounted);
        let obs_pin = Rc::clone(&transcript_pin_to_latest);
        let obs_target = Rc::clone(&transcript_target_y);
        let obs_ref = transcript_ref.clone();
        let transcript_observation = transcript_ref.observe_view(move |metrics| {
            obs_metrics.set(Some(metrics));
            let max_y = (metrics.extent_height - metrics.viewport_height).max(0.0);
            let prev_extent = last_extent.replace(metrics.extent_height);
            let prev_viewport = last_viewport.replace(metrics.viewport_height);
            let prev_offset = last_offset.replace(Some(metrics.vertical_offset));
            if let Some(prev_y) = prev_offset {
                if (metrics.vertical_offset - prev_y).abs() > 0.5 {
                    obs_last_scroll.set(Some(Instant::now()));
                    if obs_hover.replace(false) {
                        let _ = sender.send(Message::ClearHoveredMessageActions);
                    }
                }
            }
            let in_flight_wheel_target = obs_target
                .get()
                .filter(|(_, at)| at.elapsed() <= crate::winui::TRANSCRIPT_WHEEL_TARGET_TIMEOUT);
            if let Some((target, _)) = in_flight_wheel_target {
                if (metrics.vertical_offset - target.clamp(0.0, max_y)).abs() <= 0.5 {
                    obs_target.set(None);
                }
            } else {
                obs_target.set(None);
                let (next_pin, should_snap) = crate::winui::update_transcript_pin_state(
                    obs_pin.get(),
                    prev_offset,
                    prev_extent,
                    prev_viewport,
                    metrics.vertical_offset,
                    metrics.extent_height,
                    metrics.viewport_height,
                );
                obs_pin.set(next_pin);
                if should_snap {
                    let _ = obs_ref.request_scroll_to(0.0, max_y, false, |_| {});
                }
            }
            let at_latest = transcript_at_latest(metrics);
            if metrics.viewport_height > 0.0 && metrics.viewport_width > 0.0 {
                let view = (metrics.viewport_width, metrics.viewport_height, at_latest);
                if last_view.replace(Some(view)) != Some(view) {
                    let _ = sender.send(Message::ChatViewportChanged(metrics));
                }
            }
        });
        let jump_active_seq = Rc::new(Cell::new(0_u64));
        let jump_rendered_row_idx = Rc::new(Cell::new(None::<(u64, usize)>));
        let jump_prefix_ref = ElementRef::<Grid>::new();
        let jump_target_ref = ElementRef::<Grid>::new();
        let jump_prefix_height = Rc::new(Cell::new(None::<(u64, f64)>));
        let jump_target_height = Rc::new(Cell::new(None::<(u64, f64)>));
        let jump_sender = context.sender();
        let observe_jump_host = |host_ref: &ElementRef<Grid>,
                                 height_cell: &Rc<Cell<Option<(u64, f64)>>>| {
            let active_seq = Rc::clone(&jump_active_seq);
            let cell = Rc::clone(height_cell);
            let tx = jump_sender.clone();
            host_ref.observe_composition_host(move |event| {
                let height = match event {
                    CompositionHostEvent::Ready { height, .. }
                    | CompositionHostEvent::Metrics { height, .. } => height,
                };
                if height.is_finite() && height > 0.5 {
                    let seq = active_seq.get();
                    if seq != 0 {
                        let prev = cell.get();
                        if prev.is_none_or(|(s, h)| s != seq || (h - height).abs() > 0.5) {
                            cell.set(Some((seq, height)));
                            let _ = tx.send(Message::JumpScrollMeasured(seq));
                        }
                    }
                }
            })
        };
        let _jump_prefix_observation = observe_jump_host(&jump_prefix_ref, &jump_prefix_height);
        let _jump_target_observation = observe_jump_host(&jump_target_ref, &jump_target_height);
        let sidebar_width_override = settings.sidebar_width.map(f64::from);
        let mut app = Self {
            is_logged_in,
            user_name,
            user_uin,
            user_phone,
            user_avatar,
            active_account_epoch: crate::account_manager::account_epoch(),
            dev_mode,
            status_msg: if is_logged_in {
                "Trực tuyến · Đồng bộ thời gian thực".into()
            } else {
                "Sẵn sàng đăng nhập".into()
            },
            connection_warning: None,
            proxy_input: settings.proxy_url.clone(),
            settings,
            settings_open: false,
            settings_close_ref: ElementRef::new(),
            settings_gear_ref: ElementRef::new(),
            settings_focus_pending: false,
            account_popup_revision: 0,
            settings_category: 0,
            logout_confirm_open: false,
            wipe_confirm_open: false,
            pending_delete_message: None,
            pending_recall_message: None,
            saved_accounts: Vec::new(),
            account_switch_in_flight: false,
            login_tab: LoginTab::Qr,
            phone_input: String::new(),
            password_input: String::new(),
            login_in_progress: false,
            login_status_msg: String::new(),
            qr_state: QrState::Loading,
            qr_scanned_name: String::new(),
            qr_status: "Đang tạo mã QR đăng nhập…".into(),
            qr_timeout_secs: 180,
            qr_expires_at: None,
            qr_png: None,
            threads: Vec::new(),
            social: social::Social::default(),
            sync: sync::SyncState::default(),
            chat_tools: chat_tools_ui::State::default(),
            info_sidebar: info_sidebar::State::default(),
            group_ws: group_workspace::State::default(),
            devtools: devtools::State::default(),
            settings_ext: settings_views::State::default(),
            sidebar_width_override,
            sidebar_resize_drag: None,
            sidebar_resize_hovered: false,
            composer_tools: composer_tools::State::default(),
            message_search: message_search::State::default(),
            sidebar_org: sidebar_org::State::default(),
            rich: rich_messages::State::default(),
            viewers: viewers::State::default(),
            background_unread: HashMap::new(),
            call: None,
            selected_thread_id: None,
            stay_on_welcome: false,
            thread_filter: ThreadFilter::All,
            conversation_labels: Vec::new(),
            selected_label_ids: HashSet::new(),
            label_filter_popup_revision: 0,
            search_query: String::new(),
            hydrating: HashSet::new(),
            hydrated_threads: HashSet::new(),
            loading_older: HashSet::new(),
            fetching_group_members: HashSet::new(),
            history_start_reached: HashSet::new(),
            message_window: 80,
            local_history_seq: 0,
            local_history_request: None,
            last_sent_seen: HashMap::new(),
            composer_text: String::new(),
            hovered_message_actions: None,
            open_message_reactions: None,
            reaction_picker_revealed: 0,
            reaction_picker_anim_id: 0,
            reaction_picker_timer: None,
            reaction_burst: None,
            reaction_burst_timer: None,
            reaction_burst_id: 0,
            focused_message_actions: None,
            elevated_transcript_row: None,
            active_message_popup_host: None,
            composer_ref: ElementRef::new(),
            focus_reply_composer: false,
            transcript_ref,
            _transcript_observation: transcript_observation,
            transcript_height: 0.0,
            transcript_width: 0.0,
            transcript_at_latest: true,
            scroll_to_latest: false,
            scroll_to_latest_animated: false,
            scroll_to_latest_sent_y: None,
            message_entrances: HashMap::new(),
            settings_focus_retries: 0,
            scroll_to_latest_retries: 0,
            jump_scroll_seq: 0,
            jump_active_seq,
            jump_rendered_row_idx,
            jump_prefix_ref,
            jump_target_ref,
            jump_prefix_height,
            jump_target_height,
            _jump_prefix_observation,
            _jump_target_observation,
            pending_jump_scroll: None,
            replying_to: None,
            pending_attachments: Vec::new(),
            attachment_uploads: BTreeMap::new(),
            attachment_drag: None,
            attachment_revision: 0,
            media: media::Media::default(),
            drafts: HashMap::new(),
            last_typing_sent: None,
            typing: HashMap::new(),
            reaction_inbox: crate::reactions::ReactionInbox::default(),
            own_reaction_overrides: HashMap::new(),
            synced_deletions: HashMap::new(),
            pinned_expanded: false,
            board_pins: HashMap::new(),
            pending_message_pins: HashSet::new(),
            images: HashMap::new(),
            pending_images: HashSet::new(),
            failed_images: HashSet::new(),
            app_lock_config,
            app_locked,
            lock_corrupted,
            lock_input: String::new(),
            lock_message: String::new(),
            lock_settings: lock::LockSettings::default(),
            lock_reset_open: false,
            lock_reset_pending: false,
            last_activity,
            shell: shell::Shell::default(),
            update_checking: false,
            update_downloading: false,
            update_progress: 0.0,
            update_status: String::new(),
            update_info: None,
            banner: None,
            pending_toasts: Vec::new(),
            last_chime_at: None,
            system_dark: false,
            window_width: 1120.0,
            window_height: 740.0,
            worker_disconnected: false,
            prepared_rx,
            worker_wake_pending,
            #[cfg(feature = "winui-offline-fixture")]
            fixture_timer: None,
            poll_timer: None,
            poll_timer_deadline: None,
            sidebar_dirty: true,
            sidebar_key_revision: 0,
            sidebar_keys: Vec::new(),
            sidebar_avatar_keys: HashSet::new(),
            sidebar_source: None,
            idle_lock_enabled,
            dismiss_settings_on_esc,
            dismiss_profile_on_esc,
            chat_escape_enabled,
            ctrl_to_send,
            composer_popup_active,
            pointer_over_transcript,
            transcript_wheel_active,
            transcript_metrics,
            transcript_bounds,
            window_size_dips,
            transcript_target_y,
            last_transcript_scroll_at,
            transcript_pin_to_latest,
            hover_actions_mounted,
            transcript_scroll_speed,
            root_pointer_moved,
            root_key_down,
            composer_key_down,
        };

        let old_exe = std::env::current_exe().ok();
        if let Some(exe_path) = old_exe {
            let _ = std::fs::remove_file(exe_path.with_extension("exe.old"));
            let _ = std::fs::remove_file(exe_path.with_extension("old"));
        }

        app.reload_saved_accounts();
        if app.is_logged_in {
            app.schedule_load_drafts(context);
            app.schedule_load_reminders(context);
            let _ = WinUiApp::send_worker(WorkerCmd::RefreshThreads);
        } else if !app.app_locked {
            app.request_login_qr();
        }
        let _ = WinUiApp::send_worker(WorkerCmd::CheckForUpdates { silent: true });
        #[cfg(feature = "winui-offline-fixture")]
        if offline_fixture::is_running() {
            app.start_fixture(context);
            app.sync_callback_flags();
            app.refresh_sidebar_cache(&context.sender());
            app.sync_timer(context);
            return app;
        }
        app.tick_shell(context);
        app.sync_callback_flags();
        app.refresh_sidebar_cache(&context.sender());
        app.sync_timer(context);
        app
    }

    fn update(&mut self, message: Message, context: &ComponentContext<Self>) {
        self.dispatch_message(message, context);
        self.sync_sticker_suggestions(context);
        self.sync_media_window();
        self.sync_callback_flags();
        self.refresh_sidebar_cache(&context.sender());
        self.sync_timer(context);
    }

    fn view(&self, _input: &(), context: &mut ViewContext<Self>) -> View {
        self.sync_callback_flags();
        let dark = self.effective_dark();
        let palette = Palette::for_mode_with_settings(dark, &self.settings);
        let scheme_cb = context.callback(Message::ColorSchemeChanged);
        context.on_color_scheme(scheme_cb);
        context.on_window_size(context.callback(Message::WindowSizeChanged));
        context.window_visuals(
            WindowVisuals::new()
                .client_size(1120.0, 740.0)
                .constraints(WindowConstraints {
                    min_width: Some(780.0),
                    min_height: Some(520.0),
                    max_width: None,
                    max_height: None,
                })
                .theme(if dark {
                    WindowTheme::Dark
                } else {
                    WindowTheme::Light
                }),
        );
        let content: View = if self.app_locked {
            self.render_lock_screen(&palette, context).into()
        } else if self.account_switch_in_flight {
            self.render_account_switch(&palette)
        } else if !self.is_logged_in {
            self.render_login_screen(&palette, context).into()
        } else {
            self.render_workspace(&palette, context).into()
        };
        let mut fullscreen_overlays: Vec<View> = Vec::new();
        if self.settings_open
            && self.is_logged_in
            && !self.app_locked
            && !self.account_switch_in_flight
        {
            fullscreen_overlays.push(self.render_settings_overlay(&palette, context));
        }
        if let Some(profile) = self.render_profile_overlay(&palette, context) {
            fullscreen_overlays.push(profile);
        }
        if self.is_logged_in && !self.app_locked && !self.account_switch_in_flight {
            if let Some(modal) = self.render_composer_modals(&palette, context) {
                fullscreen_overlays.push(modal);
            }
            fullscreen_overlays.extend(self.render_sidebar_org_modals(&palette, context));
            fullscreen_overlays.extend(self.render_rich_modals(&palette, context));
            fullscreen_overlays.extend(self.render_viewer_modals(&palette, context));
            fullscreen_overlays.extend(self.render_group_workspace_modals(&palette, context));
            if let Some(lightbox) = self.render_timeline_lightbox(&palette, context) {
                fullscreen_overlays.push(lightbox);
            }
            if let Some(call_stage) = self.render_call_stage_overlay(&palette, context) {
                fullscreen_overlays.push(call_stage);
            }
        }
        let call_slot = if let Some(call) = self.render_call(&palette, context) {
            Border::new().grid_row(0).content(call)
        } else {
            Border::new().grid_row(0)
        };
        let base_grid = Grid::new()
            .rows([GridLength::Auto, GridLength::STAR])
            .children((call_slot, Border::new().grid_row(1).content(content)));
        let mut root_layers: Vec<View> = vec![base_grid.into()];
        root_layers.extend(fullscreen_overlays);
        let content = Border::new()
            .on_pointer_moved(self.root_pointer_moved.clone())
            .on_preview_key_down(self.root_key_down.clone())
            .content(Grid::new().children(root_layers))
            .content_dialog(self.render_delete_message_dialog(context));
        let layout = Grid::new()
            .rows([GridLength::Auto, GridLength::STAR])
            .children((
                self.render_title_bar(&palette, context),
                Border::new()
                    .grid_row(1)
                    .content(content)
                    .content_dialog(self.render_recall_message_dialog(context)),
            ))
            .content_dialog(self.render_logout_dialog(context));
        context.window_title("Zaslop");
        Border::new()
            .content(layout)
            .content_dialog(self.render_wipe_dialog(context))
            .content_dialog(self.render_delete_thread_dialog(context))
            .content_dialog(self.render_leave_group_dialog(context))
    }
}

impl WinUiApp {
    fn dispatch_message(&mut self, message: Message, context: &ComponentContext<Self>) {
        if self.account_switch_in_flight
            && !matches!(
                message,
                Message::Tick
                    | Message::AdvanceReactionBurst(_)
                    | Message::AdvanceReactionPicker(_)
                    | Message::WorkerReady
                    | Message::ShellEvent
                    | Message::ShellReady(_)
                    | Message::ColorSchemeChanged(_)
                    | Message::WindowSizeChanged(_)
                    | Message::MediaWindowClosed(_)
            )
        {
            return;
        }
        if matches!(
            &message,
            Message::ColorSchemeChanged(_)
                | Message::SearchChanged(_)
                | Message::FilterChanged(_)
                | Message::ToggleLabelFilter(_)
                | Message::ClearLabelFilters
                | Message::AssignThreadLabel(_, _, _)
                | Message::SelectThread(_)
                | Message::WorkspaceSelected(_)
                | Message::ThreadPin(_, _)
                | Message::ThreadMute(_, _)
                | Message::ThreadMarkUnread(_)
                | Message::ThreadHide(_)
                | Message::ThemeSelected(_)
                | Message::AddAccount
                | Message::SwitchAccount(_)
                | Message::TryUnlock
                | Message::LockResetClosed(_)
                | Message::LogoutDialogClosed(_)
                | Message::WipeDialogClosed(_)
                | Message::DeleteMessageDialogClosed(_)
                | Message::RecallMessageDialogClosed(_)
                | Message::SidebarOrg(_)
        ) {
            self.mark_sidebar_dirty();
        }
        match message {
            Message::Tick => self.handle_timer_tick(context),
            #[cfg(feature = "winui-offline-fixture")]
            Message::Fixture(step) => self.run_fixture_step(step, context),
            Message::WorkerReady => self.drain_worker_events(context),
            Message::ShellEvent => self.tick_shell(context),
            Message::DownloadFolderPicked(path) => self.finish_download_folder(path),
            Message::DismissSettingsBackdrop => {
                if self.settings_open && !self.logout_confirm_open && !self.wipe_confirm_open {
                    self.close_settings();
                }
            }
            Message::ShellReady(hwnd) => {
                let wake = context.sender();
                let wheel_state = shell::TranscriptWheelHookState {
                    main_hwnd: std::ptr::null_mut(),
                    transcript_ref: self.transcript_ref.clone(),
                    active: Rc::clone(&self.transcript_wheel_active),
                    pointer_over: Rc::clone(&self.pointer_over_transcript),
                    metrics: Rc::clone(&self.transcript_metrics),
                    bounds: Rc::clone(&self.transcript_bounds),
                    window_size_dips: Rc::clone(&self.window_size_dips),
                    target_y: Rc::clone(&self.transcript_target_y),
                    last_scroll_at: Rc::clone(&self.last_transcript_scroll_at),
                    pin_to_latest: Rc::clone(&self.transcript_pin_to_latest),
                    hover_mounted: Rc::clone(&self.hover_actions_mounted),
                    scroll_speed: Rc::clone(&self.transcript_scroll_speed),
                    wake: wake.clone(),
                };
                self.shell
                    .install(hwnd, wake, context.completion(), wheel_state);
            }
            Message::CloseToTrayToggled(value) => {
                self.settings.winui_set_close_to_tray(value);
                self.save_settings();
            }
            Message::ColorSchemeChanged(scheme) => {
                self.system_dark = scheme == ColorScheme::Dark;
            }
            Message::WindowSizeChanged(size) => {
                self.window_width = size.width;
                self.window_height = size.height;
            }
            Message::ChatViewportChanged(view) => {
                self.transcript_width = view.viewport_width;
                self.transcript_height = view.viewport_height;
                let at_latest = transcript_at_latest(view);
                if self.transcript_pin_to_latest.get() && !at_latest {
                    self.scroll_to_latest = true;
                }
                self.transcript_at_latest = at_latest;
                if self.pending_jump_scroll.is_some() {
                    self.try_execute_jump_scroll();
                }
                self.shell.ensure_child_wheel_hooks();
            }
            Message::ScrollToLatest => {
                self.cancel_pending_jump_scroll();
                self.transcript_pin_to_latest.set(true);
                self.scroll_to_latest = true;
                self.scroll_to_latest_animated = true;
                self.scroll_to_latest_sent_y = None;
                self.scroll_to_latest_retries = 0;
                self.transcript_target_y.set(None);
            }
            Message::ClearHoveredMessageActions => {
                self.hovered_message_actions = None;
                self.close_reaction_picker();
                self.sync_elevated_transcript_row();
            }
            Message::FocusComposer => {
                if !self.app_locked && self.social.workspace == social::Workspace::Chat {
                    let _ = self.composer_ref.request_focus();
                }
            }
            Message::OpenExternalUrl(url) => {
                if let Some(safe_url) = crate::winui::normalize_clickable_web_url(&url) {
                    if let Err(error) = crate::gui::messages::open_external_url(&safe_url) {
                        self.set_banner(BannerKind::Error, error);
                    }
                } else {
                    self.set_banner(BannerKind::Warning, "Liên kết không hợp lệ.");
                }
            }
            Message::LoginTab(tab) => {
                self.login_tab = tab;
                if tab == LoginTab::Qr
                    && self.qr_state == QrState::Failed
                    && !self.login_in_progress
                {
                    self.request_login_qr();
                }
            }
            Message::PhoneChanged(value) => self.phone_input = value.to_string(),
            Message::PasswordChanged(value) => self.password_input = value.to_string(),
            Message::SubmitPassword => {
                let phone = self.phone_input.trim().to_string();
                if self.login_in_progress
                    || self.account_switch_in_flight
                    || phone.is_empty()
                    || self.password_input.is_empty()
                {
                    return;
                }
                self.login_in_progress = true;
                self.login_status_msg.clear();
                if WinUiApp::send_worker(WorkerCmd::LoginPassword {
                    phone,
                    pass: self.password_input.clone(),
                }) {
                    self.qr_status = "Đang đăng nhập…".into();
                } else {
                    self.login_in_progress = false;
                    self.login_status_msg = "Không thể gửi yêu cầu đăng nhập.".into();
                }
            }
            Message::RequestQr => {
                if self.login_in_progress || self.account_switch_in_flight {
                    return;
                }
                self.request_login_qr();
            }
            Message::UnlockPasscodeChanged(value) => self.lock_input = value.to_string(),
            Message::TryUnlock => {
                if !self.app_locked || self.lock_corrupted {
                    return;
                }
                self.verify_unlock();
            }
            Message::ConfirmLockReset => {
                self.lock_reset_open = self.app_locked && !self.lock_reset_pending
            }
            Message::LockResetClosed(result) => self.confirm_lock_reset(result),
            Message::LockSettings(action) => self.update_lock_settings(action),
            Message::ToggleSettings => {
                if self.settings_open {
                    self.close_settings();
                } else {
                    self.open_settings(0);
                }
            }
            Message::SelectSettingsCategory(index) => {
                if index < 10 && self.is_logged_in && !self.app_locked {
                    if !self.settings_open {
                        self.open_settings(index);
                    } else {
                        self.select_settings_category(index);
                    }
                }
            }
            Message::AutostartToggled(value) => match shell::set_autostart(value) {
                Ok(()) => {
                    self.settings.autostart_on_boot = value;
                    self.save_settings();
                }
                Err(error) => {
                    crate::logger::log_error("winui::autostart", &error.to_string());
                    self.set_banner(
                        BannerKind::Error,
                        "Không thể thay đổi cài đặt khởi động cùng Windows.",
                    );
                }
            },
            Message::RememberLoginToggled(value) => {
                self.settings.remember_login = value;
                self.save_settings();
            }
            Message::LanguageSelected(Some(index)) => {
                self.settings.language = if index == 1 {
                    "English"
                } else {
                    "Tiếng Việt"
                }
                .to_string();
                self.save_settings();
            }
            Message::LanguageSelected(None) => {}
            Message::DoubleClickReplyToggled(value) => {
                self.settings.double_click_to_reply = value;
                self.save_settings();
            }
            Message::ShowTypingToggled(value) => {
                self.settings.show_typing_indicator = value;
                self.save_settings();
            }
            Message::RenderMarkdownToggled(value) => {
                self.settings.render_markdown = value;
                self.save_settings();
            }
            Message::SendKeySelected(Some(index)) => {
                self.settings.send_message_key =
                    if index == 1 { "cmd_enter" } else { "enter" }.to_string();
                self.save_settings();
            }
            Message::SendKeySelected(None) => {}
            Message::AutoCheckUpdatesToggled(value) => {
                self.settings.auto_check_updates = value;
                self.save_settings();
            }
            Message::ReceiveBetaUpdatesToggled(value) => {
                self.settings.receive_beta_updates = value;
                crate::gui::worker::set_receive_beta_updates(value);
                self.save_settings();
            }
            Message::CallFromSelected(Some(index)) => {
                self.settings.allow_call_from = match index {
                    0 => "Tất cả mọi người",
                    2 => "Chỉ bạn bè",
                    _ => "Bạn bè và người lạ từng liên hệ",
                }
                .to_string();
                self.save_settings();
            }
            Message::CallFromSelected(None) => {}
            Message::CallDeviceSelected(camera, Some(device)) => {
                if camera {
                    crate::media::set_selected_camera_device(&device);
                    self.settings.selected_camera_device = device;
                } else {
                    crate::media::set_selected_mic_device(&device);
                    self.settings.selected_mic_device = device;
                }
                self.save_settings();
            }
            Message::CallDeviceSelected(_, None) => {}
            Message::MicGainChanged(value) => {
                if value.is_finite() {
                    let gain = value.max(0.0).min(200.0).round() as u32;
                    self.settings.mic_gain_percent = gain;
                    crate::media::set_mic_gain_percent(gain);
                    self.save_settings();
                }
            }
            Message::AccountMenu(key) => {
                if self.app_locked || !self.is_logged_in {
                    return;
                }
                self.account_popup_revision = self.account_popup_revision.wrapping_add(1);
                match key.as_str() {
                    "account" => {
                        self.open_profile(self.user_uin.clone(), self.user_name.clone());
                    }
                    "settings" => self.open_settings(0),
                    "data_sync" => self.open_settings(3),
                    "data_downloads" => self.open_download_folder(),
                    "data_choose" => self.choose_download_folder(context),
                    "data_wipe" => self.wipe_confirm_open = true,
                    "data_refresh" => self.update(Message::RefreshThreads, context),
                    "lang_vi" => self.update(Message::LanguageSelected(Some(0)), context),
                    "lang_en" => self.update(Message::LanguageSelected(Some(1)), context),
                    "support_updates" => {
                        self.open_settings(9);
                        self.update(Message::CheckUpdates, context);
                    }
                    "support_about" => self.set_banner(
                        BannerKind::Info,
                        format!(
                            "Zaslop {} · Ứng dụng Zalo PC gốc cho Windows.",
                            env!("CARGO_PKG_VERSION")
                        ),
                    ),
                    "logout" => self.logout_confirm_open = true,
                    "quit" => self.begin_quit(),
                    _ => {}
                }
            }
            Message::AddAccount if self.is_logged_in && !self.app_locked => {
                match crate::account_manager::save_current_account_snapshot(&self.user_uin) {
                    Ok(()) => self.reset_for_login(),
                    Err(err) => self.set_banner(
                        BannerKind::Error,
                        format!("Không thể lưu phiên hiện tại: {err}"),
                    ),
                }
            }
            Message::AddAccount => {}
            Message::SwitchAccount(uin) => self.switch_account(uin),
            Message::DismissBanner => self.banner = None,
            Message::SearchChanged(value) => self.search_query = value.to_string(),
            Message::FilterChanged(filter) => self.thread_filter = filter,
            Message::ToggleLabelFilter(label_id) => {
                if !self.selected_label_ids.remove(&label_id) {
                    self.selected_label_ids.insert(label_id);
                }
                self.mark_sidebar_dirty();
            }
            Message::ClearLabelFilters => {
                self.selected_label_ids.clear();
                self.thread_filter = ThreadFilter::All;
                self.mark_sidebar_dirty();
            }
            Message::RefreshConversationLabels => {
                if self.is_logged_in && !self.app_locked {
                    Self::send_worker(WorkerCmd::RefreshConversationLabels);
                }
            }
            Message::AssignThreadLabel(thread_id, is_group, label_id) => {
                if self.is_logged_in && !self.app_locked {
                    self.conversation_labels = crate::chat::apply_label_assignment(
                        &self.conversation_labels,
                        &thread_id,
                        is_group,
                        label_id,
                    );
                    self.mark_sidebar_dirty();
                    if !Self::send_worker(WorkerCmd::AssignConversationLabel {
                        thread_id,
                        is_group,
                        label_id,
                    }) {
                        self.set_banner(
                            BannerKind::Error,
                            "Không thể đồng bộ phân loại lúc này.",
                        );
                    }
                }
            }
            Message::SelectThread(id) => {
                self.social.workspace = social::Workspace::Chat;
                self.open_thread(id);
            }
            Message::ChatEscape => self.escape_chat(),
            Message::WorkspaceSelected(workspace) => self.select_workspace(workspace),
            Message::Sync(action) => self.update_sync(action),
            Message::SidebarRowMenu(id, key) => {
                if self.app_locked || !self.is_logged_in {
                    return;
                }
                let Some(thread) = self.threads.iter().find(|t| t.id == id) else {
                    return;
                };
                let is_pinned =
                    thread.presentation.pinned || self.settings.pinned_threads.contains(&id);
                let is_muted = thread.presentation.muted || thread.unread.muted;
                let is_group = thread.is_group;
                let action = match key.as_str() {
                    "pin" => Message::ThreadPin(id, !is_pinned),
                    "mute" => Message::ThreadMute(id, !is_muted),
                    "unread" => Message::ThreadMarkUnread(id),
                    "hide" => Message::ThreadHide(id),
                    "older" => Message::LoadOlder,
                    "archive_toggle" => {
                        let currently_archived = self
                            .sidebar_org
                            .archived_state
                            .is_archived(&id, is_group);
                        Message::SidebarOrg(sidebar_org::Action::ToggleArchiveThread(
                            id,
                            !currently_archived,
                        ))
                    }
                    "delete_thread" => {
                        Message::SidebarOrg(sidebar_org::Action::ConfirmDeleteThread(id))
                    }
                    "leave_group" => {
                        Message::SidebarOrg(sidebar_org::Action::ConfirmLeaveGroup(id))
                    }
                    "label:clear" => Message::AssignThreadLabel(id, is_group, None),
                    other => {
                        if let Some(folder_name) = other.strip_prefix("folder:") {
                            Message::SidebarOrg(sidebar_org::Action::ToggleThreadInFolder(
                                folder_name.to_owned(),
                                id,
                            ))
                        } else if let Some(raw_id) = other.strip_prefix("label:") {
                            if let Ok(lid) = raw_id.parse::<i64>() {
                                Message::AssignThreadLabel(id, is_group, Some(lid))
                            } else {
                                return;
                            }
                        } else {
                            return;
                        }
                    }
                };
                self.update(action, context);
            }
            Message::TogglePinnedExpanded => self.pinned_expanded = !self.pinned_expanded,
            Message::SendQuickLike => {
                let Some(thread) = self.selected_thread() else {
                    return;
                };
                let to_id = thread.id.clone();
                let is_group = thread.is_group;
                if Self::send_worker(WorkerCmd::SendMessage {
                    to_id,
                    text: "👍".to_string(),
                    is_group,
                }) {
                    self.focus_reply_composer = true;
                    self.status_msg = "Đang gửi tin nhắn...".into();
                } else {
                    self.set_banner(BannerKind::Error, "Không thể gửi tin nhắn lúc này.");
                }
            }
            Message::ChatTools(action) => {
                if matches!(action, chat_tools_ui::Action::NewSchedule) {
                    self.composer_tools.close_all();
                }
                self.update_chat_tools(action);
            }
            Message::InfoSidebar(action) => self.update_info_sidebar(action),
            Message::GroupWs(action) => self.update_group_workspace(action, context),
            Message::DevTools(action) => self.update_devtools(action),
            Message::SettingsExt(action) => self.update_settings_ext(action, context),
            Message::SidebarOrg(action) => self.update_sidebar_org(action),
            Message::RichMessage(action) => self.update_rich_messages(action, context),
            Message::Viewer(action) => self.update_viewers(action, context),
            Message::DraftsLoaded(uin, epoch, drafts) => {
                if self.is_current_account(&uin, epoch) {
                    for (tid, text) in drafts {
                        self.drafts.entry(tid).or_insert(text);
                    }
                }
            }
            Message::SidebarResizeHover(hovered) => {
                self.sidebar_resize_hovered = hovered;
            }
            Message::SidebarResizeStart(ev) => {
                if ev.is_left_button_pressed {
                    let current = self.effective_sidebar_width();
                    self.sidebar_resize_drag = Some((ev.window_x, current));
                }
            }
            Message::SidebarResizeMove(ev) => {
                if let Some((start_x, start_w)) = self.sidebar_resize_drag {
                    if !ev.is_left_button_pressed {
                        self.sidebar_resize_drag = None;
                        if let Some(w) = self.sidebar_width_override {
                            self.settings.sidebar_width = Some(w as f32);
                            self.save_settings();
                        }
                    } else {
                        let next = crate::winui::sidebar_width_from_pointer(
                            ev.window_x,
                            start_x,
                            start_w,
                            self.window_width,
                        );
                        self.sidebar_width_override = Some(next);
                    }
                }
            }
            Message::SidebarResizeEnd => {
                if self.sidebar_resize_drag.take().is_some() {
                    if let Some(w) = self.sidebar_width_override {
                        self.settings.sidebar_width = Some(w as f32);
                        self.save_settings();
                    }
                }
            }
            Message::SidebarResizeReset => {
                self.sidebar_resize_drag = None;
                self.sidebar_width_override = None;
                if self.settings.sidebar_width.take().is_some() {
                    self.save_settings();
                }
            }
            Message::ComposerTool(action) => self.update_composer_tool(action),
            Message::MessageSearch(action) => self.update_message_search(action),
            Message::ContactSearchChanged(value) => self.social.search = value,
            Message::PhoneLookupChanged(value) => self.change_contact_phone(value),
            Message::FindContactByPhone => self.find_contact_by_phone(),
            Message::ChatWithFoundContact => self.chat_with_found_contact(),
            Message::ContactRequest(action, id) => self.request_contact_action(action, &id),
            Message::ContactsSubtab(tab) => self.select_contacts_subtab(tab),
            Message::TimelineSubtab(tab) => self.select_timeline_subtab(tab),
            Message::TimelineFriendFilter(uid) => self.set_timeline_friend_filter(uid),
            Message::OpenTimelineLightbox(url, caption) => {
                self.open_timeline_lightbox(url, caption);
            }
            Message::CloseTimelineLightbox => self.close_timeline_lightbox(),
            Message::ReloadTimeline => self.reload_timeline(),
            Message::OpenProfile(id, name) => self.open_profile(id, name),
            Message::OpenMentionProfile(tid, msg_id, mention) => {
                self.open_mention_profile(tid, msg_id, mention);
            }
            Message::JumpScrollMeasured(seq) => {
                if self
                    .pending_jump_scroll
                    .as_ref()
                    .is_some_and(|pending| pending.seq == seq)
                {
                    self.try_execute_jump_scroll();
                }
            }
            Message::CloseProfile => self.close_profile(),
            Message::ProfileCall(id) => {
                self.close_profile();
                self.start_call(&id, false);
            }
            Message::ProfileChat(id, name) => {
                self.close_profile();
                if self.app_locked
                    || !self.is_logged_in
                    || id == self.user_uin
                    || id == "0"
                    || !crate::account_manager::is_safe_uin(&id)
                {
                    return;
                }
                if !self.threads.iter().any(|t| !t.is_group && t.id == id) {
                    self.threads.push(Thread {
                        id: id.clone(),
                        name,
                        ..Default::default()
                    });
                }
                self.social.workspace = social::Workspace::Chat;
                self.open_thread(id);
            }
            Message::ProfileCopyId(id) => {
                if message_actions::copy_text_to_clipboard(&id) {
                    self.set_banner(BannerKind::Success, "Đã sao chép Zalo ID.");
                } else {
                    self.set_banner(BannerKind::Error, "Không thể sao chép Zalo ID.");
                }
            }
            Message::CopyPhone(phone) => {
                if message_actions::copy_text_to_clipboard(&phone) {
                    self.set_banner(BannerKind::Success, "Đã sao chép số điện thoại.");
                } else {
                    self.set_banner(BannerKind::Error, "Không thể sao chép số điện thoại.");
                }
            }
            Message::ProfileOpenSettings => {
                self.close_profile();
                self.open_settings(0);
            }
            Message::ReloadSocialAvatars => self.reload_social_avatars(),
            Message::StartCall(id, video) => self.start_call(&id, video),
            Message::AnswerCall(accept) => self.answer_call(accept),
            Message::AnswerCallWithOptions(accept, cam_off) => {
                self.answer_call_with_options(accept, cam_off);
            }
            Message::DeclineCallWithMessage(text) => self.decline_call_with_message(text),
            Message::ToggleCallStageExpanded => self.toggle_call_stage_expanded(),
            Message::ToggleCallSpeakerView => self.toggle_call_speaker_view(),
            Message::ToggleCallQuickReply => self.toggle_call_quick_reply(),
            Message::EndCall => self.end_call(),
            Message::ToggleMicrophone => self.toggle_call_media(false),
            Message::ToggleCamera => self.toggle_call_media(true),
            Message::ShowCallInvites => self.toggle_call_invites(),
            Message::FilterCallInvites(query) => self.filter_call_invites(query),
            Message::InviteGroupMember(id) => self.invite_group_member(id),
            Message::RefreshThreads => {
                if !self.is_logged_in {
                    return;
                }
                self.status_msg = "Đang làm mới hội thoại...".into();
                if WinUiApp::send_worker(WorkerCmd::RefreshThreadsManual) {
                    self.set_banner(BannerKind::Info, "Đang làm mới hội thoại...");
                }
            }
            Message::ThreadPin(tid, pin) => {
                let Some(is_group) = self
                    .threads
                    .iter()
                    .find(|thread| thread.id == tid)
                    .map(|thread| thread.is_group)
                else {
                    return;
                };
                if let Some(thread) = self.threads.iter_mut().find(|thread| thread.id == tid) {
                    thread.presentation.pinned = pin;
                }
                if pin {
                    if !self.settings.pinned_threads.contains(&tid) {
                        self.settings.pinned_threads.push(tid.clone());
                    }
                } else {
                    self.settings.pinned_threads.retain(|value| value != &tid);
                }
                self.save_settings();
                WinUiApp::send_worker(WorkerCmd::PinThread {
                    thread_id: tid,
                    is_group,
                    pin,
                });
            }
            Message::ThreadMute(tid, mute) => {
                let Some(is_group) = self
                    .threads
                    .iter()
                    .find(|thread| thread.id == tid)
                    .map(|thread| thread.is_group)
                else {
                    return;
                };
                if mute {
                    crate::unread::set_muted_thread(
                        &mut self.settings.muted_threads,
                        &tid,
                        is_group,
                        -1,
                    );
                } else {
                    crate::unread::clear_muted_thread(
                        &mut self.settings.muted_threads,
                        &tid,
                        is_group,
                    );
                }
                let now = now_unix();
                if let Some(thread) = self.threads.iter_mut().find(|thread| thread.id == tid) {
                    crate::unread::apply_muted_settings_to_thread(
                        &self.settings.muted_threads,
                        thread,
                        now,
                    );
                }
                self.save_settings();
                self.status_msg = if mute {
                    "Đã tắt thông báo hội thoại.".into()
                } else {
                    "Đã bật lại thông báo hội thoại.".into()
                };
                WinUiApp::send_worker(WorkerCmd::MuteThread {
                    thread_id: tid,
                    is_group,
                    duration_sec: -1,
                    mute,
                });
            }
            Message::ThreadMarkUnread(tid) => {
                let Some(is_group) = self
                    .threads
                    .iter()
                    .find(|thread| thread.id == tid)
                    .map(|thread| thread.is_group)
                else {
                    return;
                };
                if let Some(thread) = self.threads.iter_mut().find(|thread| thread.id == tid) {
                    thread.unread.marked_unread = true;
                }
                WinUiApp::send_worker(WorkerCmd::MarkThreadUnread {
                    thread_id: tid,
                    is_group,
                    unread: true,
                });
            }
            Message::ThreadHide(tid) => {
                let Some(is_group) = self
                    .threads
                    .iter()
                    .find(|thread| thread.id == tid)
                    .map(|thread| thread.is_group)
                else {
                    return;
                };
                if let Some(thread) = self.threads.iter_mut().find(|thread| thread.id == tid) {
                    thread.presentation.hidden = true;
                }
                self.settings.hidden_threads.insert(tid.clone());
                self.save_settings();
                if self.selected_thread_id.as_deref() == Some(tid.as_str()) {
                    self.selected_thread_id = None;
                    self.composer_text.clear();
                }
                self.ensure_selection();
                WinUiApp::send_worker(WorkerCmd::HideThread {
                    thread_id: tid,
                    is_group,
                    hide: true,
                });
                self.status_msg = "Đã ẩn hội thoại khỏi danh sách.".into();
            }
            Message::ComposerChanged(value) => {
                if self.selected_thread_id.is_none() {
                    return;
                }
                self.composer_text = value.to_string();
                self.composer_tools.mention_cursor = 0;
                self.composer_tools.quick_reply_cursor = 0;
                if let Some(url) = crate::chat::extract_first_url(&self.composer_text) {
                    if url != self.composer_tools.last_preview_url {
                        self.composer_tools.last_preview_url = url.clone();
                        let _ = Self::send_worker(WorkerCmd::ParseLinkPreview { url });
                    }
                } else if !self.composer_tools.last_preview_url.is_empty()
                    || self.composer_tools.link_preview.is_some()
                {
                    self.composer_tools.last_preview_url.clear();
                    self.composer_tools.link_preview = None;
                }
                if self.composer_text.trim().is_empty() {
                    return;
                }
                let should_send = self
                    .last_typing_sent
                    .is_none_or(|sent| sent.elapsed() >= Duration::from_secs(2));
                if !should_send {
                    return;
                }
                if let Some(thread) = self.selected_thread() {
                    let thread_id = thread.id.clone();
                    let is_group = thread.is_group;
                    if WinUiApp::send_worker(WorkerCmd::SendTyping {
                        thread_id,
                        is_group,
                    }) {
                        self.last_typing_sent = Some(Instant::now());
                    }
                }
            }
            Message::RequestStickerSuggestions(keyword) => {
                self.request_sticker_suggestions(keyword);
            }
            Message::TriggerScreenshot => {
                if self.is_logged_in && !self.app_locked {
                    let _ = Self::send_worker(WorkerCmd::TriggerScreenshot);
                }
            }
            Message::ComposerNavKey(delta) => {
                let mention_len = self.active_mention_candidates().len();
                if mention_len > 0 {
                    let cur = self.composer_tools.mention_cursor % mention_len;
                    self.composer_tools.mention_cursor = if delta < 0 {
                        (cur + mention_len - 1) % mention_len
                    } else {
                        (cur + 1) % mention_len
                    };
                } else {
                    let qr_len = self.active_quick_reply_matches().len();
                    if qr_len > 0 {
                        let cur = self.composer_tools.quick_reply_cursor % qr_len;
                        self.composer_tools.quick_reply_cursor = if delta < 0 {
                            (cur + qr_len - 1) % qr_len
                        } else {
                            (cur + 1) % qr_len
                        };
                    }
                }
            }
            Message::ComposerNavCommit => {
                let mentions = self.active_mention_candidates();
                if !mentions.is_empty() {
                    let idx = self.composer_tools.mention_cursor % mentions.len();
                    let name = mentions[idx].0.clone();
                    self.update(Message::PickMention(name), context);
                    return;
                }
                let matches: Vec<String> = self
                    .active_quick_reply_matches()
                    .into_iter()
                    .map(|item| item.message.clone())
                    .collect();
                if !matches.is_empty() {
                    let idx = self.composer_tools.quick_reply_cursor % matches.len();
                    self.update_composer_tool(composer_tools::Action::InsertQuickMessage(
                        matches[idx].clone(),
                    ));
                }
            }
            Message::SendComposer => self.submit_composer(),
            Message::AttachImages => {
                WinUiApp::send_worker(WorkerCmd::PickAttachments {
                    mode: crate::gui::attachments::PickMode::Images,
                });
            }
            Message::AttachFiles => {
                WinUiApp::send_worker(WorkerCmd::PickAttachments {
                    mode: crate::gui::attachments::PickMode::Files,
                });
            }
            Message::AttachmentDrag(zone, active) => self.attachment_drag_changed(zone, active),
            Message::AttachmentDrop(zone, revision, data) => {
                self.accept_attachment_drop(zone, revision, data, context);
            }
            Message::PasteImage => self.paste_attachment_image(context),
            Message::AttachmentInputReady(zone, revision, result) => {
                self.finish_attachment_input(zone, revision, result);
            }
            Message::ClearAttachments => {
                self.reset_attachment_input();
                self.focus_reply_composer = true;
            }
            Message::SaveMedia(id) => self.save_chat_media(&id),
            Message::ImageCopyPrepared(request, epoch, result) => {
                self.finish_image_copy(&request, epoch, result);
            }
            Message::OpenPhoto(id) | Message::OpenVideo(id) => {
                self.open_media_window(&id, context);
            }
            Message::MediaWindowAction(token, action) => {
                self.media_window_action(&token, action, context);
            }
            Message::MediaWindowClosed(token) => {
                if self
                    .media
                    .window
                    .as_ref()
                    .is_some_and(|session| session.matches(&token))
                {
                    self.close_media_window();
                }
            }
            Message::VoiceToggle(id) => self.toggle_voice(&id),
            Message::VoiceStop => self.stop_voice(),
            Message::OpenDownloadFolder => self.open_download_folder(),
            Message::RevealFileOrDownloadFolder(path) => self.reveal_file_or_download_folder(path),
            Message::ChooseDownloadFolder => self.choose_download_folder(context),
            Message::CancelReply => {
                self.replying_to = None;
                self.composer_tools.close_all();
                self.focus_reply_composer = true;
            }
            Message::PickMention(name) => {
                let insertion = format!("@{name} ");
                if let Some((at_pos, _)) = crate::winui::active_mention_query(&self.composer_text) {
                    self.composer_text.truncate(at_pos);
                } else if self
                    .composer_text
                    .chars()
                    .last()
                    .is_some_and(|ch| !ch.is_whitespace())
                {
                    self.composer_text.push(' ');
                }
                self.composer_text.push_str(&insertion);
                self.focus_reply_composer = true;
            }
            Message::MessageMenuAction(target, key) => {
                self.active_message_popup_host = None;
                if let Some(code) = key.strip_prefix("react:") {
                    self.react_to_message(
                        &target,
                        code,
                        message_actions::ReactionOrigin::Trigger,
                        context,
                    );
                } else {
                    self.message_menu_action(target, &key, context);
                }
            }
            Message::ShowReactionPicker(target, open) => {
                self.set_reaction_picker(target, open, context);
            }
            Message::AdvanceReactionPicker(id) => self.advance_reaction_picker(id, context),
            Message::HoverMessageActions(target, active) => {
                self.set_message_action_visibility(target, active, false);
            }
            Message::FocusMessageActions(target, active) => {
                self.set_message_action_visibility(target, active, true);
            }
            Message::QuickReact(target, code, origin) => {
                self.react_to_message(&target, code, origin, context);
            }
            Message::AdvanceReactionBurst(id) => self.advance_reaction_burst(id, context),
            Message::LoadOlder => {
                let Some(tid) = self.selected_thread_id.clone() else {
                    return;
                };
                let total_messages = self
                    .threads
                    .iter()
                    .find(|t| t.id == tid)
                    .map_or(0, |t| t.messages.len());
                let step = crate::winui::plan_load_older_step(
                    total_messages,
                    self.message_window,
                    self.history_start_reached.contains(&tid),
                );
                if step.already_at_start {
                    self.set_banner(BannerKind::Info, "Đã tải hết lịch sử hội thoại.");
                    return;
                }
                self.message_window = step.next_window;
                if step.fetch_remote {
                    self.request_group_history(&tid, true);
                }
                self.schedule_assets();
            }
            Message::ThemeSelected(Some(index)) => {
                self.settings.theme_mode = match index {
                    0 => "dark",
                    1 => "light",
                    _ => "system",
                }
                .to_string();
                self.save_settings();
            }
            Message::ThemeSelected(None) => {}
            Message::FontScaleChanged(value) => {
                if value.is_finite() {
                    self.settings.font_scale = value as f32;
                    self.save_settings();
                }
            }
            Message::NotificationsToggled(value) => {
                self.settings.enable_notifications = value;
                self.save_settings();
            }
            Message::SoundToggled(value) => {
                self.settings.play_notification_sound = value;
                self.save_settings();
            }
            Message::BlockTypingToggled(value) => {
                self.settings.block_typing = value;
                self.apply_privacy_blocker();
                self.save_settings();
            }
            Message::BlockDeliveredToggled(value) => {
                self.settings.block_delivered = value;
                self.apply_privacy_blocker();
                self.save_settings();
            }
            Message::BlockSeenToggled(value) => {
                self.settings.block_seen = value;
                self.apply_privacy_blocker();
                self.save_settings();
            }
            Message::ProxyChanged(value) => self.proxy_input = value.to_string(),
            Message::ApplyProxy => {
                let proxy = self.proxy_input.trim().to_string();
                self.settings.proxy_url = proxy.clone();
                self.save_settings();
                if WinUiApp::send_worker(WorkerCmd::SetProxy { proxy_url: proxy }) {
                    self.set_banner(BannerKind::Info, "Đang cập nhật cấu hình proxy...");
                } else {
                    self.set_banner(BannerKind::Error, "Không thể gửi cấu hình proxy.");
                }
            }
            Message::CheckUpdates => {
                if self.update_checking {
                    return;
                }
                self.update_checking = true;
                self.update_status = "Đang kiểm tra cập nhật...".into();
                WinUiApp::send_worker(WorkerCmd::CheckForUpdates { silent: false });
            }
            Message::DownloadUpdate => {
                if self.update_downloading {
                    return;
                }
                let Some(info) = self.update_info.clone() else {
                    self.set_banner(BannerKind::Warning, "Chưa có thông tin bản cập nhật.");
                    return;
                };
                let Some(download_url) = info.download_url.clone() else {
                    self.set_banner(
                        BannerKind::Warning,
                        "Bản phát hành này không có tệp tải xuống.",
                    );
                    return;
                };
                self.update_downloading = true;
                self.update_progress = 0.0;
                self.update_status = "Đang tải bản cập nhật...".into();
                let _ = WinUiApp::send_worker(WorkerCmd::DownloadAndApplyUpdate {
                    download_url,
                    asset_name: info.asset_name.clone().unwrap_or_default(),
                    target_version: info.latest_version.clone(),
                    expected_sha256: info.expected_sha256.clone(),
                });
            }
            Message::LogoutConfirmOpen => self.logout_confirm_open = true,
            Message::LogoutDialogClosed(result) => {
                if std::mem::take(&mut self.logout_confirm_open)
                    && !self.app_locked
                    && !self.account_switch_in_flight
                    && result == ContentDialogResult::Primary
                {
                    self.status_msg = "Đang đăng xuất...".into();
                    self.reset_call();
                    WinUiApp::send_worker(WorkerCmd::Logout);
                }
            }
            Message::WipeConfirmOpen => self.wipe_confirm_open = true,
            Message::WipeDialogClosed(result) => {
                if std::mem::take(&mut self.wipe_confirm_open)
                    && !self.app_locked
                    && !self.account_switch_in_flight
                    && result == ContentDialogResult::Primary
                {
                    self.status_msg = "Đang xóa dữ liệu cục bộ...".into();
                    WinUiApp::send_worker(WorkerCmd::WipeLocalData);
                }
            }
            Message::DeleteMessageDialogClosed(result) => {
                let Some((to_id, is_group, msg)) = self.pending_delete_message.take() else {
                    return;
                };
                if result != ContentDialogResult::Primary
                    || self.app_locked
                    || self.account_switch_in_flight
                {
                    return;
                }
                self.status_msg = "Đang xóa tin nhắn...".into();
                if !WinUiApp::send_worker(WorkerCmd::DeleteForMe {
                    to_id,
                    is_group,
                    msg,
                }) {
                    self.set_banner(BannerKind::Error, "Không thể gửi yêu cầu xóa tin nhắn.");
                }
            }
            Message::RecallMessageDialogClosed(result) => {
                let Some((to_id, is_group, msg)) = self.pending_recall_message.take() else {
                    return;
                };
                if result != ContentDialogResult::Primary
                    || self.app_locked
                    || self.account_switch_in_flight
                {
                    return;
                }
                self.status_msg = "Đang thu hồi tin nhắn...".into();
                if !WinUiApp::send_worker(WorkerCmd::RecallMessage {
                    to_id,
                    is_group,
                    msg,
                }) {
                    self.set_banner(BannerKind::Error, "Không thể gửi yêu cầu thu hồi tin nhắn.");
                }
            }
        }
    }
}
