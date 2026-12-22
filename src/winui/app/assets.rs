use std::cell::RefCell;
use std::collections::HashMap;
use windows_reactor::{
    Border, Brush, Color, EncodedImage, FontWeight, Grid, HorizontalAlignment, Image, Stretch,
    TextAlignment, TextBlock, Thickness, VerticalAlignment, View,
};

use super::super::util::Palette;

const CLOUD_Z_SVG: &[u8] = include_bytes!("../../assets/zalo_ui/cloud_z.svg");
const ON_CLOUD_SVG: &[u8] = include_bytes!("../../assets/zalo_ui/on_cloud.svg");
const AVATAR_GROUP_PNG: &[u8] = include_bytes!("../../assets/zalo_ui/avatar_group.png");
const VERIFIED_SVG: &[u8] = include_bytes!("../../assets/zalo_ui/verified.svg");
const MESSAGE_PIN_PNG: &[u8] = include_bytes!("../../assets/zalo_ui/message_pin.png");
const FILE_PDF_SVG: &[u8] = include_bytes!("../../assets/zalo_ui/file_pdf.svg");
const FILE_WORD_SVG: &[u8] = include_bytes!("../../assets/zalo_ui/file_word.svg");
const FILE_EXCEL_SVG: &[u8] = include_bytes!("../../assets/zalo_ui/file_excel.svg");
const FILE_PPT_SVG: &[u8] = include_bytes!("../../assets/zalo_ui/file_ppt.svg");
const FILE_ZIP_SVG: &[u8] = include_bytes!("../../assets/zalo_ui/file_zip.svg");
const FILE_VIDEO_SVG: &[u8] = include_bytes!("../../assets/zalo_ui/file_video.svg");
const FILE_AUDIO_SVG: &[u8] = include_bytes!("../../assets/zalo_ui/file_audio.svg");
const FILE_TXT_SVG: &[u8] = include_bytes!("../../assets/zalo_ui/file_txt.svg");
const FILE_GENERIC_SVG: &[u8] = include_bytes!("../../assets/zalo_ui/file_generic.svg");
const FILE_CODE_SVG: &[u8] = include_bytes!("../../assets/zalo_ui/file_code.svg");
const FILE_DMG_SVG: &[u8] = include_bytes!("../../assets/zalo_ui/file_dmg.svg");
const FILE_IMAGE_SVG: &[u8] = include_bytes!("../../assets/zalo_ui/file_image.svg");
const FILE_AI_SVG: &[u8] = include_bytes!("../../assets/zalo_ui/file_ai.svg");
const FILE_PSD_SVG: &[u8] = include_bytes!("../../assets/zalo_ui/file_psd.svg");
const FILE_SKETCH_SVG: &[u8] = include_bytes!("../../assets/zalo_ui/file_sketch.svg");
const FILE_XML_SVG: &[u8] = include_bytes!("../../assets/zalo_ui/file_xml.svg");
const FILE_SYSTEM_SVG: &[u8] = include_bytes!("../../assets/zalo_ui/file_system.svg");
const ZALO_SYSTEM_AVATAR_PNG: &[u8] = include_bytes!("../../assets/zalo_ui/zalo_system_avatar.png");
const REACT_TRIGGER_THUMB_PNG: &[u8] = include_bytes!("../../assets/zalo_ui/react_trigger_thumb.png");
const ICON_VOICE_SVG: &[u8] = include_bytes!("../../assets/zalo_ui/icon_voice.svg");
const ICON_FOLDER_SVG: &[u8] = include_bytes!("../../assets/zalo_ui/icon_folder.svg");
const ICON_MENTION_ALL_PNG: &[u8] = include_bytes!("../../assets/zalo_ui/icon_mention_all.png");
const NO_NETWORK_SVG: &[u8] = include_bytes!("../../assets/zalo_ui/no_network.svg");
const IMG_ERROR_PNG: &[u8] = include_bytes!("../../assets/zalo_ui/img_error.png");
const PLAY_VIDEO_SVG: &[u8] = include_bytes!("../../assets/zalo_ui/play_video.svg");
const CHAT_MAP_PNG: &[u8] = include_bytes!("../../assets/zalo_ui/chat_map.png");
const CONTACTS_EMPTY_PNG: &[u8] = include_bytes!("../../assets/zalo_ui/contacts_empty.png");
const SAVED_EMPTY_PNG: &[u8] = include_bytes!("../../assets/zalo_ui/saved_empty.png");
const SCHEDULE_EMPTY_PNG: &[u8] = include_bytes!("../../assets/zalo_ui/schedule_empty.png");
const TIMELINE_EMPTY_SVG: &[u8] = include_bytes!("../../assets/zalo_ui/timeline_empty.svg");
const LOCK_SHIELD_SVG: &[u8] = include_bytes!("../../assets/zalo_ui/lock_shield.svg");
const STORAGE_CLOUD_SVG: &[u8] = include_bytes!("../../assets/zalo_ui/storage_cloud.svg");
const USER_SWITCH_SVG: &[u8] = include_bytes!("../../assets/zalo_ui/user_switch.svg");
const CALL_IN_AUDIO_SVG: &[u8] = include_bytes!("../../assets/zalo_ui/call_incoming_audio.svg");
const CALL_IN_MISSED_AUDIO_SVG: &[u8] =
    include_bytes!("../../assets/zalo_ui/call_incoming_missed_audio.svg");
const CALL_OUT_AUDIO_SVG: &[u8] = include_bytes!("../../assets/zalo_ui/call_outgoing_audio.svg");
const CALL_OUT_MISSED_AUDIO_SVG: &[u8] =
    include_bytes!("../../assets/zalo_ui/call_outgoing_missed_audio.svg");
const CALL_IN_VIDEO_SVG: &[u8] = include_bytes!("../../assets/zalo_ui/call_incoming_video.svg");
const CALL_IN_MISSED_VIDEO_SVG: &[u8] =
    include_bytes!("../../assets/zalo_ui/call_incoming_missed_video.svg");
const CALL_OUT_VIDEO_SVG: &[u8] = include_bytes!("../../assets/zalo_ui/call_outgoing_video.svg");
const CALL_OUT_MISSED_VIDEO_SVG: &[u8] =
    include_bytes!("../../assets/zalo_ui/call_outgoing_missed_video.svg");
const SYNC_WAIT_SVG: &[u8] = include_bytes!("../../assets/zalo_ui/sync_wait.svg");
const SYNC_SUCCESS_SVG: &[u8] = include_bytes!("../../assets/zalo_ui/sync_success.svg");
const SYNC_ERROR_SVG: &[u8] = include_bytes!("../../assets/zalo_ui/sync_error.svg");

const ZASLOP_WORDMARK_SVG: &[u8] = include_bytes!("../../assets/zaslop_wordmark.svg");
const ZASLOP_LOGO_MARK_PNG: &[u8] = include_bytes!("../../assets/app_icon.png");
const WELCOME_LIGHT_JPG: &[u8] = include_bytes!("../../assets/zalo_ui/welcome_light.jpg");
const WELCOME_DARK_PNG: &[u8] = include_bytes!("../../assets/zalo_ui/welcome_dark.png");
const CONVERSATION_EMPTY_PNG: &[u8] = include_bytes!("../../assets/zalo_ui/conversation_empty.png");
const SEARCH_EMPTY_KEYWORD_PNG: &[u8] =
    include_bytes!("../../assets/zalo_ui/search_empty_keyword.png");
const EMPTY_IMAGES_SVG: &[u8] = include_bytes!("../../assets/zalo_ui/empty_images.svg");
const EMPTY_FILES_SVG: &[u8] = include_bytes!("../../assets/zalo_ui/empty_files.svg");
const EMPTY_LINKS_SVG: &[u8] = include_bytes!("../../assets/zalo_ui/empty_links.svg");
const CHECK_ROUNDED_SVG: &[u8] = include_bytes!("../../assets/zalo_ui/check_rounded.svg");

const REACT_LIKE_SVG: &[u8] = include_bytes!("../../assets/zalo_ui/react_like.svg");
const REACT_HEART_SVG: &[u8] = include_bytes!("../../assets/zalo_ui/react_heart.svg");
const REACT_SMILE_SVG: &[u8] = include_bytes!("../../assets/zalo_ui/react_smile.svg");
const REACT_SURPRISED_SVG: &[u8] = include_bytes!("../../assets/zalo_ui/react_surprised.svg");
const REACT_CRY_SVG: &[u8] = include_bytes!("../../assets/zalo_ui/react_cry.svg");
const REACT_RAGE_SVG: &[u8] = include_bytes!("../../assets/zalo_ui/react_rage.svg");

const ICON_QUOTE_SVG: &str = include_str!("../../assets/zalo_ui/icons/quote.svg");
const ICON_FORWARD_SVG: &str = include_str!("../../assets/zalo_ui/icons/forward.svg");
const ICON_MORE_SVG: &str = include_str!("../../assets/zalo_ui/icons/more.svg");
const ICON_ADD_USER_SVG: &str = include_str!("../../assets/zalo_ui/icons/add_user.svg");
const ICON_CALL_SVG: &str = include_str!("../../assets/zalo_ui/icons/call.svg");
const ICON_VIDEO_CALL_SVG: &str = include_str!("../../assets/zalo_ui/icons/video_call.svg");
const ICON_VIDEO_MEDIA_SVG: &str = include_str!("../../assets/zalo_ui/icons/video_media.svg");
const ICON_SEARCH_SVG: &str = include_str!("../../assets/zalo_ui/icons/search.svg");
const ICON_SIDEBAR_LINE_SVG: &str = include_str!("../../assets/zalo_ui/icons/sidebar_line.svg");
const ICON_SIDEBAR_FILLED_SVG: &str =
    include_str!("../../assets/zalo_ui/icons/sidebar_filled.svg");
const ICON_USER_SVG: &str = include_str!("../../assets/zalo_ui/icons/user.svg");
const ICON_PHOTO_SVG: &str = include_str!("../../assets/zalo_ui/icons/photo.svg");
const ICON_ATTACH_SVG: &str = include_str!("../../assets/zalo_ui/icons/attach.svg");
const ICON_CLOCK_SVG: &str = include_str!("../../assets/zalo_ui/icons/clock.svg");
const ICON_CLOCK_FILLED_SVG: &str = include_str!("../../assets/zalo_ui/icons/clock_filled.svg");
const ICON_SEND_SVG: &str = include_str!("../../assets/zalo_ui/icons/send.svg");
const ICON_NOTIF_ON_SVG: &str = include_str!("../../assets/zalo_ui/icons/notif_on.svg");
const ICON_NOTIF_OFF_SVG: &str = include_str!("../../assets/zalo_ui/icons/notif_off.svg");
const ICON_PIN_SVG: &str = include_str!("../../assets/zalo_ui/icons/pin.svg");
const ICON_UNPIN_SVG: &str = include_str!("../../assets/zalo_ui/icons/unpin.svg");
const ICON_GROUP_SVG: &str = include_str!("../../assets/zalo_ui/icons/group.svg");
const ICON_SETTINGS_SVG: &str = include_str!("../../assets/zalo_ui/icons/settings.svg");
const ICON_REMINDER_SVG: &str = include_str!("../../assets/zalo_ui/icons/reminder.svg");
const ICON_BOARD_NOTE_SVG: &str = include_str!("../../assets/zalo_ui/icons/board_note.svg");
const ICON_EDIT_NAME_SVG: &str = include_str!("../../assets/zalo_ui/icons/edit_name.svg");
const ICON_LINK_SVG: &str = include_str!("../../assets/zalo_ui/icons/link.svg");
const ICON_TRASH_SVG: &str = include_str!("../../assets/zalo_ui/icons/trash.svg");
const ICON_CHEVRON_DOWN_SVG: &str = include_str!("../../assets/zalo_ui/icons/chevron_down.svg");
const ICON_CHEVRON_DOWN_LINE_SVG: &str =
    include_str!("../../assets/zalo_ui/icons/chevron_down_line.svg");
const ICON_CHEVRON_RIGHT_SVG: &str = include_str!("../../assets/zalo_ui/icons/chevron_right.svg");
const ICON_CHEVRON_RIGHT_LINE_SVG: &str =
    include_str!("../../assets/zalo_ui/icons/chevron_right_line.svg");
const ICON_CHEVRON_UP_SVG: &str = include_str!("../../assets/zalo_ui/icons/chevron_up.svg");
const ICON_CHEVRON_DOUBLE_DOWN_SVG: &str =
    include_str!("../../assets/zalo_ui/icons/chevron_double_down.svg");
const ICON_NAV_SETTINGS_LINE_SVG: &str =
    include_str!("../../assets/zalo_ui/icons/nav_settings_line.svg");
const ICON_NAV_SETTINGS_FILLED_SVG: &str =
    include_str!("../../assets/zalo_ui/icons/nav_settings_filled.svg");
const ICON_NAV_TODO_LINE_SVG: &str = include_str!("../../assets/zalo_ui/icons/nav_todo_line.svg");
const ICON_NOTIF_OFF_FILLED_SVG: &str =
    include_str!("../../assets/zalo_ui/icons/notif_off_filled.svg");
const ICON_MIC_LINE_SVG: &str = include_str!("../../assets/zalo_ui/icons/mic_line.svg");
const ICON_DOWNLOAD_SVG: &str = include_str!("../../assets/zalo_ui/icons/download.svg");
const ICON_FOLDER_LINE_SVG: &str = include_str!("../../assets/zalo_ui/icons/folder_line.svg");
const ICON_CHECK_CIRCLE_LINE_SVG: &str =
    include_str!("../../assets/zalo_ui/icons/check_circle_line.svg");
const ICON_CLOSE_SVG: &str = include_str!("../../assets/zalo_ui/icons/close.svg");
const ICON_TAB_CHAT_LINE_SVG: &str = include_str!("../../assets/zalo_ui/icons/tab_chat_line.svg");
const ICON_TAB_CHAT_FILLED_SVG: &str =
    include_str!("../../assets/zalo_ui/icons/tab_chat_filled.svg");
const ICON_TAB_CONTACTS_LINE_SVG: &str =
    include_str!("../../assets/zalo_ui/icons/tab_contacts_line.svg");
const ICON_TAB_CONTACTS_FILLED_SVG: &str =
    include_str!("../../assets/zalo_ui/icons/tab_contacts_filled.svg");
const ICON_STAR_SVG: &str = include_str!("../../assets/zalo_ui/icons/star.svg");
const ICON_STAR_FILLED_SVG: &str = include_str!("../../assets/zalo_ui/icons/star_filled.svg");
const ICON_SYNC_SVG: &str = include_str!("../../assets/zalo_ui/icons/sync.svg");
const ICON_LOCK_SVG: &str = include_str!("../../assets/zalo_ui/icons/lock.svg");
const ICON_SECURITY_SVG: &str = include_str!("../../assets/zalo_ui/icons/security.svg");
const ICON_STORAGE_SVG: &str = include_str!("../../assets/zalo_ui/icons/storage.svg");
const ICON_THEME_SVG: &str = include_str!("../../assets/zalo_ui/icons/theme.svg");
const ICON_TOOLS_SVG: &str = include_str!("../../assets/zalo_ui/icons/tools.svg");
const ICON_LANGUAGE_SVG: &str = include_str!("../../assets/zalo_ui/icons/language.svg");
const ICON_HELP_SVG: &str = include_str!("../../assets/zalo_ui/icons/help.svg");
const ICON_INFO_SVG: &str = include_str!("../../assets/zalo_ui/icons/info.svg");
const ICON_LOGOUT_SVG: &str = include_str!("../../assets/zalo_ui/icons/logout.svg");
const ICON_COPY_SVG: &str = include_str!("../../assets/zalo_ui/icons/copy.svg");
const ICON_RECALL_SVG: &str = include_str!("../../assets/zalo_ui/icons/recall.svg");
const ICON_CHECK_SVG: &str = include_str!("../../assets/zalo_ui/icons/check.svg");
const ICON_DUO_CHECK_SVG: &str = include_str!("../../assets/zalo_ui/icons/duo_check.svg");
const ICON_UNREAD_MARK_SVG: &str = include_str!("../../assets/zalo_ui/icons/unread_mark.svg");
const ICON_REACTION_TRIGGER_SVG: &str =
    include_str!("../../assets/zalo_ui/icons/reaction_trigger.svg");
const ICON_CLOUD_LINE_SVG: &str = include_str!("../../assets/zalo_ui/icons/cloud_line.svg");
const ICON_CLOUD_FILLED_SVG: &str = include_str!("../../assets/zalo_ui/icons/cloud_filled.svg");
const ICON_TAG_FILLED_SVG: &str = include_str!("../../assets/zalo_ui/icons/tag_filled.svg");
const ICON_TODO_LINE_SVG: &str = include_str!("../../assets/zalo_ui/icons/todo_line.svg");
const ICON_TODO_FILLED_SVG: &str = include_str!("../../assets/zalo_ui/icons/todo_filled.svg");
const ICON_ARROW_LEFT_SVG: &str = include_str!("../../assets/zalo_ui/icons/arrow_left.svg");
const ICON_ARROW_RIGHT_SVG: &str = include_str!("../../assets/zalo_ui/icons/arrow_right.svg");
const ICON_KEY_FILLED_SVG: &str = include_str!("../../assets/zalo_ui/icons/key_filled.svg");
const ICON_EYE_OFF_SVG: &str = include_str!("../../assets/zalo_ui/icons/eye_off.svg");
const ICON_EMOJI_SVG: &str = include_str!("../../assets/zalo_ui/icons/emoji.svg");
const ICON_MIC_FILLED_SVG: &str = include_str!("../../assets/zalo_ui/icons/mic_filled.svg");
const ICON_MIC_OFF_SVG: &str = include_str!("../../assets/zalo_ui/icons/mic_off.svg");
const ICON_PLAY_CIRCLE_SVG: &str = include_str!("../../assets/zalo_ui/icons/play_circle.svg");
const ICON_PAUSE_CIRCLE_SVG: &str = include_str!("../../assets/zalo_ui/icons/pause_circle.svg");
const ICON_STOP_CIRCLE_SVG: &str = include_str!("../../assets/zalo_ui/icons/stop_circle.svg");
const ICON_VOLUME_ON_SVG: &str = include_str!("../../assets/zalo_ui/icons/volume_on.svg");
const ICON_VOLUME_OFF_SVG: &str = include_str!("../../assets/zalo_ui/icons/volume_off.svg");
const ICON_ZOOM_IN_SVG: &str = include_str!("../../assets/zalo_ui/icons/zoom_in.svg");
const ICON_ZOOM_OUT_SVG: &str = include_str!("../../assets/zalo_ui/icons/zoom_out.svg");
const ICON_ZOOM_RESET_SVG: &str = include_str!("../../assets/zalo_ui/icons/zoom_reset.svg");
const ICON_ROTATE_RIGHT_SVG: &str = include_str!("../../assets/zalo_ui/icons/rotate_right.svg");
const ICON_CALL_ANSWER_SVG: &str = include_str!("../../assets/zalo_ui/icons/call_answer.svg");
const ICON_CALL_END_SVG: &str = include_str!("../../assets/zalo_ui/icons/call_end.svg");
const ICON_CAM_ON_SVG: &str = include_str!("../../assets/zalo_ui/icons/cam_on.svg");
const ICON_CAM_OFF_SVG: &str = include_str!("../../assets/zalo_ui/icons/cam_off.svg");
const ICON_STICKER_TOOL_SVG: &str = include_str!("../../assets/zalo_ui/icons/sticker.svg");
const ICON_NAMECARD_SVG: &str = include_str!("../../assets/zalo_ui/icons/namecard.svg");
const ICON_TEXT_FORMAT_SVG: &str = include_str!("../../assets/zalo_ui/icons/text_format.svg");
const ICON_QUICK_MSG_SVG: &str = include_str!("../../assets/zalo_ui/icons/quick_msg.svg");
const ICON_BANK_CARD_SVG: &str = include_str!("../../assets/zalo_ui/icons/bank_card.svg");
const ICON_POLL_SVG: &str = include_str!("../../assets/zalo_ui/icons/poll.svg");
const ICON_FMT_BOLD_SVG: &str = include_str!("../../assets/zalo_ui/icons/fmt_bold.svg");
const ICON_FMT_ITALIC_SVG: &str = include_str!("../../assets/zalo_ui/icons/fmt_italic.svg");
const ICON_FMT_UNDERLINE_SVG: &str = include_str!("../../assets/zalo_ui/icons/fmt_underline.svg");
const ICON_FMT_STRIKE_SVG: &str = include_str!("../../assets/zalo_ui/icons/fmt_strike.svg");
const ICON_FMT_BULLET_SVG: &str = include_str!("../../assets/zalo_ui/icons/fmt_bullet.svg");
const ICON_FMT_NUMBER_SVG: &str = include_str!("../../assets/zalo_ui/icons/fmt_number.svg");
const ICON_EMOJI_CAT_Z_SVG: &str = include_str!("../../assets/zalo_ui/icons/emoji_cat_0.svg");
const ICON_EMOJI_CAT_PEOPLE_SVG: &str = include_str!("../../assets/zalo_ui/icons/emoji_cat_1.svg");
const ICON_EMOJI_CAT_NATURE_SVG: &str = include_str!("../../assets/zalo_ui/icons/emoji_cat_2.svg");
const ICON_EMOJI_CAT_FOOD_SVG: &str = include_str!("../../assets/zalo_ui/icons/emoji_cat_3.svg");
const ICON_EMOJI_CAT_ACTIVITY_SVG: &str =
    include_str!("../../assets/zalo_ui/icons/emoji_cat_4.svg");
const ICON_EMOJI_CAT_TRAVEL_SVG: &str = include_str!("../../assets/zalo_ui/icons/emoji_cat_5.svg");
const ICON_EMOJI_CAT_OBJECTS_SVG: &str = include_str!("../../assets/zalo_ui/icons/emoji_cat_6.svg");
const ICON_EMOJI_CAT_SYMBOLS_SVG: &str = include_str!("../../assets/zalo_ui/icons/emoji_cat_7.svg");
const ICON_EMOJI_CAT_FLAGS_SVG: &str = include_str!("../../assets/zalo_ui/icons/emoji_cat_8.svg");

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum ZaloIcon {
    Quote,
    Forward,
    More,
    AddUser,
    Call,
    VideoCall,
    VideoMedia,
    Search,
    SidebarLine,
    SidebarFilled,
    User,
    Photo,
    Attach,
    Clock,
    ClockFilled,
    Send,
    NotifOn,
    NotifOff,
    Pin,
    Unpin,
    Group,
    Settings,
    Reminder,
    BoardNote,
    EditName,
    Link,
    Trash,
    ChevronDown,
    ChevronDownLine,
    ChevronRight,
    ChevronRightLine,
    ChevronUp,
    ChevronDoubleDown,
    NavSettingsLine,
    NavSettingsFilled,
    NavTodoLine,
    NotifOffFilled,
    MicLine,
    Download,
    FolderLine,
    CheckCircleLine,
    Close,
    TabChatLine,
    TabChatFilled,
    TabContactsLine,
    TabContactsFilled,
    Star,
    StarFilled,
    Sync,
    Lock,
    Security,
    Storage,
    Theme,
    Tools,
    Language,
    Help,
    Info,
    Logout,
    Copy,
    Recall,
    Check,
    DuoCheck,
    UnreadMark,
    ReactionTrigger,
    CloudLine,
    CloudFilled,
    TodoLine,
    TodoFilled,
    ArrowLeft,
    ArrowRight,
    KeyFilled,
    EyeOff,
    Emoji,
    MicFilled,
    MicOff,
    PlayCircle,
    PauseCircle,
    StopCircle,
    VolumeOn,
    VolumeOff,
    ZoomIn,
    ZoomOut,
    ZoomReset,
    RotateRight,
    CallAnswer,
    CallEnd,
    CamOn,
    CamOff,
    Sticker,
    Namecard,
    TextFormat,
    QuickMsg,
    BankCard,
    Poll,
    FmtBold,
    FmtItalic,
    FmtUnderline,
    FmtStrike,
    FmtBullet,
    FmtNumber,
    EmojiCatZ,
    EmojiCatPeople,
    EmojiCatNature,
    EmojiCatFood,
    EmojiCatActivity,
    EmojiCatTravel,
    EmojiCatObjects,
    EmojiCatSymbols,
    EmojiCatFlags,
    TagFilled,
}

impl ZaloIcon {
    fn template(self) -> &'static str {
        match self {
            Self::Quote => ICON_QUOTE_SVG,
            Self::Forward => ICON_FORWARD_SVG,
            Self::More => ICON_MORE_SVG,
            Self::AddUser => ICON_ADD_USER_SVG,
            Self::Call => ICON_CALL_SVG,
            Self::VideoCall => ICON_VIDEO_CALL_SVG,
            Self::VideoMedia => ICON_VIDEO_MEDIA_SVG,
            Self::Search => ICON_SEARCH_SVG,
            Self::SidebarLine => ICON_SIDEBAR_LINE_SVG,
            Self::SidebarFilled => ICON_SIDEBAR_FILLED_SVG,
            Self::User => ICON_USER_SVG,
            Self::Photo => ICON_PHOTO_SVG,
            Self::Attach => ICON_ATTACH_SVG,
            Self::Clock => ICON_CLOCK_SVG,
            Self::ClockFilled => ICON_CLOCK_FILLED_SVG,
            Self::Send => ICON_SEND_SVG,
            Self::NotifOn => ICON_NOTIF_ON_SVG,
            Self::NotifOff => ICON_NOTIF_OFF_SVG,
            Self::Pin => ICON_PIN_SVG,
            Self::Unpin => ICON_UNPIN_SVG,
            Self::Group => ICON_GROUP_SVG,
            Self::Settings => ICON_SETTINGS_SVG,
            Self::Reminder => ICON_REMINDER_SVG,
            Self::BoardNote => ICON_BOARD_NOTE_SVG,
            Self::EditName => ICON_EDIT_NAME_SVG,
            Self::Link => ICON_LINK_SVG,
            Self::Trash => ICON_TRASH_SVG,
            Self::ChevronDown => ICON_CHEVRON_DOWN_SVG,
            Self::ChevronDownLine => ICON_CHEVRON_DOWN_LINE_SVG,
            Self::ChevronRight => ICON_CHEVRON_RIGHT_SVG,
            Self::ChevronRightLine => ICON_CHEVRON_RIGHT_LINE_SVG,
            Self::ChevronUp => ICON_CHEVRON_UP_SVG,
            Self::ChevronDoubleDown => ICON_CHEVRON_DOUBLE_DOWN_SVG,
            Self::NavSettingsLine => ICON_NAV_SETTINGS_LINE_SVG,
            Self::NavSettingsFilled => ICON_NAV_SETTINGS_FILLED_SVG,
            Self::NavTodoLine => ICON_NAV_TODO_LINE_SVG,
            Self::NotifOffFilled => ICON_NOTIF_OFF_FILLED_SVG,
            Self::MicLine => ICON_MIC_LINE_SVG,
            Self::Download => ICON_DOWNLOAD_SVG,
            Self::FolderLine => ICON_FOLDER_LINE_SVG,
            Self::CheckCircleLine => ICON_CHECK_CIRCLE_LINE_SVG,
            Self::Close => ICON_CLOSE_SVG,
            Self::TabChatLine => ICON_TAB_CHAT_LINE_SVG,
            Self::TabChatFilled => ICON_TAB_CHAT_FILLED_SVG,
            Self::TabContactsLine => ICON_TAB_CONTACTS_LINE_SVG,
            Self::TabContactsFilled => ICON_TAB_CONTACTS_FILLED_SVG,
            Self::Star => ICON_STAR_SVG,
            Self::StarFilled => ICON_STAR_FILLED_SVG,
            Self::Sync => ICON_SYNC_SVG,
            Self::Lock => ICON_LOCK_SVG,
            Self::Security => ICON_SECURITY_SVG,
            Self::Storage => ICON_STORAGE_SVG,
            Self::Theme => ICON_THEME_SVG,
            Self::Tools => ICON_TOOLS_SVG,
            Self::Language => ICON_LANGUAGE_SVG,
            Self::Help => ICON_HELP_SVG,
            Self::Info => ICON_INFO_SVG,
            Self::Logout => ICON_LOGOUT_SVG,
            Self::Copy => ICON_COPY_SVG,
            Self::Recall => ICON_RECALL_SVG,
            Self::Check => ICON_CHECK_SVG,
            Self::DuoCheck => ICON_DUO_CHECK_SVG,
            Self::UnreadMark => ICON_UNREAD_MARK_SVG,
            Self::ReactionTrigger => ICON_REACTION_TRIGGER_SVG,
            Self::CloudLine => ICON_CLOUD_LINE_SVG,
            Self::CloudFilled => ICON_CLOUD_FILLED_SVG,
            Self::TagFilled => ICON_TAG_FILLED_SVG,
            Self::TodoLine => ICON_TODO_LINE_SVG,
            Self::TodoFilled => ICON_TODO_FILLED_SVG,
            Self::ArrowLeft => ICON_ARROW_LEFT_SVG,
            Self::ArrowRight => ICON_ARROW_RIGHT_SVG,
            Self::KeyFilled => ICON_KEY_FILLED_SVG,
            Self::EyeOff => ICON_EYE_OFF_SVG,
            Self::Emoji => ICON_EMOJI_SVG,
            Self::MicFilled => ICON_MIC_FILLED_SVG,
            Self::MicOff => ICON_MIC_OFF_SVG,
            Self::PlayCircle => ICON_PLAY_CIRCLE_SVG,
            Self::PauseCircle => ICON_PAUSE_CIRCLE_SVG,
            Self::StopCircle => ICON_STOP_CIRCLE_SVG,
            Self::VolumeOn => ICON_VOLUME_ON_SVG,
            Self::VolumeOff => ICON_VOLUME_OFF_SVG,
            Self::ZoomIn => ICON_ZOOM_IN_SVG,
            Self::ZoomOut => ICON_ZOOM_OUT_SVG,
            Self::ZoomReset => ICON_ZOOM_RESET_SVG,
            Self::RotateRight => ICON_ROTATE_RIGHT_SVG,
            Self::CallAnswer => ICON_CALL_ANSWER_SVG,
            Self::CallEnd => ICON_CALL_END_SVG,
            Self::CamOn => ICON_CAM_ON_SVG,
            Self::CamOff => ICON_CAM_OFF_SVG,
            Self::Sticker => ICON_STICKER_TOOL_SVG,
            Self::Namecard => ICON_NAMECARD_SVG,
            Self::TextFormat => ICON_TEXT_FORMAT_SVG,
            Self::QuickMsg => ICON_QUICK_MSG_SVG,
            Self::BankCard => ICON_BANK_CARD_SVG,
            Self::Poll => ICON_POLL_SVG,
            Self::FmtBold => ICON_FMT_BOLD_SVG,
            Self::FmtItalic => ICON_FMT_ITALIC_SVG,
            Self::FmtUnderline => ICON_FMT_UNDERLINE_SVG,
            Self::FmtStrike => ICON_FMT_STRIKE_SVG,
            Self::FmtBullet => ICON_FMT_BULLET_SVG,
            Self::FmtNumber => ICON_FMT_NUMBER_SVG,
            Self::EmojiCatZ => ICON_EMOJI_CAT_Z_SVG,
            Self::EmojiCatPeople => ICON_EMOJI_CAT_PEOPLE_SVG,
            Self::EmojiCatNature => ICON_EMOJI_CAT_NATURE_SVG,
            Self::EmojiCatFood => ICON_EMOJI_CAT_FOOD_SVG,
            Self::EmojiCatActivity => ICON_EMOJI_CAT_ACTIVITY_SVG,
            Self::EmojiCatTravel => ICON_EMOJI_CAT_TRAVEL_SVG,
            Self::EmojiCatObjects => ICON_EMOJI_CAT_OBJECTS_SVG,
            Self::EmojiCatSymbols => ICON_EMOJI_CAT_SYMBOLS_SVG,
            Self::EmojiCatFlags => ICON_EMOJI_CAT_FLAGS_SVG,
        }
    }
}

thread_local! {
    static TINTED_SVG_CACHE: RefCell<HashMap<(ZaloIcon, u8, u8, u8), EncodedImage>> =
        RefCell::new(HashMap::new());
    static THEMED_STATIC_SVG_CACHE: RefCell<HashMap<(usize, u8, u8, u8), EncodedImage>> =
        RefCell::new(HashMap::new());
}

fn themed_dark_navy_svg(bytes: &'static [u8], palette: &Palette, size: f64) -> View {
    let encoded = if palette.is_dark {
        let fg = palette.text_primary;
        let key = (bytes.as_ptr() as usize, fg.r, fg.g, fg.b);
        THEMED_STATIC_SVG_CACHE.with(|cache| {
            let mut map = cache.borrow_mut();
            if let Some(existing) = map.get(&key) {
                return existing.clone();
            }
            let hex = format!("#{:02x}{:02x}{:02x}", fg.r, fg.g, fg.b);
            let svg = String::from_utf8_lossy(bytes)
                .replace("#081B3A", &hex)
                .replace("#081C36", &hex)
                .replace("#0F172A", &hex);
            let img = EncodedImage::new(svg.into_bytes());
            map.insert(key, img.clone());
            img
        })
    } else {
        EncodedImage::from_static(bytes)
    };
    Image::new()
        .source_svg(encoded)
        .width(size)
        .height(size)
        .stretch(Stretch::Uniform)
        .is_hit_test_visible(false)
        .into()
}

fn cached_tinted_svg(icon: ZaloIcon, color: Color) -> EncodedImage {
    let key = (icon, color.r, color.g, color.b);
    TINTED_SVG_CACHE.with(|cache| {
        let mut map = cache.borrow_mut();
        if let Some(existing) = map.get(&key) {
            return existing.clone();
        }
        let hex = format!("#{:02x}{:02x}{:02x}", color.r, color.g, color.b);
        let svg = icon.template().replace("currentColor", &hex);
        let encoded = EncodedImage::new(svg.into_bytes());
        map.insert(key, encoded.clone());
        encoded
    })
}

pub(super) fn zalo_icon(icon: ZaloIcon, color: Color, size: f64) -> View {
    Image::new()
        .source_svg(cached_tinted_svg(icon, color))
        .width(size)
        .height(size)
        .stretch(Stretch::Uniform)
        .is_hit_test_visible(false)
        .into()
}

pub(super) fn label_tag_icon(color: Color, size: f64) -> View {
    zalo_icon(ZaloIcon::TagFilled, color, size)
}

#[derive(Clone, Copy)]
pub(super) enum SyncIcon {
    Wait,
    Success,
    Error,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::winui) enum PreviewIconKind {
    Plain,
    Image,
    Sticker,
    Video,
    Voice,
    File,
    Link,
    CallIncomingAudio,
    CallOutgoingAudio,
    CallMissedAudio,
    CallIncomingVideo,
    CallOutgoingVideo,
    CallMissedVideo,
}

fn svg_view(bytes: &'static [u8], size: f64) -> View {
    Image::new()
        .source_svg(EncodedImage::from_static(bytes))
        .width(size)
        .height(size)
        .stretch(Stretch::Uniform)
        .is_hit_test_visible(false)
        .into()
}

fn png_view(bytes: &'static [u8], size: f64) -> View {
    Image::new()
        .source_data(EncodedImage::from_static(bytes))
        .width(size)
        .height(size)
        .stretch(Stretch::Uniform)
        .is_hit_test_visible(false)
        .into()
}

pub(super) fn cloud_avatar(size: f64, palette: &Palette) -> Border {
    let icon_size = (size * 0.56).clamp(16.0, 32.0);
    let bg = if palette.is_dark {
        Color::rgb(26, 48, 76)
    } else {
        Color::rgb(224, 240, 255)
    };
    Border::new()
        .width(size)
        .height(size)
        .corner_radius(size / 2.0)
        .background(Brush::Solid(bg))
        .content(
            Image::new()
                .source_svg(EncodedImage::from_static(CLOUD_Z_SVG))
                .width(icon_size)
                .height(icon_size)
                .stretch(Stretch::Uniform)
                .horizontal_alignment(HorizontalAlignment::Center)
                .vertical_alignment(VerticalAlignment::Center)
                .is_hit_test_visible(false),
        )
}

pub(super) fn zalo_system_avatar(size: f64) -> Border {
    Border::new()
        .width(size)
        .height(size)
        .content(
            Image::new()
                .source_data(EncodedImage::from_static(ZALO_SYSTEM_AVATAR_PNG))
                .width(size)
                .height(size)
                .stretch(Stretch::Uniform)
                .horizontal_alignment(HorizontalAlignment::Center)
                .vertical_alignment(VerticalAlignment::Center)
                .is_hit_test_visible(false),
        )
}

pub(super) fn group_default_avatar(size: f64) -> Border {
    Border::new()
        .width(size)
        .height(size)
        .content(
            Image::new()
                .source_data(EncodedImage::from_static(AVATAR_GROUP_PNG))
                .width(size)
                .height(size)
                .stretch(Stretch::Uniform)
                .horizontal_alignment(HorizontalAlignment::Center)
                .vertical_alignment(VerticalAlignment::Center)
                .is_hit_test_visible(false),
        )
}

pub(super) fn call_icon(is_video: bool, is_incoming: bool, is_missed: bool, size: f64) -> View {
    let bytes = match (is_video, is_incoming, is_missed) {
        (false, true, false) => CALL_IN_AUDIO_SVG,
        (false, true, true) => CALL_IN_MISSED_AUDIO_SVG,
        (false, false, false) => CALL_OUT_AUDIO_SVG,
        (false, false, true) => CALL_OUT_MISSED_AUDIO_SVG,
        (true, true, false) => CALL_IN_VIDEO_SVG,
        (true, true, true) => CALL_IN_MISSED_VIDEO_SVG,
        (true, false, false) => CALL_OUT_VIDEO_SVG,
        (true, false, true) => CALL_OUT_MISSED_VIDEO_SVG,
    };
    svg_view(bytes, size)
}

pub(super) fn file_badge_icon(kind_id: &str, ext: &str, size: f64) -> View {
    let bytes = match kind_id {
        "pdf" => Some(FILE_PDF_SVG),
        "word" => Some(FILE_WORD_SVG),
        "excel" => Some(FILE_EXCEL_SVG),
        "ppt" => Some(FILE_PPT_SVG),
        "zip" => Some(FILE_ZIP_SVG),
        "video" => Some(FILE_VIDEO_SVG),
        "audio" => Some(FILE_AUDIO_SVG),
        "txt" => Some(FILE_TXT_SVG),
        "voice" => Some(ICON_VOICE_SVG),
        "code" => Some(FILE_CODE_SVG),
        "dmg" => Some(FILE_DMG_SVG),
        "image" => Some(FILE_IMAGE_SVG),
        "ai" => Some(FILE_AI_SVG),
        "psd" => Some(FILE_PSD_SVG),
        "sketch" => Some(FILE_SKETCH_SVG),
        "xml" => Some(FILE_XML_SVG),
        "system" => Some(FILE_SYSTEM_SVG),
        _ => None,
    };
    if let Some(svg) = bytes {
        return svg_view(svg, size);
    }
    let ext_clean = ext.trim().trim_start_matches('.').to_ascii_uppercase();
    let show_ext = !ext_clean.is_empty()
        && ext_clean.len() <= 4
        && ext_clean.bytes().all(|b| b.is_ascii_alphanumeric());
    if !show_ext {
        return svg_view(FILE_GENERIC_SVG, size);
    }
    Grid::new()
        .width(size)
        .height(size)
        .children((
            svg_view(FILE_GENERIC_SVG, size),
            TextBlock::new()
                .text(ext_clean)
                .font_size((size * 0.27).clamp(9.0, 13.0))
                .font_weight(FontWeight::BOLD)
                .foreground(Brush::Solid(Color::rgb(255, 255, 255)))
                .horizontal_alignment(HorizontalAlignment::Center)
                .vertical_alignment(VerticalAlignment::Center)
                .text_alignment(TextAlignment::Center)
                .margin(Thickness::new(0.0, 3.0, 0.0, 0.0))
                .is_hit_test_visible(false),
        ))
        .into()
}

pub(super) fn sidebar_preview_icon(kind: PreviewIconKind, color: Color, size: f64) -> Option<View> {
    Some(match kind {
        PreviewIconKind::Plain => return None,
        PreviewIconKind::Image => zalo_icon(ZaloIcon::Photo, color, size),
        PreviewIconKind::Sticker => zalo_icon(ZaloIcon::Sticker, color, size),
        PreviewIconKind::Video => zalo_icon(ZaloIcon::VideoMedia, color, size),
        PreviewIconKind::Voice => zalo_icon(ZaloIcon::MicLine, color, size),
        PreviewIconKind::File => zalo_icon(ZaloIcon::Attach, color, size),
        PreviewIconKind::Link => zalo_icon(ZaloIcon::Link, color, size),
        PreviewIconKind::CallIncomingAudio => call_icon(false, true, false, size),
        PreviewIconKind::CallOutgoingAudio => call_icon(false, false, false, size),
        PreviewIconKind::CallMissedAudio => call_icon(false, true, true, size),
        PreviewIconKind::CallIncomingVideo => call_icon(true, true, false, size),
        PreviewIconKind::CallOutgoingVideo => call_icon(true, false, false, size),
        PreviewIconKind::CallMissedVideo => call_icon(true, true, true, size),
    })
}

pub(super) fn on_cloud_icon(size: f64) -> View {
    svg_view(ON_CLOUD_SVG, size)
}

pub(super) fn muted_icon(color: Color, size: f64) -> View {
    zalo_icon(ZaloIcon::NotifOffFilled, color, size)
}

pub(super) fn folder_icon(size: f64) -> View {
    svg_view(ICON_FOLDER_SVG, size)
}

pub(super) fn mention_all_icon(size: f64) -> View {
    png_view(ICON_MENTION_ALL_PNG, size)
}

pub(super) fn network_warning_icon(size: f64) -> View {
    svg_view(NO_NETWORK_SVG, size)
}

pub(super) fn image_error_icon(size: f64) -> View {
    png_view(IMG_ERROR_PNG, size)
}

pub(super) fn play_video_icon(size: f64) -> View {
    svg_view(PLAY_VIDEO_SVG, size)
}

pub(super) fn location_map_preview(width: f64, height: f64) -> View {
    Image::new()
        .source_data(EncodedImage::from_static(CHAT_MAP_PNG))
        .width(width)
        .height(height)
        .stretch(Stretch::UniformToFill)
        .is_hit_test_visible(false)
        .into()
}

pub(super) fn pin_icon(size: f64) -> View {
    png_view(MESSAGE_PIN_PNG, size)
}

pub(super) fn verified_badge(size: f64) -> View {
    svg_view(VERIFIED_SVG, size)
}

pub(super) fn reaction_emoji_by_key(key: &str, size: f64) -> Option<View> {
    let bytes: &'static [u8] = match key {
        "like" => REACT_LIKE_SVG,
        "heart" => REACT_HEART_SVG,
        "smile" => REACT_SMILE_SVG,
        "surprised" => REACT_SURPRISED_SVG,
        "cry" => REACT_CRY_SVG,
        "rage" => REACT_RAGE_SVG,
        _ => return None,
    };
    Some(svg_view(bytes, size))
}

pub(super) fn reaction_emoji_view(emoji: &str, size: f64) -> View {
    let trimmed = emoji.trim();
    let key = crate::gui::emoji_to_tex_key(trimmed);
    if let Some(view) = reaction_emoji_by_key(key, size) {
        view
    } else if let Some(view) = zalo_emoji_by_key(trimmed, size) {
        view
    } else {
        TextBlock::new()
            .text(if trimmed.is_empty() { "•" } else { trimmed })
            .font_size((size - 2.0).clamp(10.0, 20.0))
            .vertical_alignment(VerticalAlignment::Center)
            .into()
    }
}

pub(super) fn quick_like_emoji(size: f64) -> View {
    svg_view(REACT_LIKE_SVG, size)
}

pub(super) fn reaction_trigger_thumb(size: f64) -> View {
    png_view(REACT_TRIGGER_THUMB_PNG, size)
}

pub(super) fn sync_status_icon(kind: SyncIcon, palette: &Palette, size: f64) -> View {
    let bytes = match kind {
        SyncIcon::Wait => SYNC_WAIT_SVG,
        SyncIcon::Success => SYNC_SUCCESS_SVG,
        SyncIcon::Error => SYNC_ERROR_SVG,
    };
    themed_dark_navy_svg(bytes, palette, size)
}

pub(super) fn zalo_wordmark(width: f64, height: f64) -> View {
    Image::new()
        .source_svg(EncodedImage::from_static(ZASLOP_WORDMARK_SVG))
        .width(width)
        .height(height)
        .stretch(Stretch::Uniform)
        .is_hit_test_visible(false)
        .into()
}

pub(super) fn zalo_logo_mark(size: f64) -> View {
    Image::new()
        .source_data(EncodedImage::from_static(ZASLOP_LOGO_MARK_PNG))
        .width(size)
        .height(size)
        .stretch(Stretch::Uniform)
        .is_hit_test_visible(false)
        .into()
}

pub(super) fn zalo_emoji_static(bytes: &'static [u8], size: f64) -> View {
    png_view(bytes, size)
}

pub(super) fn zalo_emoji_by_key(key: &str, size: f64) -> Option<View> {
    crate::gui::color_emoji::zalo_emoji_png(key).map(|bytes| png_view(bytes, size))
}

pub(super) fn welcome_illustration(dark: bool) -> View {
    let bytes = if dark {
        WELCOME_DARK_PNG
    } else {
        WELCOME_LIGHT_JPG
    };
    Border::new()
        .corner_radius(10.0)
        .max_width(380.0)
        .max_height(240.0)
        .horizontal_alignment(HorizontalAlignment::Center)
        .content(
            Image::new()
                .source_data(EncodedImage::from_static(bytes))
                .max_width(380.0)
                .max_height(240.0)
                .stretch(Stretch::Uniform)
                .is_hit_test_visible(false),
        )
        .into()
}

pub(super) fn conversation_empty_illustration(size: f64) -> View {
    png_view(CONVERSATION_EMPTY_PNG, size)
}

pub(super) fn search_keyword_empty_illustration(size: f64) -> View {
    png_view(SEARCH_EMPTY_KEYWORD_PNG, size)
}

pub(super) fn empty_media_icon(size: f64) -> View {
    svg_view(EMPTY_IMAGES_SVG, size)
}

pub(super) fn empty_files_icon(size: f64) -> View {
    svg_view(EMPTY_FILES_SVG, size)
}

pub(super) fn empty_links_icon(size: f64) -> View {
    svg_view(EMPTY_LINKS_SVG, size)
}

pub(super) fn check_rounded_icon(size: f64) -> View {
    svg_view(CHECK_ROUNDED_SVG, size)
}

pub(super) fn contacts_empty_illustration(size: f64) -> View {
    png_view(CONTACTS_EMPTY_PNG, size)
}

pub(super) fn saved_empty_illustration(size: f64) -> View {
    png_view(SAVED_EMPTY_PNG, size)
}

pub(super) fn schedule_empty_illustration(size: f64) -> View {
    png_view(SCHEDULE_EMPTY_PNG, size)
}

pub(super) fn timeline_empty_illustration(size: f64) -> View {
    svg_view(TIMELINE_EMPTY_SVG, size)
}

pub(super) fn lock_shield_illustration(size: f64) -> View {
    svg_view(LOCK_SHIELD_SVG, size)
}

pub(super) fn storage_cloud_icon(palette: &Palette, size: f64) -> View {
    themed_dark_navy_svg(STORAGE_CLOUD_SVG, palette, size)
}

pub(super) fn user_switch_illustration(palette: &Palette, size: f64) -> View {
    themed_dark_navy_svg(USER_SWITCH_SVG, palette, size)
}
