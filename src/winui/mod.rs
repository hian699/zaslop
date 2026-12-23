//! WinUI 3 desktop frontend built with `windows-reactor` (Microsoft `windows-rs`).

mod app;
#[doc(hidden)]
pub mod chat_tools;
mod util;

use crate::session::Session;

/// Complex messages use a cheaper view to stay below the XAML declaration limit.
pub(crate) const MAX_FORMATTED_MESSAGE_BYTES: usize = 16 * 1024;

fn fits_mention_layout(runs: &[crate::gui::messages::InlineMdRun]) -> bool {
    use crate::gui::messages::InlineMdRun;

    const MAX_MENTION_LAYOUT_NODES: usize = 48;
    let mut nodes = 3; // Host, stack and first line.
    for run in runs {
        let text = match run {
            InlineMdRun::Plain(text)
            | InlineMdRun::Bold(text)
            | InlineMdRun::Italic(text)
            | InlineMdRun::Underline(text)
            | InlineMdRun::Strike(text)
            | InlineMdRun::Code(text)
            | InlineMdRun::Mention(text)
            | InlineMdRun::Link { label: text, .. } => text,
        };
        for (index, segment) in text.split('\n').enumerate() {
            nodes += usize::from(index != 0) + usize::from(!segment.is_empty());
            if nodes > MAX_MENTION_LAYOUT_NODES {
                return false;
            }
        }
    }
    true
}

pub(crate) struct WinUiBootstrap {
    pub(crate) session: Session,
    pub(crate) dev_mode: bool,
}

static BOOTSTRAP: std::sync::OnceLock<std::sync::Mutex<Option<WinUiBootstrap>>> =
    std::sync::OnceLock::new();

fn take_bootstrap() -> Option<WinUiBootstrap> {
    let slot = BOOTSTRAP.get()?;
    let mut guard = slot.lock().ok()?;
    guard.take()
}

#[doc(hidden)]
pub fn remember_login_at_startup() -> bool {
    std::fs::read_to_string("app_settings.json")
        .ok()
        .and_then(|json| serde_json::from_str::<crate::gui::AppSettings>(&json).ok())
        .is_none_or(|settings| settings.remember_login)
}

/// Whether a `LoginSuccess` event only repeats the already-active account.
///
/// Background profile refreshes re-emit `LoginSuccess` for the signed-in UIN.
/// Treating that as a new sign-in would clear the workspace and request
/// `RefreshThreads` again, creating an endless reset/refresh loop.
#[doc(hidden)]
pub fn is_login_refresh(is_logged_in: bool, current_uin: &str, incoming_uin: &str) -> bool {
    is_logged_in && !incoming_uin.is_empty() && current_uin == incoming_uin
}

/// Active time-dependent UI requirements used to schedule an on-demand timer.
#[doc(hidden)]
#[derive(Clone, Copy, Debug, Default)]
pub struct TimerNeeds {
    pub shell_unrequested: bool,
    pub pending_post_render: bool,
    pub voice_active: bool,
    pub voice_recording: bool,
    pub call_active: bool,
    pub sync_active: bool,
    pub quit_deadline: Option<std::time::Instant>,
    pub next_typing_expiry: Option<std::time::Instant>,
    pub qr_countdown_active: bool,
    pub qr_expires_at: Option<std::time::Instant>,
    pub banner_expires_at: Option<std::time::Instant>,
    pub highlight_expires_at: Option<std::time::Instant>,
    pub next_toast_deadline: Option<std::time::Instant>,
    pub idle_lock_remaining: Option<std::time::Duration>,
    pub message_entrance_delay: Option<std::time::Duration>,
    pub info_sidebar_delay: Option<std::time::Duration>,
}

/// Returns the earliest required timer delay, or `None` when the UI can stay idle.
#[doc(hidden)]
pub fn next_timer_delay(now: std::time::Instant, needs: TimerNeeds) -> Option<std::time::Duration> {
    use std::time::Duration;

    let mut next: Option<Duration> = None;
    let mut consider = |candidate: Duration| {
        next = Some(next.map_or(candidate, |current| current.min(candidate)));
    };
    if needs.shell_unrequested {
        consider(Duration::from_millis(50));
    }
    if needs.pending_post_render {
        consider(Duration::from_millis(32));
    }
    if let Some(deadline) = needs.quit_deadline {
        consider(
            deadline
                .saturating_duration_since(now)
                .max(Duration::from_millis(16)),
        );
    }
    if needs.voice_active {
        consider(Duration::from_millis(400));
    }
    if needs.voice_recording {
        consider(Duration::from_millis(100));
    }
    if needs.call_active {
        consider(Duration::from_secs(1));
    }
    if needs.sync_active {
        consider(Duration::from_millis(500));
    }
    if let Some(expiry) = needs.next_typing_expiry {
        consider(
            expiry
                .saturating_duration_since(now)
                .max(Duration::from_millis(50)),
        );
    }
    if let Some(expiry) = needs.banner_expires_at {
        consider(
            expiry
                .saturating_duration_since(now)
                .max(Duration::from_millis(50)),
        );
    }
    if let Some(expiry) = needs.highlight_expires_at {
        consider(
            expiry
                .saturating_duration_since(now)
                .max(Duration::from_millis(50)),
        );
    }
    if let Some(deadline) = needs.next_toast_deadline {
        consider(
            deadline
                .saturating_duration_since(now)
                .max(Duration::from_millis(50)),
        );
    }
    if needs.qr_countdown_active {
        let delay = needs.qr_expires_at.map_or(Duration::from_secs(1), |exp| {
            exp.saturating_duration_since(now)
                .min(Duration::from_secs(1))
                .max(Duration::from_millis(50))
        });
        consider(delay);
    }
    if let Some(remaining) = needs.idle_lock_remaining {
        consider(remaining.max(Duration::from_millis(250)));
    }
    if let Some(delay) = needs.message_entrance_delay {
        consider(delay.max(Duration::from_millis(16)));
    }
    if let Some(delay) = needs.info_sidebar_delay {
        consider(delay.max(Duration::from_millis(16)));
    }
    next
}

/// Active `@mention` query at the end of a composer string, returning `(byte_pos, query)`.
#[doc(hidden)]
pub fn active_mention_query(text: &str) -> Option<(usize, &str)> {
    let at_pos = text.rfind('@')?;
    if !text[..at_pos]
        .chars()
        .next_back()
        .is_none_or(char::is_whitespace)
    {
        return None;
    }
    let after = &text[at_pos + 1..];
    if after.contains('\n')
        || after.contains('\r')
        || after.chars().count() > 32
        || after.ends_with(char::is_whitespace)
        || after.matches(' ').count() > 3
    {
        return None;
    }
    Some((at_pos, after))
}

const TRANSCRIPT_WHEEL_TARGET_TIMEOUT: std::time::Duration = std::time::Duration::from_millis(450);

/// Exposes custom palette RGB tuples for offline regression testing.
#[doc(hidden)]
pub fn palette_custom_colors_for_test(
    dark: bool,
    primary: Option<&str>,
    accent: Option<&str>,
    bubble_out: Option<&str>,
    bubble_in: Option<&str>,
) -> ((u8, u8, u8), (u8, u8, u8), (u8, u8, u8), (u8, u8, u8)) {
    let mut settings = crate::gui::AppSettings::default();
    settings.custom_primary_color = primary.map(str::to_owned);
    settings.custom_accent_color = accent.map(str::to_owned);
    settings.custom_bubble_out_bg = bubble_out.map(str::to_owned);
    settings.custom_bubble_in_bg = bubble_in.map(str::to_owned);
    let p = util::Palette::for_mode_with_settings(dark, &settings);
    (
        (p.accent.r, p.accent.g, p.accent.b),
        (p.link.r, p.link.g, p.link.b),
        (p.bubble_out.r, p.bubble_out.g, p.bubble_out.b),
        (p.bubble_in.r, p.bubble_in.g, p.bubble_in.b),
    )
}

/// Exposes default settings values for offline regression testing.
#[doc(hidden)]
pub fn default_settings_snapshot_for_test() -> (f32, bool, crate::gui::TrayBubbleMode) {
    let settings = crate::gui::AppSettings::default();
    (
        settings.scroll_speed,
        settings.has_hidden_chat_pin(),
        settings.tray_bubble_mode,
    )
}

/// Computes the vertical scroll offset and whether to animate for a wheel notch.
#[doc(hidden)]
pub fn compute_wheel_scroll_target(
    viewport_height: f64,
    extent_height: f64,
    vertical_offset: f64,
    delta: i16,
    wheel_lines: u32,
    pending_target: Option<(f64, std::time::Instant)>,
    now: std::time::Instant,
) -> Option<(f64, bool)> {
    compute_wheel_scroll_target_with_speed(
        viewport_height,
        extent_height,
        vertical_offset,
        delta,
        wheel_lines,
        pending_target,
        now,
        1.0,
    )
}

/// Same as [`compute_wheel_scroll_target`] with a user-configurable scroll speed multiplier.
#[doc(hidden)]
pub fn compute_wheel_scroll_target_with_speed(
    viewport_height: f64,
    extent_height: f64,
    vertical_offset: f64,
    delta: i16,
    wheel_lines: u32,
    pending_target: Option<(f64, std::time::Instant)>,
    now: std::time::Instant,
    scroll_speed: f32,
) -> Option<(f64, bool)> {
    let max_offset = (extent_height - viewport_height).max(0.0);
    if max_offset <= 0.5 || delta == 0 || wheel_lines == 0 {
        return None;
    }
    let speed = if scroll_speed.is_finite() && scroll_speed > 0.0 {
        f64::from(scroll_speed.clamp(0.5, 4.0))
    } else {
        1.0
    };
    let page_step = (viewport_height * 0.85).max(120.0);
    let px_per_notch = if wheel_lines == u32::MAX {
        page_step
    } else {
        (f64::from(wheel_lines) * 160.0 * speed).min(page_step)
    };
    let base_y = match pending_target {
        Some((y, at)) if now.saturating_duration_since(at) <= TRANSCRIPT_WHEEL_TARGET_TIMEOUT => {
            y.clamp(0.0, max_offset)
        }
        _ => vertical_offset,
    };
    let next_y = (base_y - (f64::from(delta) / 120.0) * px_per_notch).clamp(0.0, max_offset);
    Some((next_y, false))
}

/// Parses pixel dimensions from a PNG byte slice's `IHDR` chunk.
#[doc(hidden)]
pub fn png_dimensions(bytes: &[u8]) -> Option<(u32, u32)> {
    const PNG_SIG: &[u8; 8] = b"\x89PNG\r\n\x1a\n";
    if bytes.len() < 24 || &bytes[..8] != PNG_SIG || &bytes[12..16] != b"IHDR" {
        return None;
    }
    let w = u32::from_be_bytes([bytes[16], bytes[17], bytes[18], bytes[19]]);
    let h = u32::from_be_bytes([bytes[20], bytes[21], bytes[22], bytes[23]]);
    if w == 0 || h == 0 {
        return None;
    }
    Some((w, h))
}

/// Computes the display size for the WinUI photo lightbox without upscaling at 100% zoom.
#[doc(hidden)]
pub fn compute_photo_lightbox_size(
    img_size: Option<(u32, u32)>,
    viewport_w: f64,
    viewport_h: f64,
    zoom_percent: f64,
) -> (f64, f64) {
    let vw = viewport_w.max(240.0);
    let vh = viewport_h.max(180.0);
    let scale = (zoom_percent / 100.0).clamp(1.0, 3.0);
    match img_size {
        Some((w, h)) if w > 0 && h > 0 => {
            let fw = f64::from(w);
            let fh = f64::from(h);
            let fit = (vw / fw).min(vh / fh).min(1.0);
            (fw * fit * scale, fh * fit * scale)
        }
        _ => (vw * scale, vh * scale),
    }
}

pub const INFO_QUICK_ACTION_ICON_SIZE: f64 = 40.0;
pub const INFO_QUICK_ACTION_CAPTION_HEIGHT: f64 = 34.0;
pub const INFO_QUICK_ACTION_ROW_SPACING: f64 = 6.0;
pub const INFO_QUICK_ACTION_PADDING_Y: f64 = 6.0;
pub const INFO_QUICK_ACTION_TILE_HEIGHT: f64 = INFO_QUICK_ACTION_PADDING_Y * 2.0
    + INFO_QUICK_ACTION_ICON_SIZE
    + INFO_QUICK_ACTION_ROW_SPACING
    + INFO_QUICK_ACTION_CAPTION_HEIGHT;

pub const MEDIA_VIEWER_MIN_ZOOM: f64 = 25.0;
pub const MEDIA_VIEWER_MAX_ZOOM: f64 = 500.0;
pub const MEDIA_VIEWER_MAX_LAYOUT_DIM: f64 = 2048.0;

/// Computes the stable layout size used for GPU-scaled media viewer rendering.
#[doc(hidden)]
pub fn compute_media_viewer_layout_size(
    natural: Option<(u32, u32)>,
    quarter_turns: u8,
    canvas_w: f64,
    canvas_h: f64,
) -> (f64, f64) {
    match natural {
        Some((w, h)) if w > 0 && h > 0 => {
            let (rw, rh) = if quarter_turns % 2 == 1 {
                (h, w)
            } else {
                (w, h)
            };
            let fw = f64::from(rw);
            let fh = f64::from(rh);
            let cap = (MEDIA_VIEWER_MAX_LAYOUT_DIM / fw)
                .min(MEDIA_VIEWER_MAX_LAYOUT_DIM / fh)
                .min(1.0);
            ((fw * cap).round().max(1.0), (fh * cap).round().max(1.0))
        }
        _ => ((canvas_w - 32.0).max(160.0), (canvas_h - 32.0).max(120.0)),
    }
}

/// Updates the media viewer zoom percentage for a wheel delta notch.
#[doc(hidden)]
pub fn compute_media_viewer_wheel_zoom(current_zoom: f64, wheel_delta: i16) -> f64 {
    let current = if current_zoom.is_finite() {
        current_zoom.clamp(MEDIA_VIEWER_MIN_ZOOM, MEDIA_VIEWER_MAX_ZOOM)
    } else {
        100.0
    };
    if wheel_delta == 0 {
        return current;
    }
    let step = (f64::from(wheel_delta) / 120.0) * 25.0;
    let raw = (current + step).clamp(MEDIA_VIEWER_MIN_ZOOM, MEDIA_VIEWER_MAX_ZOOM);
    let moving_toward_100 = (current < 100.0 && step > 0.0) || (current > 100.0 && step < 0.0);
    let snapped = if moving_toward_100 && (raw - 100.0).abs() <= 3.0 {
        100.0
    } else {
        raw
    };
    (snapped * 10.0).round() / 10.0
}

/// Computes the rendered photo size inside the standalone media viewer canvas.
#[doc(hidden)]
pub fn compute_media_viewer_display_size(
    natural: Option<(u32, u32)>,
    quarter_turns: u8,
    canvas_w: f64,
    canvas_h: f64,
    zoom_percent: f64,
) -> (f64, f64) {
    let cw = (canvas_w - 32.0).max(160.0);
    let ch = (canvas_h - 32.0).max(120.0);
    let scale = (zoom_percent / 100.0).clamp(
        MEDIA_VIEWER_MIN_ZOOM / 100.0,
        MEDIA_VIEWER_MAX_ZOOM / 100.0,
    );
    match natural {
        Some((w, h)) if w > 0 && h > 0 => {
            let (rw, rh) = if quarter_turns % 2 == 1 {
                (h, w)
            } else {
                (w, h)
            };
            let fw = f64::from(rw);
            let fh = f64::from(rh);
            let fit = (cw / fw).min(ch / fh).min(1.0);
            (fw * fit * scale, fh * fit * scale)
        }
        _ => (cw * scale, ch * scale),
    }
}

/// Clamps media viewer pan offsets so the image cannot drift beyond the canvas overflow bounds.
#[doc(hidden)]
pub fn clamp_media_viewer_pan(
    pan: (f64, f64),
    canvas_size: (f64, f64),
    display_size: (f64, f64),
) -> (f64, f64) {
    let max_x = ((display_size.0 - canvas_size.0) * 0.5).max(0.0);
    let max_y = ((display_size.1 - canvas_size.1) * 0.5).max(0.0);
    let px = if pan.0.is_finite() { pan.0 } else { 0.0 };
    let py = if pan.1.is_finite() { pan.1 } else { 0.0 };
    (
        px.clamp(-max_x, max_x.max(-max_x)),
        py.clamp(-max_y, max_y.max(-max_y)),
    )
}

/// Keeps the canvas point under the cursor anchored when zooming the media viewer.
#[doc(hidden)]
pub fn compute_media_viewer_zoom_pan(
    old_zoom: f64,
    new_zoom: f64,
    old_pan: (f64, f64),
    cursor_in_canvas: (f64, f64),
    canvas_size: (f64, f64),
    new_display_size: (f64, f64),
) -> (f64, f64) {
    if old_zoom <= 0.0 || !old_zoom.is_finite() || !new_zoom.is_finite() {
        return (0.0, 0.0);
    }
    let ratio = new_zoom / old_zoom;
    let dx = cursor_in_canvas.0 - canvas_size.0 * 0.5;
    let dy = cursor_in_canvas.1 - canvas_size.1 * 0.5;
    let next_x = dx - (dx - old_pan.0) * ratio;
    let next_y = dy - (dy - old_pan.1) * ratio;
    clamp_media_viewer_pan((next_x, next_y), canvas_size, new_display_size)
}

/// Maps a physical client pixel coordinate to media viewer canvas DIP coordinates when inside the
/// active canvas bounds.
#[doc(hidden)]
pub fn media_viewer_client_point_to_canvas(
    client_x: i32,
    client_y: i32,
    client_w: i32,
    client_h: i32,
    win_size_dips: (f64, f64),
    canvas_bounds_dips: (f64, f64, f64, f64),
) -> Option<(f64, f64)> {
    let (bl, bt, br, bb) = canvas_bounds_dips;
    let (win_w, win_h) = win_size_dips;
    if client_w <= 0 || client_h <= 0 || br <= bl || bb <= bt || win_w <= 0.0 || win_h <= 0.0 {
        return None;
    }
    let dx = f64::from(client_x) * (win_w / f64::from(client_w));
    let dy = f64::from(client_y) * (win_h / f64::from(client_h));
    if dx < bl || dx > br || dy < bt || dy > bb {
        return None;
    }
    Some((dx - bl, dy - bt))
}

/// Computes an aspect-ratio-preserving destination rectangle inside a swap-chain surface.
#[doc(hidden)]
pub fn compute_video_letterbox_rect(
    video_w: u32,
    video_h: u32,
    surface_w: u32,
    surface_h: u32,
) -> (i32, i32, i32, i32) {
    if surface_w == 0 || surface_h == 0 {
        return (0, 0, 0, 0);
    }
    if video_w == 0 || video_h == 0 {
        return (0, 0, surface_w as i32, surface_h as i32);
    }
    let scale = (f64::from(surface_w) / f64::from(video_w))
        .min(f64::from(surface_h) / f64::from(video_h));
    let dw = (f64::from(video_w) * scale)
        .round()
        .clamp(1.0, f64::from(surface_w).max(1.0)) as i32;
    let dh = (f64::from(video_h) * scale)
        .round()
        .clamp(1.0, f64::from(surface_h).max(1.0)) as i32;
    let left = (surface_w as i32 - dw) / 2;
    let top = (surface_h as i32 - dh) / 2;
    (left, top, left + dw, top + dh)
}

/// Formats a media playback timestamp in seconds as `m:ss` or `h:mm:ss`.
#[doc(hidden)]
pub fn format_media_duration(seconds: f64) -> String {
    if !seconds.is_finite() || seconds <= 0.0 {
        return "0:00".to_owned();
    }
    let total = seconds.floor() as u64;
    let hours = total / 3600;
    let mins = (total % 3600) / 60;
    let secs = total % 60;
    if hours > 0 {
        format!("{hours}:{mins:02}:{secs:02}")
    } else {
        format!("{mins}:{secs:02}")
    }
}

/// Computes the vertical scroll offset that keeps the active media viewer thumbnail centered, or
/// snaps cleanly to the bottom when the newest item is selected.
#[doc(hidden)]
pub fn compute_media_sidebar_scroll_offset(
    date_headers_before: usize,
    items_before: usize,
    total_items: usize,
    thumb_height: f64,
    viewport_height: f64,
    extent_height: f64,
) -> f64 {
    const TOP_PADDING: f64 = 6.0;
    const DATE_HEADER_STRIDE: f64 = 37.0;
    const ITEM_STRIDE: f64 = 106.0;
    if !viewport_height.is_finite() || !extent_height.is_finite() {
        return 0.0;
    }
    let max_offset = (extent_height - viewport_height).max(0.0);
    if max_offset <= 0.5 {
        return 0.0;
    }
    if total_items > 0 && items_before.saturating_add(1) >= total_items {
        return max_offset;
    }
    let item_top = TOP_PADDING
        + (date_headers_before as f64) * DATE_HEADER_STRIDE
        + (items_before as f64) * ITEM_STRIDE;
    let desired = (item_top - (viewport_height - thumb_height).max(0.0) * 0.5).max(0.0);
    desired.min(max_offset)
}

/// Formats a Vietnamese date group header for the media viewer thumbnail strip.
#[doc(hidden)]
pub fn format_media_date_header_from_parts(
    day_ce: i64,
    day: u32,
    month: u32,
    year: i32,
    today_ce: i64,
    current_year: i32,
) -> String {
    match today_ce - day_ce {
        0 => "Hôm nay".to_owned(),
        1 => "Hôm qua".to_owned(),
        _ if year == current_year => format!("{day:02}/{month:02}"),
        _ => format!("{day:02}/{month:02}/{year:04}"),
    }
}

/// Formats a timestamp into a Vietnamese date group header in local time.
#[doc(hidden)]
pub fn format_media_date_header(ts: i64) -> String {
    use chrono::Datelike;
    let Some(dt) = crate::clock::local_datetime(ts) else {
        return String::new();
    };
    let now = chrono::Local::now();
    format_media_date_header_from_parts(
        i64::from(dt.date_naive().num_days_from_ce()),
        dt.day(),
        dt.month(),
        dt.year(),
        i64::from(now.date_naive().num_days_from_ce()),
        now.year(),
    )
}

/// Formats a media viewer bottom-bar timestamp such as `10:59 Hôm nay`.
#[doc(hidden)]
pub fn format_media_viewer_time_from_parts(
    hour: u32,
    minute: u32,
    day_ce: i64,
    day: u32,
    month: u32,
    year: i32,
    today_ce: i64,
    current_year: i32,
) -> String {
    let date = format_media_date_header_from_parts(day_ce, day, month, year, today_ce, current_year);
    format!("{hour:02}:{minute:02} {date}")
}

/// Formats a message timestamp for the media viewer bottom bar, falling back to `fallback_time`.
#[doc(hidden)]
pub fn format_media_viewer_time(ts: i64, fallback_time: &str) -> String {
    use chrono::{Datelike, Timelike};
    let Some(dt) = crate::clock::local_datetime(ts) else {
        return fallback_time.to_owned();
    };
    let now = chrono::Local::now();
    format_media_viewer_time_from_parts(
        dt.hour(),
        dt.minute(),
        i64::from(dt.date_naive().num_days_from_ce()),
        dt.day(),
        dt.month(),
        dt.year(),
        i64::from(now.date_naive().num_days_from_ce()),
        now.year(),
    )
}

/// Updates transcript auto-pin state and decides whether to snap back to the bottom.
#[doc(hidden)]
pub fn update_transcript_pin_state(
    pinned: bool,
    prev_offset: Option<f64>,
    prev_extent: f64,
    prev_viewport: f64,
    vertical_offset: f64,
    extent_height: f64,
    viewport_height: f64,
) -> (bool, bool) {
    let max_y = (extent_height - viewport_height).max(0.0);
    let layout_changed =
        (extent_height - prev_extent).abs() > 1.0 || (viewport_height - prev_viewport).abs() > 1.0;
    let user_scrolled_up =
        !layout_changed && prev_offset.is_some_and(|prev_y| vertical_offset < prev_y - 0.1);
    let at_latest = extent_height - viewport_height - vertical_offset <= 16.0;
    if user_scrolled_up {
        (false, false)
    } else if max_y > 0.5 && at_latest {
        (true, false)
    } else if pinned && layout_changed && max_y > 0.5 && !at_latest {
        (true, true)
    } else {
        (pinned, false)
    }
}

#[doc(hidden)]
pub fn stable_message_key(
    msg_id: &str,
    client_msg_id: &str,
    ts: i64,
    is_outgoing: bool,
    seen: &mut std::collections::HashSet<String>,
) -> String {
    let base = if !msg_id.is_empty() {
        format!("msg-{msg_id}")
    } else if !client_msg_id.is_empty() {
        format!("msg-cli-{client_msg_id}")
    } else {
        format!("msg-ts-{ts}-{}", u8::from(is_outgoing))
    };
    if seen.insert(base.clone()) {
        return base;
    }
    let mut dup = 1usize;
    loop {
        let candidate = format!("{base}-d{dup}");
        if seen.insert(candidate.clone()) {
            return candidate;
        }
        dup = dup.saturating_add(1);
    }
}

/// Direction and curve preset for a live chat message entrance transition.
#[doc(hidden)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MessageEntranceKind {
    Outgoing,
    Incoming,
}

/// Two-phase lifecycle used so `windows-reactor` mounts initial values before installing implicit transitions.
#[doc(hidden)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MessageEntrancePhase {
    Entering,
    Revealing { finish_at: std::time::Instant },
}

/// Visual pose and implicit transition durations applied to a message row `Border`.
#[doc(hidden)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MessageEntrancePose {
    pub opacity: f64,
    pub translate_x: f64,
    pub translate_y: f64,
    pub scale: f64,
    pub opacity_ms: Option<u64>,
    pub transform_ms: Option<u64>,
}

/// Computes the visual pose and transition durations for a message entrance phase.
#[doc(hidden)]
pub fn message_entrance_pose(
    kind: MessageEntranceKind,
    phase: MessageEntrancePhase,
    reduced_motion: bool,
) -> MessageEntrancePose {
    match phase {
        MessageEntrancePhase::Entering => {
            if reduced_motion {
                MessageEntrancePose {
                    opacity: 0.0,
                    translate_x: 0.0,
                    translate_y: 0.0,
                    scale: 1.0,
                    opacity_ms: None,
                    transform_ms: None,
                }
            } else {
                match kind {
                    MessageEntranceKind::Outgoing => MessageEntrancePose {
                        opacity: 0.0,
                        translate_x: 12.0,
                        translate_y: 14.0,
                        scale: 0.96,
                        opacity_ms: None,
                        transform_ms: None,
                    },
                    MessageEntranceKind::Incoming => MessageEntrancePose {
                        opacity: 0.0,
                        translate_x: -12.0,
                        translate_y: 10.0,
                        scale: 0.97,
                        opacity_ms: None,
                        transform_ms: None,
                    },
                }
            }
        }
        MessageEntrancePhase::Revealing { .. } => {
            if reduced_motion {
                MessageEntrancePose {
                    opacity: 1.0,
                    translate_x: 0.0,
                    translate_y: 0.0,
                    scale: 1.0,
                    opacity_ms: Some(120),
                    transform_ms: None,
                }
            } else {
                match kind {
                    MessageEntranceKind::Outgoing => MessageEntrancePose {
                        opacity: 1.0,
                        translate_x: 0.0,
                        translate_y: 0.0,
                        scale: 1.0,
                        opacity_ms: Some(160),
                        transform_ms: Some(220),
                    },
                    MessageEntranceKind::Incoming => MessageEntrancePose {
                        opacity: 1.0,
                        translate_x: 0.0,
                        translate_y: 0.0,
                        scale: 1.0,
                        opacity_ms: Some(180),
                        transform_ms: Some(240),
                    },
                }
            }
        }
    }
}

/// Promotes newly mounted message entrances to `Revealing` and prunes settled entries.
#[doc(hidden)]
pub fn advance_message_entrances(
    entrances: &mut std::collections::HashMap<String, (MessageEntranceKind, MessageEntrancePhase)>,
    now: std::time::Instant,
    reduced_motion: bool,
) -> bool {
    let mut changed = false;
    let before_len = entrances.len();
    entrances.retain(|_, (_, phase)| match *phase {
        MessageEntrancePhase::Entering => true,
        MessageEntrancePhase::Revealing { finish_at } => now < finish_at,
    });
    if entrances.len() != before_len {
        changed = true;
    }
    for (kind, phase) in entrances.values_mut() {
        if matches!(*phase, MessageEntrancePhase::Entering) {
            let settle_ms = if reduced_motion {
                160
            } else {
                match *kind {
                    MessageEntranceKind::Outgoing => 280,
                    MessageEntranceKind::Incoming => 300,
                }
            };
            *phase = MessageEntrancePhase::Revealing {
                finish_at: now + std::time::Duration::from_millis(settle_ms),
            };
            changed = true;
        }
    }
    changed
}

/// Returns the next timer delay needed to drive active message entrance transitions.
#[doc(hidden)]
pub fn next_entrance_delay(
    entrances: &std::collections::HashMap<String, (MessageEntranceKind, MessageEntrancePhase)>,
    now: std::time::Instant,
) -> Option<std::time::Duration> {
    use std::time::Duration;
    if entrances.is_empty() {
        return None;
    }
    if entrances
        .values()
        .any(|(_, phase)| matches!(*phase, MessageEntrancePhase::Entering))
    {
        return Some(Duration::from_millis(16));
    }
    entrances
        .values()
        .filter_map(|(_, phase)| match *phase {
            MessageEntrancePhase::Entering => None,
            MessageEntrancePhase::Revealing { finish_at } => {
                Some(finish_at.saturating_duration_since(now).max(Duration::from_millis(16)))
            }
        })
        .min()
}

/// Two-phase swipe animation lifecycle for the right info sidebar panel and drawer.
#[doc(hidden)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum RightSidebarPhase {
    #[default]
    Closed,
    OpeningMount,
    OpeningSlide {
        finish_at: std::time::Instant,
    },
    Open,
    ClosingSlide {
        finish_at: std::time::Instant,
    },
}

/// Visual pose and transition durations applied to the right info sidebar and overlay scrim.
#[doc(hidden)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RightSidebarPose {
    pub translate_x: f64,
    pub panel_opacity: f64,
    pub scrim_opacity: f64,
    pub transform_ms: Option<u64>,
    pub opacity_ms: Option<u64>,
    pub scrim_opacity_ms: Option<u64>,
    pub interactive: bool,
}

/// Transitions the right sidebar phase in response to an open or close request.
#[doc(hidden)]
pub fn transition_right_sidebar_phase(
    current: RightSidebarPhase,
    want_open: bool,
    now: std::time::Instant,
    reduced_motion: bool,
) -> RightSidebarPhase {
    use std::time::Duration;
    if want_open {
        if reduced_motion {
            return RightSidebarPhase::Open;
        }
        match current {
            RightSidebarPhase::Closed => RightSidebarPhase::OpeningMount,
            RightSidebarPhase::ClosingSlide { .. } => RightSidebarPhase::OpeningSlide {
                finish_at: now + Duration::from_millis(240),
            },
            RightSidebarPhase::OpeningMount
            | RightSidebarPhase::OpeningSlide { .. }
            | RightSidebarPhase::Open => current,
        }
    } else {
        if reduced_motion {
            return RightSidebarPhase::Closed;
        }
        match current {
            RightSidebarPhase::Closed | RightSidebarPhase::OpeningMount => {
                RightSidebarPhase::Closed
            }
            RightSidebarPhase::Open | RightSidebarPhase::OpeningSlide { .. } => {
                RightSidebarPhase::ClosingSlide {
                    finish_at: now + Duration::from_millis(200),
                }
            }
            RightSidebarPhase::ClosingSlide { .. } => current,
        }
    }
}

/// Advances a mounted or sliding right sidebar phase once its frame or deadline arrives.
#[doc(hidden)]
pub fn advance_right_sidebar_phase(phase: &mut RightSidebarPhase, now: std::time::Instant) -> bool {
    use std::time::Duration;
    match *phase {
        RightSidebarPhase::OpeningMount => {
            *phase = RightSidebarPhase::OpeningSlide {
                finish_at: now + Duration::from_millis(240),
            };
            true
        }
        RightSidebarPhase::OpeningSlide { finish_at } if now >= finish_at => {
            *phase = RightSidebarPhase::Open;
            true
        }
        RightSidebarPhase::ClosingSlide { finish_at } if now >= finish_at => {
            *phase = RightSidebarPhase::Closed;
            true
        }
        _ => false,
    }
}

/// Returns the timer delay required to continue an active right sidebar transition.
#[doc(hidden)]
pub fn next_right_sidebar_delay(
    phase: RightSidebarPhase,
    now: std::time::Instant,
) -> Option<std::time::Duration> {
    use std::time::Duration;
    match phase {
        RightSidebarPhase::OpeningMount => Some(Duration::from_millis(16)),
        RightSidebarPhase::OpeningSlide { finish_at }
        | RightSidebarPhase::ClosingSlide { finish_at } => {
            Some(finish_at.saturating_duration_since(now).max(Duration::from_millis(16)))
        }
        RightSidebarPhase::Closed | RightSidebarPhase::Open => None,
    }
}

/// Computes the transform, opacity, and hit-test state for the right info sidebar.
#[doc(hidden)]
pub fn right_sidebar_pose(
    phase: RightSidebarPhase,
    open: bool,
    panel_width: f64,
) -> RightSidebarPose {
    match phase {
        RightSidebarPhase::OpeningMount => RightSidebarPose {
            translate_x: panel_width,
            panel_opacity: 0.65,
            scrim_opacity: 0.0,
            transform_ms: None,
            opacity_ms: None,
            scrim_opacity_ms: None,
            interactive: false,
        },
        RightSidebarPhase::OpeningSlide { .. } => RightSidebarPose {
            translate_x: 0.0,
            panel_opacity: 1.0,
            scrim_opacity: 1.0,
            transform_ms: Some(220),
            opacity_ms: Some(160),
            scrim_opacity_ms: Some(180),
            interactive: true,
        },
        RightSidebarPhase::Open => RightSidebarPose {
            translate_x: 0.0,
            panel_opacity: 1.0,
            scrim_opacity: 1.0,
            transform_ms: None,
            opacity_ms: None,
            scrim_opacity_ms: None,
            interactive: true,
        },
        RightSidebarPhase::ClosingSlide { .. } => RightSidebarPose {
            translate_x: panel_width,
            panel_opacity: 0.0,
            scrim_opacity: 0.0,
            transform_ms: Some(180),
            opacity_ms: Some(150),
            scrim_opacity_ms: Some(150),
            interactive: false,
        },
        RightSidebarPhase::Closed if open => RightSidebarPose {
            translate_x: 0.0,
            panel_opacity: 1.0,
            scrim_opacity: 1.0,
            transform_ms: None,
            opacity_ms: None,
            scrim_opacity_ms: None,
            interactive: true,
        },
        RightSidebarPhase::Closed => RightSidebarPose {
            translate_x: panel_width,
            panel_opacity: 0.0,
            scrim_opacity: 0.0,
            transform_ms: None,
            opacity_ms: None,
            scrim_opacity_ms: None,
            interactive: false,
        },
    }
}

pub const DEFAULT_SIDEBAR_WIDTH: f64 = 344.0;
pub const COMPACT_SIDEBAR_WIDTH: f64 = 264.0;
pub const MIN_SIDEBAR_WIDTH: f64 = 240.0;
pub const MAX_SIDEBAR_WIDTH: f64 = 520.0;
const MIN_CHAT_AREA_WIDTH: f64 = 360.0;
const NAV_RAIL_WIDTH: f64 = 64.0;

/// Clamps the preferred conversation-list sidebar width against static and window bounds.
#[doc(hidden)]
pub fn clamp_sidebar_width(preferred: Option<f64>, window_width: f64) -> f64 {
    let max_allowed = if window_width > 0.0 {
        (window_width - NAV_RAIL_WIDTH - MIN_CHAT_AREA_WIDTH)
            .max(MIN_SIDEBAR_WIDTH)
            .min(MAX_SIDEBAR_WIDTH)
    } else {
        MAX_SIDEBAR_WIDTH
    };
    let target = match preferred {
        Some(w) if w.is_finite() => w,
        _ => {
            if window_width > 0.0 && window_width < 960.0 {
                COMPACT_SIDEBAR_WIDTH
            } else {
                DEFAULT_SIDEBAR_WIDTH
            }
        }
    };
    target.max(MIN_SIDEBAR_WIDTH).min(max_allowed).round()
}

/// Computes the clamped conversation-list sidebar width during a pointer drag gesture.
#[doc(hidden)]
pub fn sidebar_width_from_pointer(
    pointer_window_x: f64,
    drag_start_x: f64,
    drag_start_width: f64,
    window_width: f64,
) -> f64 {
    clamp_sidebar_width(
        Some(drag_start_width + (pointer_window_x - drag_start_x)),
        window_width,
    )
}

/// Queries the Windows client-area animation preference to respect Reduce Motion.
#[cfg(target_os = "windows")]
pub(crate) fn prefers_reduced_motion() -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        SystemParametersInfoW, SPI_GETCLIENTAREAANIMATION,
    };
    let mut enabled: i32 = 1;
    let ok = unsafe {
        SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            (&mut enabled as *mut i32).cast(),
            0,
        )
    };
    ok != 0 && enabled == 0
}

#[cfg(not(target_os = "windows"))]
pub(crate) fn prefers_reduced_motion() -> bool {
    false
}

/// Payload used to render a native Windows 11 toast notification.
#[doc(hidden)]
#[derive(Clone, Copy, Debug)]
pub struct ToastPayload<'a> {
    pub seq: u64,
    pub thread_id: Option<&'a str>,
    pub is_group: bool,
    pub title: &'a str,
    pub subtitle: Option<&'a str>,
    pub body: &'a str,
    pub avatar_path: Option<&'a std::path::Path>,
    pub hero_image_path: Option<&'a std::path::Path>,
    pub allow_reply: bool,
}

/// Action decoded from a Windows 11 toast activation callback.
#[doc(hidden)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ToastAction {
    OpenApp,
    OpenThread {
        thread_id: String,
    },
    QuickReply {
        thread_id: String,
        is_group: bool,
        text: String,
    },
}

/// Select the newest notifiable message from a live WebSocket or polling delta.
#[doc(hidden)]
pub fn live_toast_message<'a>(
    incoming: &'a crate::chat::Thread,
    existing: Option<&crate::chat::Thread>,
) -> Option<&'a crate::chat::ChatMessage> {
    use crate::clock::normalize_ts_ms;
    use crate::unread::compare_ids;
    use std::cmp::Ordering;

    let read_points = [
        incoming.unread.last_seen_id.as_deref(),
        existing.and_then(|thread| thread.unread.last_seen_id.as_deref()),
    ];
    let latest_known_ts = existing.map_or(0, |thread| {
        thread
            .messages
            .last()
            .map_or(0, |message| normalize_ts_ms(message.ts))
            .max(normalize_ts_ms(thread.presentation.last_message_ts))
    });

    // Live deltas carry messages, but usually no unread metadata. Consult the
    // read cursor and local history without treating missing metadata as read.
    incoming.messages.iter().rev().find(|message| {
        let timestamp = normalize_ts_ms(message.ts);
        !message.id.is_empty()
            && !message.is_outgoing
            && message.kind != crate::message_model::MessageKind::System
            && message.unread_policy.counts_unread()
            && read_points.iter().flatten().all(|point| {
                message.id.as_str() != *point
                    && !matches!(
                        compare_ids(&message.id, point),
                        Some(Ordering::Less | Ordering::Equal)
                    )
            })
            && (timestamp == 0 || timestamp >= latest_known_ts)
            && !existing.is_some_and(|thread| {
                thread.presentation.last_message_id == message.id
                    || thread.messages.iter().any(|old| old.id == message.id)
            })
    })
}

/// Pick a real name for a toast before or after its live delta is merged.
fn toast_thread_name(thread: &crate::chat::Thread) -> Option<&str> {
    let name = thread.name.trim();
    (!crate::chat::is_placeholder_thread_name(name, &thread.id)
        && !crate::sync_proto::is_opaque_global_sender_id(name)
        && (thread.presentation.contact_name || !name.bytes().all(|b| b.is_ascii_digit())))
    .then_some(name)
}

#[doc(hidden)]
pub fn live_toast_title<'a>(
    incoming: &'a crate::chat::Thread,
    existing: Option<&'a crate::chat::Thread>,
    message: &'a crate::chat::ChatMessage,
) -> Option<&'a str> {
    let existing = existing.filter(|thread| thread.id == incoming.id);
    [
        incoming.presentation.contact_name.then_some(incoming),
        existing.filter(|thread| thread.presentation.contact_name),
        Some(incoming),
        existing,
    ]
    .into_iter()
    .flatten()
    .find_map(toast_thread_name)
    .or_else(|| {
        let sender = message.sender.trim();
        (!incoming.is_group
            && !existing.is_some_and(|thread| thread.is_group)
            && crate::gui::is_displayable_sender_name(sender))
        .then_some(sender)
    })
}

/// Converts a local filesystem path into a percent-encoded `file:///` URI suitable for Toast XML.
#[doc(hidden)]
pub fn toast_file_uri(path: &std::path::Path) -> Option<String> {
    let raw = path.to_str()?;
    let trimmed = if let Some(rest) = raw.strip_prefix(r"\\?\UNC\") {
        format!(r"\\{rest}")
    } else if let Some(rest) = raw.strip_prefix(r"\\?\") {
        rest.to_owned()
    } else {
        raw.to_owned()
    };
    let normalized = trimmed.replace('\\', "/");
    if normalized.is_empty() {
        return None;
    }
    let mut encoded = String::with_capacity(normalized.len() + 16);
    for byte in normalized.bytes() {
        let keep = matches!(
            byte,
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' | b'/' | b':'
        );
        if keep {
            encoded.push(byte as char);
        } else {
            encoded.push('%');
            let hex = b"0123456789ABCDEF";
            encoded.push(hex[(byte >> 4) as usize] as char);
            encoded.push(hex[(byte & 0x0F) as usize] as char);
        }
    }
    if encoded.starts_with("//") {
        Some(format!("file:{encoded}"))
    } else if encoded.starts_with('/') {
        Some(format!("file://{encoded}"))
    } else {
        Some(format!("file:///{encoded}"))
    }
}

fn escape_xml_text(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        if ch < '\x20' && !matches!(ch, '\t' | '\n' | '\r') {
            continue;
        }
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            _ => out.push(ch),
        }
    }
    out
}

/// Builds Windows 11 `ToastGeneric` XML with optional circular avatar, hero image, and inline reply.
#[doc(hidden)]
pub fn build_toast_xml(payload: &ToastPayload<'_>) -> String {
    let safe_tid = payload
        .thread_id
        .filter(|t| !t.is_empty() && !t.contains('|'));
    let launch_arg = match safe_tid {
        Some(tid) => format!(
            "open|{}|{}|{}",
            payload.seq,
            tid,
            u8::from(payload.is_group)
        ),
        None => format!("open|{}", payload.seq),
    };
    let mut xml = format!(
        r#"<toast launch="{}"><visual><binding template="ToastGeneric">"#,
        escape_xml_text(&launch_arg)
    );
    if let Some(uri) = payload.avatar_path.and_then(toast_file_uri) {
        xml.push_str(&format!(
            r#"<image placement="appLogoOverride" hint-crop="circle" src="{}" />"#,
            escape_xml_text(&uri)
        ));
    }
    xml.push_str(&format!(
        r#"<text hint-maxLines="1">{}</text>"#,
        escape_xml_text(payload.title)
    ));
    if let Some(sub) = payload.subtitle.map(str::trim).filter(|s| !s.is_empty()) {
        xml.push_str(&format!(
            r#"<text hint-maxLines="1">{}</text>"#,
            escape_xml_text(sub)
        ));
    }
    xml.push_str(&format!(
        r#"<text hint-maxLines="3">{}</text>"#,
        escape_xml_text(payload.body)
    ));
    if let Some(uri) = payload.hero_image_path.and_then(toast_file_uri) {
        xml.push_str(&format!(r#"<image src="{}" />"#, escape_xml_text(&uri)));
    }
    xml.push_str("</binding></visual>");
    if payload.allow_reply {
        if let Some(tid) = safe_tid {
            let reply_arg = format!(
                "reply|{}|{}|{}",
                payload.seq,
                tid,
                u8::from(payload.is_group)
            );
            xml.push_str(&format!(
                r#"<actions><input id="reply" type="text" placeHolderContent="Trả lời nhanh..." /><action content="Gửi" activationType="background" arguments="{}" hint-inputId="reply" /></actions>"#,
                escape_xml_text(&reply_arg)
            ));
        }
    }
    xml.push_str(r#"<audio silent="true" /></toast>"#);
    xml
}

/// Parses a toast activation argument string and optional inline reply text into `(seq, ToastAction)`.
#[doc(hidden)]
pub fn parse_toast_activation(args: &str, reply_text: Option<&str>) -> (u64, ToastAction) {
    let parts: Vec<&str> = args.split('|').collect();
    match parts.as_slice() {
        ["reply", seq_s, tid, grp] if !tid.is_empty() => {
            let seq = seq_s.parse::<u64>().unwrap_or(0);
            let is_group = *grp == "1";
            if let Some(text) = reply_text.map(str::trim).filter(|s| !s.is_empty()) {
                (
                    seq,
                    ToastAction::QuickReply {
                        thread_id: (*tid).to_owned(),
                        is_group,
                        text: text.to_owned(),
                    },
                )
            } else {
                (
                    seq,
                    ToastAction::OpenThread {
                        thread_id: (*tid).to_owned(),
                    },
                )
            }
        }
        ["open", seq_s, tid, _] if !tid.is_empty() => (
            seq_s.parse::<u64>().unwrap_or(0),
            ToastAction::OpenThread {
                thread_id: (*tid).to_owned(),
            },
        ),
        ["open", seq_s] => (seq_s.parse::<u64>().unwrap_or(0), ToastAction::OpenApp),
        _ => (0, ToastAction::OpenApp),
    }
}


/// Muted label shown instead of raw recalled markers.
#[doc(hidden)]
pub fn recalled_message_label(
    kind: crate::message_model::MessageKind,
    text: &str,
) -> Option<&'static str> {
    let trimmed = text.trim();
    if kind == crate::message_model::MessageKind::Recall
        || trimmed == "[Tin nhắn đã thu hồi]"
        || trimmed.starts_with("[Đã thu hồi]")
    {
        Some("Tin nhắn đã được thu hồi")
    } else {
        None
    }
}

/// Direct playback URL for a classified video attachment.
#[doc(hidden)]
pub fn video_playback_url(msg: &crate::chat::ChatMessage) -> Option<String> {
    if crate::gui::winui_bridge::attachment_kind_id(msg) != Some("video") {
        return None;
    }
    let is_web = |url: &str| url.starts_with("https://") || url.starts_with("http://");
    msg.link_url
        .as_deref()
        .map(str::trim)
        .filter(|url| is_web(url))
        .map(str::to_owned)
        .or_else(|| {
            crate::gui::winui_bridge::attachment_url(msg)
                .map(str::trim)
                .filter(|url| is_web(url))
                .map(str::to_owned)
        })
}

/// Deterministic cache filename shared with the legacy video player.
#[doc(hidden)]
pub fn video_cache_file_name(url: &str) -> String {
    format!("zlite_video_{}.mp4", crate::crypto::md5_hex(url))
}

/// Percent-encoded file URL for a cached video path.
#[doc(hidden)]
pub fn video_file_url(path: &std::path::Path) -> Option<String> {
    reqwest::Url::from_file_path(path)
        .ok()
        .map(|url| url.to_string())
}

/// Preview thumbnail URL for a video attachment, if one is available.
#[doc(hidden)]
pub fn video_thumbnail_url(msg: &crate::chat::ChatMessage) -> Option<String> {
    crate::gui::winui_bridge::video_thumb_url(msg)
}

/// Offset `(canvas_left, canvas_top)` for the floating reaction picker anchored in a `0x0`
/// `Canvas` at the top-right corner of the reaction trigger chip so expanding the picker
/// never widens the bubble column or shifts hover actions.
#[doc(hidden)]
pub fn reaction_picker_canvas_offset(is_outgoing: bool, align_left: bool) -> (f64, f64) {
    reaction_picker_canvas_offset_with_clear(is_outgoing, align_left, false)
}

/// Offset `(canvas_left, canvas_top)` for the floating reaction picker, widened when the
/// unreact/clear button is visible so the picker remains within bounds.
#[doc(hidden)]
pub fn reaction_picker_canvas_offset_with_clear(
    is_outgoing: bool,
    align_left: bool,
    has_clear: bool,
) -> (f64, f64) {
    const PICKER_W_BASE: f64 = 192.0;
    const PICKER_CLEAR_EXTRA_W: f64 = 34.0;
    const PICKER_TOP: f64 = -38.0;
    let picker_w = if has_clear {
        PICKER_W_BASE + PICKER_CLEAR_EXTRA_W
    } else {
        PICKER_W_BASE
    };
    let canvas_left = if is_outgoing {
        -picker_w
    } else if align_left {
        -32.0
    } else {
        -(picker_w / 2.0).min(104.0)
    };
    (canvas_left, PICKER_TOP)
}

/// Visual pose and optional transition durations for a staggered reaction picker element.
#[doc(hidden)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ReactionPickerIconPose {
    pub opacity: f64,
    pub translate_y: f64,
    pub scale: f64,
    pub opacity_ms: Option<u64>,
    pub transform_ms: Option<u64>,
}

/// Computes the left-to-right staggered slide-up pose for a reaction picker icon.
#[doc(hidden)]
pub fn reaction_picker_icon_pose(
    index: usize,
    revealed_count: usize,
    speed: f64,
    reduced_motion: bool,
) -> ReactionPickerIconPose {
    if reduced_motion {
        return ReactionPickerIconPose {
            opacity: 1.0,
            translate_y: 0.0,
            scale: 1.0,
            opacity_ms: None,
            transform_ms: None,
        };
    }
    let clamped_speed = if speed.is_finite() {
        speed.clamp(0.25, 4.0)
    } else {
        1.0
    };
    let opacity_ms = Some((140.0 / clamped_speed).round().clamp(40.0, 600.0) as u64);
    let transform_ms = Some((180.0 / clamped_speed).round().clamp(50.0, 750.0) as u64);
    if index < revealed_count {
        ReactionPickerIconPose {
            opacity: 1.0,
            translate_y: 0.0,
            scale: 1.0,
            opacity_ms,
            transform_ms,
        }
    } else {
        ReactionPickerIconPose {
            opacity: 0.0,
            translate_y: 14.0,
            scale: 0.72,
            opacity_ms,
            transform_ms,
        }
    }
}

/// Computes the entrance pose for the floating reaction picker container pill.
#[doc(hidden)]
pub fn reaction_picker_pill_pose(
    revealed_count: usize,
    speed: f64,
    reduced_motion: bool,
) -> ReactionPickerIconPose {
    if reduced_motion {
        return ReactionPickerIconPose {
            opacity: 1.0,
            translate_y: 0.0,
            scale: 1.0,
            opacity_ms: None,
            transform_ms: None,
        };
    }
    let clamped_speed = if speed.is_finite() {
        speed.clamp(0.25, 4.0)
    } else {
        1.0
    };
    let opacity_ms = Some((120.0 / clamped_speed).round().clamp(40.0, 500.0) as u64);
    let transform_ms = Some((155.0 / clamped_speed).round().clamp(50.0, 650.0) as u64);
    if revealed_count > 0 {
        ReactionPickerIconPose {
            opacity: 1.0,
            translate_y: 0.0,
            scale: 1.0,
            opacity_ms,
            transform_ms,
        }
    } else {
        ReactionPickerIconPose {
            opacity: 0.0,
            translate_y: 8.0,
            scale: 0.94,
            opacity_ms,
            transform_ms,
        }
    }
}

/// Computes the delay before revealing the next icon in the reaction picker stagger sequence.
#[doc(hidden)]
pub fn reaction_picker_stagger_delay(revealed_count: usize, speed: f64) -> std::time::Duration {
    let clamped_speed = if speed.is_finite() {
        speed.clamp(0.25, 4.0)
    } else {
        1.0
    };
    let base_ms = if revealed_count == 0 { 16.0 } else { 28.0 };
    std::time::Duration::from_millis((base_ms / clamped_speed).round().clamp(8.0, 120.0) as u64)
}

/// Offset `(canvas_left, canvas_top)` for the floating reaction picker anchored above the
/// media viewer reaction button, keeping its right edge inside the toolbar margin.
#[doc(hidden)]
pub fn media_viewer_reaction_picker_offset(has_clear: bool) -> (f64, f64) {
    const PICKER_W_BASE: f64 = 242.0;
    const PICKER_CLEAR_EXTRA_W: f64 = 47.0;
    const RIGHT_ALLOWANCE: f64 = 84.0;
    const PICKER_TOP: f64 = -52.0;
    let picker_w = if has_clear {
        PICKER_W_BASE + PICKER_CLEAR_EXTRA_W
    } else {
        PICKER_W_BASE
    };
    (-(picker_w - RIGHT_ALLOWANCE), PICKER_TOP)
}

/// Validates and normalizes an external web URL for safe launching via the OS handler.
///
/// Accepts `http://` and `https://` URLs directly, normalizes `www.` hosts to `https://`,
/// and rejects control characters, whitespace, and non-web schemes.
#[doc(hidden)]
pub fn normalize_clickable_web_url(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty()
        || trimmed
            .chars()
            .any(|ch| ch.is_whitespace() || ch.is_control())
    {
        return None;
    }
    let candidate = if trimmed.len() >= 8
        && (trimmed[..7].eq_ignore_ascii_case("http://")
            || trimmed[..8].eq_ignore_ascii_case("https://"))
    {
        trimmed.to_owned()
    } else if trimmed.len() >= 4 && trimmed[..4].eq_ignore_ascii_case("www.") {
        format!("https://{trimmed}")
    } else {
        return None;
    };
    let parsed = reqwest::Url::parse(&candidate).ok()?;
    if !matches!(parsed.scheme(), "http" | "https") {
        return None;
    }
    parsed.host_str().filter(|h| !h.is_empty())?;
    Some(parsed.to_string())
}

/// Official Zalo Desktop message card corner radii `(inner, outer)` and border alphas
/// `(in_border_alpha, out_border_alpha, outer_shadow_alpha, reaction_border_alpha)`.
#[doc(hidden)]
pub fn official_bubble_card_spec(is_dark: bool) -> (f64, f64, u8, u8, u8, u8) {
    let palette = util::Palette::for_mode(is_dark);
    let (inner_radius, outer_radius) = if is_dark { (5.5, 6.5) } else { (6.5, 7.0) };
    (
        inner_radius,
        outer_radius,
        palette.bubble_in_border.a,
        palette.bubble_out_border.a,
        palette.bubble_outer_shadow.a,
        palette.reaction_border.a,
    )
}

/// Bottom padding for a message bubble so the overhanging reaction pill and hover trigger
/// chip never cover the timestamp or last line of text.
#[doc(hidden)]
pub fn reaction_bubble_bottom_padding(
    base_bottom: f64,
    has_reactions: bool,
    can_react: bool,
) -> f64 {
    if has_reactions {
        base_bottom.max(16.0)
    } else if can_react {
        base_bottom.max(12.0)
    } else {
        base_bottom
    }
}

/// Optically balanced `(left, top, right, bottom)` padding for standard WinUI message bubbles.
///
/// Matches Official Zalo Desktop's `12px` card padding while reserving extra bottom room
/// when reactions are present.
#[doc(hidden)]
pub fn standard_bubble_padding(has_reactions: bool, can_react: bool) -> (f64, f64, f64, f64) {
    (
        12.0,
        12.0,
        12.0,
        reaction_bubble_bottom_padding(12.0, has_reactions, can_react),
    )
}

#[doc(hidden)]
pub fn message_bubble_max_width(transcript_width: f64, fallback_chat_width: f64) -> f64 {
    const ROW_CHROME: f64 = 178.0;
    const MIN_BUBBLE_WIDTH: f64 = 160.0;
    const MAX_BUBBLE_WIDTH: f64 = 960.0;
    let viewport = if transcript_width.is_finite() && transcript_width > 0.0 {
        transcript_width
    } else if fallback_chat_width.is_finite() && fallback_chat_width > 0.0 {
        fallback_chat_width
    } else {
        712.0
    };
    let available = (viewport - ROW_CHROME).max(MIN_BUBBLE_WIDTH);
    let proportional = (viewport * 0.80).max(MIN_BUBBLE_WIDTH);
    available
        .min(proportional)
        .clamp(MIN_BUBBLE_WIDTH, MAX_BUBBLE_WIDTH)
}

#[doc(hidden)]
pub fn message_single_line_char_budget(max_bubble_width: f64, font_size: f64) -> usize {
    let inner_width = if max_bubble_width.is_finite() {
        (max_bubble_width - 24.0).max(120.0)
    } else {
        336.0
    };
    let safe_font = if font_size.is_finite() && font_size > 0.0 {
        font_size
    } else {
        15.0
    };
    let approx_char_w = (safe_font * 0.56).max(6.0);
    ((inner_width / approx_char_w).floor() as usize).clamp(32, 160)
}

/// Bottom overhang reserved beneath a message bubble for reaction pills or group-end trigger chips.
///
/// Middle messages in a consecutive group without reactions reserve `0.0` so consecutive bubbles
/// keep Official Zalo Desktop's tight `4px` spacing.
#[doc(hidden)]
pub fn message_bubble_overhang(
    has_reaction_pill: bool,
    can_react: bool,
    is_last_in_group: bool,
    is_standalone_card: bool,
    has_floating_footer: bool,
) -> f64 {
    if has_floating_footer {
        0.0
    } else if has_reaction_pill {
        15.0
    } else if can_react && (is_last_in_group || is_standalone_card) {
        12.0
    } else {
        0.0
    }
}

/// Bottom margin for the floating reaction bar so middle-of-group trigger chips straddle the
/// bottom edge of the bubble identically to group-end bubbles without increasing row height.
#[doc(hidden)]
pub fn reaction_bar_bottom_margin(overhang: f64, has_reaction_footer: bool) -> f64 {
    if !has_reaction_footer && overhang == 0.0 {
        -12.0
    } else {
        0.0
    }
}

/// Child paint order for transcript rows inside a `Grid`.
///
/// Rows are emitted bottom-to-top so every row paints and hit-tests above the row immediately
/// below it, allowing overhanging reaction triggers on middle-of-group bubbles to stay visible
/// without reordering on hover. When `elevated_row` has an active upward picker or reaction burst,
/// it is swapped immediately after `elevated_row - 1` so it paints above both neighbors while
/// remaining in the keyed reconciliation longest increasing subsequence.
#[doc(hidden)]
pub fn transcript_paint_order(row_count: usize, elevated_row: Option<usize>) -> Vec<usize> {
    let mut order: Vec<usize> = (0..row_count).rev().collect();
    if let Some(row) = elevated_row {
        if row > 0 && row < row_count {
            let pos = row_count - 1 - row;
            order.swap(pos, pos + 1);
        }
    }
    order
}

fn reaction_entry_for_code(code: &str) -> Option<(&'static str, &'static str, &'static str)> {
    let trimmed = code.trim();
    if trimmed.is_empty() {
        return None;
    }
    let key = crate::gui::emoji_to_tex_key(trimmed);
    if !key.is_empty() {
        if let Some(entry) = crate::gui::REACTION_LIST.iter().find(|entry| entry.1 == key) {
            return Some(*entry);
        }
    }
    crate::gui::REACTION_LIST
        .iter()
        .find(|entry| entry.0 == trimmed)
        .copied()
}

fn reaction_entry_for_type(r_type: i32) -> Option<(&'static str, &'static str, &'static str)> {
    reaction_entry_for_code(crate::reactions::emoji_for_type(r_type))
}

fn version_event_order(
    a: &crate::reactions::ReactionEvent,
    b: &crate::reactions::ReactionEvent,
) -> std::cmp::Ordering {
    crate::clock::normalize_ts_ms(a.ts)
        .cmp(&crate::clock::normalize_ts_ms(b.ts))
        .then_with(|| {
            a.client_event_id
                .len()
                .cmp(&b.client_event_id.len())
                .then_with(|| a.client_event_id.cmp(&b.client_event_id))
        })
        .then_with(|| {
            a.event_id
                .len()
                .cmp(&b.event_id.len())
                .then_with(|| a.event_id.cmp(&b.event_id))
        })
        .then_with(|| (a.r_type == -1).cmp(&(b.r_type == -1)))
}

/// Resolves the current user's selected reaction entry `(emoji, key, title)` for `msg`,
/// honoring an optional optimistic override before consulting the live inbox, persisted
/// reaction versions, and snapshot summaries.
#[doc(hidden)]
pub fn resolve_selected_own_reaction(
    msg: &crate::chat::ChatMessage,
    inbox: &crate::reactions::ReactionInbox,
    user_uin: &str,
    optimistic_override: Option<Option<&'static str>>,
) -> Option<(&'static str, &'static str, &'static str)> {
    use crate::reactions::is_own_reactor_id;

    if let Some(opt) = optimistic_override {
        return opt.and_then(reaction_entry_for_code);
    }
    if let Some(live) = inbox.latest_own_reaction_type(msg, user_uin) {
        return live.and_then(reaction_entry_for_type);
    }
    let summary_has_own = msg.reaction_summaries.iter().any(|s| {
        s.count > 0
            && (s
                .reactor_counts
                .iter()
                .any(|(k, &c)| c > 0 && is_own_reactor_id(k, user_uin))
                || s.reactor_ids.iter().any(|id| is_own_reactor_id(id, user_uin)))
    });
    if let Some(latest_ver) = msg
        .reaction_versions
        .iter()
        .filter(|(sender, _)| is_own_reactor_id(sender, user_uin))
        .flat_map(|(_, ver)| ver.events.iter().chain(&ver.covered_events))
        .filter(|ev| ev.r_type >= -1)
        .max_by(|a, b| version_event_order(a, b))
    {
        if latest_ver.r_type == -1 && !summary_has_own {
            return None;
        }
        if latest_ver.r_type >= 0
            && (summary_has_own
                || msg
                    .reaction_summaries
                    .iter()
                    .any(|s| s.count > 0 && s.r_type == Some(latest_ver.r_type)))
        {
            return reaction_entry_for_type(latest_ver.r_type);
        }
    }
    let mut best: Option<(u64, (&'static str, &'static str, &'static str))> = None;
    for summary in &msg.reaction_summaries {
        if summary.count == 0 {
            continue;
        }
        let own_count: u64 = summary
            .reactor_counts
            .iter()
            .filter(|(k, _)| is_own_reactor_id(k, user_uin))
            .map(|(_, &c)| c)
            .sum();
        let has_own_id = summary
            .reactor_ids
            .iter()
            .any(|id| is_own_reactor_id(id, user_uin));
        let score = if own_count > 0 {
            own_count
        } else if has_own_id {
            1
        } else {
            continue;
        };
        let Some(entry) = summary
            .r_type
            .and_then(reaction_entry_for_type)
            .or_else(|| reaction_entry_for_code(&summary.emoji))
        else {
            continue;
        };
        if best.is_none_or(|(best_score, _)| score > best_score) {
            best = Some((score, entry));
        }
    }
    best.map(|(_, entry)| entry)
}

/// Returns `true` when the unreact/clear button should be offered for `msg`.
#[doc(hidden)]
pub fn can_clear_own_reaction(
    msg: &crate::chat::ChatMessage,
    inbox: &crate::reactions::ReactionInbox,
    user_uin: &str,
    optimistic_override: Option<Option<&'static str>>,
) -> bool {
    if let Some(opt) = optimistic_override {
        return opt.is_some();
    }
    if resolve_selected_own_reaction(msg, inbox, user_uin, None).is_some() {
        return true;
    }
    if matches!(inbox.latest_own_reaction_type(msg, user_uin), Some(None)) {
        return false;
    }
    let total = crate::reactions::total_count(&msg.reaction_summaries);
    let has_any_attribution = msg.reaction_summaries.iter().any(|s| {
        s.reactor_ids.iter().any(|id| !id.is_empty())
            || s.reactor_counts.keys().any(|k| !k.is_empty())
    });
    (total > 0 || !msg.reactions.is_empty()) && !has_any_attribution
}

/// Minimum bubble width reserving room for an existing reaction pill plus the hover trigger
/// chip so short messages do not resize sideways on hover.
#[doc(hidden)]
pub fn bubble_min_width_for_reactions(distinct_emojis: usize, total_reactions: u64) -> f64 {
    if total_reactions == 0 {
        48.0
    } else if distinct_emojis <= 1 {
        84.0
    } else if distinct_emojis == 2 {
        102.0
    } else {
        118.0
    }
}

/// Returns whether a WinUI image cache key represents a user or group avatar texture.
#[doc(hidden)]
pub fn is_avatar_image_key(key: &str) -> bool {
    util::is_avatar_image_key(key)
}

/// Encodes an `egui::ColorImage` into center-cropped circular avatar PNG bytes for testing.
#[doc(hidden)]
pub fn encode_circular_avatar_png_bytes(image: &eframe::egui::ColorImage) -> Option<Vec<u8>> {
    util::color_image_to_circular_avatar_png(image).map(|encoded| encoded.as_bytes().to_vec())
}

/// Resolves an already-downloaded file in `dir` matching `file_name` while rejecting traversal.
#[doc(hidden)]
pub fn find_existing_local_attachment(
    dir: &std::path::Path,
    file_name: &str,
) -> Option<std::path::PathBuf> {
    if file_name.contains('/')
        || file_name.contains('\\')
        || file_name.contains("..")
        || file_name.contains('\0')
    {
        return None;
    }
    let clean = crate::storage_manager::sanitize_path_component(file_name);
    if clean.is_empty() {
        return None;
    }
    let candidate = dir.join(&clean);
    candidate.is_file().then_some(candidate)
}

/// Maps outgoing delivery state to the caption and error flag used in the detached status pill.
#[doc(hidden)]
pub fn separated_delivery_status(
    delivery: crate::message_model::DeliveryState,
) -> Option<(&'static str, bool)> {
    use crate::message_model::DeliveryState as D;
    match delivery {
        D::Pending => Some(("Đang gửi", false)),
        D::ServerAccepted => Some(("Đã gửi", false)),
        D::Delivered => Some(("Đã nhận", false)),
        D::Read => Some(("Đã xem", false)),
        D::Failed => Some(("Gửi lỗi", true)),
        D::Unknown | D::DeliveryUnknown => None,
    }
}

/// Launch the WinUI 3 application window for `session`.
pub fn run(session: Session, dev_mode: bool) -> anyhow::Result<()> {
    let slot = BOOTSTRAP.get_or_init(|| std::sync::Mutex::new(None));
    match slot.lock() {
        Ok(mut guard) => {
            *guard = Some(WinUiBootstrap { session, dev_mode });
        }
        Err(_) => anyhow::bail!("Không thể khởi tạo trạng thái WinUI."),
    }
    windows_reactor::App::run_component::<app::WinUiApp>(())
        .map_err(|err| anyhow::anyhow!("Không thể khởi chạy cửa sổ WinUI: {err}"))
}

#[cfg(feature = "winui-offline-fixture")]
#[doc(hidden)]
pub fn run_offline_fixture() -> anyhow::Result<()> {
    app::offline_fixture::run()
}

#[doc(hidden)]
pub fn classify_group_member_role(role: &str) -> (u8, Option<&'static str>) {
    let lower = role.trim().to_ascii_lowercase();
    if lower.contains("owner")
        || lower.contains("creator")
        || lower.contains("trưởng")
        || lower.contains("truong")
    {
        (0, Some("Trưởng nhóm"))
    } else if lower.contains("admin")
        || lower.contains("deputy")
        || lower.contains("mod")
        || lower.contains("sub")
        || lower.contains("phó")
        || lower.contains("pho")
    {
        (1, Some("Phó nhóm"))
    } else {
        (2, None)
    }
}

#[doc(hidden)]
pub fn format_reaction_tooltip<F>(
    summaries: &[crate::reactions::ReactionSummary],
    legacy_reactions: &[String],
    resolve_name: F,
) -> Option<String>
where
    F: Fn(&str) -> String,
{
    let mut active: Vec<&crate::reactions::ReactionSummary> = summaries
        .iter()
        .filter(|summary| summary.count > 0)
        .collect();
    if !active.is_empty() {
        active.sort_by(|a, b| b.count.cmp(&a.count));
        let mut order: Vec<String> = Vec::new();
        let mut by_user: std::collections::HashMap<String, Vec<(String, u64)>> =
            std::collections::HashMap::new();
        let mut unknown_total: u64 = 0;
        let mut emoji_totals: Vec<(String, u64)> = Vec::new();
        for summary in &active {
            let emoji = if summary.emoji.trim().is_empty() {
                "•"
            } else {
                summary.emoji.trim()
            };
            if let Some((_, total)) = emoji_totals.iter_mut().find(|(e, _)| e == emoji) {
                *total = total.saturating_add(summary.count);
            } else {
                emoji_totals.push((emoji.to_owned(), summary.count));
            }
            let mut known: u64 = 0;
            for id in &summary.reactor_ids {
                let n = summary.reactor_counts.get(id).copied().unwrap_or(1).max(1);
                known = known.saturating_add(n);
                let entry = by_user.entry(id.clone()).or_insert_with(|| {
                    order.push(id.clone());
                    Vec::new()
                });
                if let Some((_, prev)) = entry.iter_mut().find(|(e, _)| e == emoji) {
                    *prev = prev.saturating_add(n);
                } else {
                    entry.push((emoji.to_owned(), n));
                }
            }
            if summary.count > known {
                unknown_total = unknown_total.saturating_add(summary.count - known);
            }
        }
        let mut lines: Vec<String> = Vec::new();
        for uid in order.iter().take(12) {
            let Some(icons) = by_user.get(uid) else {
                continue;
            };
            let formatted: Vec<String> = icons
                .iter()
                .map(|(emoji, n)| {
                    if *n <= 1 {
                        emoji.clone()
                    } else {
                        format!("{emoji} ×{n}")
                    }
                })
                .collect();
            let name = resolve_name(uid);
            lines.push(format!("{name}: {}", formatted.join(" ")));
        }
        if order.len() > 12 {
            lines.push(format!("và {} người khác…", order.len() - 12));
        }
        if unknown_total > 0 {
            if lines.is_empty() {
                let summary_line = emoji_totals
                    .iter()
                    .map(|(emoji, n)| format!("{emoji} {n}"))
                    .collect::<Vec<String>>()
                    .join(" · ");
                return Some(format!("{summary_line}\nChưa có danh sách người thả"));
            }
            lines.push(format!("Và {unknown_total} lượt khác"));
        }
        return (!lines.is_empty()).then(|| lines.join("\n"));
    }
    let mut grouped: Vec<(String, u64)> = Vec::new();
    for raw in legacy_reactions {
        let key = raw.trim();
        if key.is_empty() {
            continue;
        }
        if let Some((_, count)) = grouped.iter_mut().find(|(e, _)| e == key) {
            *count = count.saturating_add(1);
        } else {
            grouped.push((key.to_owned(), 1));
        }
    }
    if grouped.is_empty() {
        return None;
    }
    grouped.sort_unstable_by_key(|&(_, count)| std::cmp::Reverse(count));
    let summary_line = grouped
        .iter()
        .map(|(emoji, n)| format!("{emoji} {n}"))
        .collect::<Vec<String>>()
        .join(" · ");
    Some(format!("{summary_line}\nChưa có danh sách người thả"))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ComposerFormatKind {
    Bold,
    Italic,
    Underline,
    Strike,
    Heading,
    Bullet,
    Numbered,
    Clear,
}

fn toggle_inline_wrap(text: &str, delim: &str, placeholder: &str) -> String {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return format!("{delim}{placeholder}{delim}");
    }
    if trimmed.len() >= delim.len() * 2 + 1
        && trimmed.starts_with(delim)
        && trimmed.ends_with(delim)
    {
        let inner = &trimmed[delim.len()..trimmed.len() - delim.len()];
        if !inner.is_empty() {
            return inner.to_string();
        }
    }
    if let Some((prefix, last)) = text.rsplit_once([' ', '\n']) {
        let sep = &text[prefix.len()..prefix.len() + 1];
        if last.is_empty() {
            return format!("{text}{delim}{placeholder}{delim}");
        }
        if last.len() >= delim.len() * 2 + 1 && last.starts_with(delim) && last.ends_with(delim) {
            let inner = &last[delim.len()..last.len() - delim.len()];
            return format!("{prefix}{sep}{inner}");
        }
        return format!("{prefix}{sep}{delim}{last}{delim}");
    }
    format!("{delim}{text}{delim}")
}

fn strip_markdown_line(line: &str) -> String {
    let mut s = line;
    for prefix in ["### ", "## ", "# ", "- ", "* ", "1. "] {
        if let Some(rest) = s.strip_prefix(prefix) {
            s = rest;
            break;
        }
    }
    let mut cleaned = s.to_string();
    for marker in ["**", "__", "~~", "`", "*"] {
        cleaned = cleaned.replace(marker, "");
    }
    cleaned
}

pub fn apply_composer_format(current: &str, kind: ComposerFormatKind) -> String {
    match kind {
        ComposerFormatKind::Bold => toggle_inline_wrap(current, "**", "chữ đậm"),
        ComposerFormatKind::Italic => toggle_inline_wrap(current, "*", "chữ nghiêng"),
        ComposerFormatKind::Underline => toggle_inline_wrap(current, "__", "gạch chân"),
        ComposerFormatKind::Strike => toggle_inline_wrap(current, "~~", "gạch ngang"),
        ComposerFormatKind::Heading => {
            if current.trim().is_empty() {
                return "## Tiêu đề".to_string();
            }
            let lines: Vec<String> = current
                .split('\n')
                .map(|line| {
                    if let Some(rest) = line.strip_prefix("## ") {
                        rest.to_string()
                    } else if line.trim().is_empty() {
                        line.to_string()
                    } else {
                        format!("## {line}")
                    }
                })
                .collect();
            lines.join("\n")
        }
        ComposerFormatKind::Bullet => {
            if current.trim().is_empty() {
                return "- ".to_string();
            }
            let lines: Vec<String> = current
                .split('\n')
                .map(|line| {
                    if let Some(rest) = line.strip_prefix("- ") {
                        rest.to_string()
                    } else if line.trim().is_empty() {
                        line.to_string()
                    } else {
                        format!("- {line}")
                    }
                })
                .collect();
            lines.join("\n")
        }
        ComposerFormatKind::Numbered => {
            if current.trim().is_empty() {
                return "1. ".to_string();
            }
            let lines: Vec<String> = current
                .split('\n')
                .map(|line| {
                    if let Some(rest) = line.strip_prefix("1. ") {
                        rest.to_string()
                    } else if line.trim().is_empty() {
                        line.to_string()
                    } else {
                        format!("1. {line}")
                    }
                })
                .collect();
            lines.join("\n")
        }
        ComposerFormatKind::Clear => current
            .split('\n')
            .map(strip_markdown_line)
            .collect::<Vec<String>>()
            .join("\n"),
    }
}

pub fn filter_quick_messages<'a>(
    items: &'a [crate::chat::QuickMessageItem],
    query: &str,
) -> Vec<&'a crate::chat::QuickMessageItem> {
    let q = query.trim().trim_start_matches('/').to_lowercase();
    items
        .iter()
        .filter(|item| {
            q.is_empty()
                || item.keyword.to_lowercase().contains(&q)
                || item.message.to_lowercase().contains(&q)
        })
        .collect()
}

/// Return whether a WinUI message bubble allows reactions (excluding stickers, keeping GIFs).
pub fn winui_message_can_react(msg: &crate::chat::ChatMessage) -> bool {
    !msg.id.is_empty()
        && msg.allows_media_restore()
        && !msg.id.starts_with("out_")
        && !msg.id.starts_with("local_")
        && msg.action_message_id().is_ok()
        && !crate::chat::is_location_tombstone_text(msg.text.trim())
        && !msg.text.trim().starts_with("[Đã thu hồi]")
        && !crate::chat::is_sticker_like_message(msg)
        && crate::gui::winui_bridge::sticker_target(msg).is_none()
}

pub fn validate_poll_inputs(
    question: &str,
    options: &[String],
) -> Result<(String, Vec<String>), String> {
    let q = question.trim();
    if q.is_empty() {
        return Err("Vui lòng nhập câu hỏi bình chọn.".into());
    }
    let mut cleaned: Vec<String> = Vec::new();
    let mut seen: std::collections::HashSet<String> = std::collections::HashSet::new();
    for raw in options {
        let opt = raw.trim();
        if opt.is_empty() {
            continue;
        }
        let key = opt.to_lowercase();
        if seen.insert(key) {
            cleaned.push(opt.to_string());
        }
        if cleaned.len() >= 10 {
            break;
        }
    }
    if cleaned.len() < 2 {
        return Err("Cần ít nhất 2 phương án khác nhau để tạo bình chọn.".into());
    }
    Ok((q.to_string(), cleaned))
}

/// Returns the fluid flush-left content column width capped at `max_col_width`.
#[doc(hidden)]
pub fn workspace_content_column_width(main_pane_width: f64, max_col_width: f64) -> f64 {
    let available = if main_pane_width.is_finite() {
        (main_pane_width - 40.0).max(0.0)
    } else {
        0.0
    };
    let cap = if max_col_width.is_finite() {
        max_col_width.max(0.0)
    } else {
        available
    };
    available.min(cap)
}

/// Clamps composer popover width, height, and left offset to fit inside the chat area.
#[doc(hidden)]
pub fn clamp_popover_bounds(
    chat_width: f64,
    transcript_height: f64,
    desired_w: f64,
    desired_h: f64,
    desired_left: f64,
) -> (f64, f64, f64) {
    let cw = if chat_width.is_finite() {
        chat_width.max(0.0)
    } else {
        0.0
    };
    let th = if transcript_height.is_finite() {
        transcript_height.max(0.0)
    } else {
        0.0
    };
    let max_w = (cw - 16.0).max(160.0);
    let w = desired_w.min(max_w).max(160.0).min(cw.max(160.0));
    let max_h = (th - 16.0).max(160.0);
    let h = desired_h.min(max_h).max(160.0);
    let max_left = (cw - w - 8.0).max(8.0);
    let left = desired_left.clamp(8.0, max_left);
    (w, h, left)
}

pub fn format_bank_card_message(account: &crate::chat::BankAccountItem) -> String {
    let bank = if account.bank_name.trim().is_empty() {
        account.bin.trim()
    } else {
        account.bank_name.trim()
    };
    let mut lines = vec![
        format!("Ngân hàng: {bank}"),
        format!("Số tài khoản: {}", account.bank_number.trim()),
    ];
    if !account.holder_name.trim().is_empty() {
        lines.push(format!("Chủ tài khoản: {}", account.holder_name.trim()));
    }
    lines.join("\n")
}

#[doc(hidden)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PinnedMessageItem {
    pub preview: String,
    pub message_id: Option<String>,
}

fn non_empty_message_id(msg: &crate::chat::ChatMessage) -> Option<String> {
    if !msg.id.trim().is_empty() {
        Some(msg.id.clone())
    } else if !msg.client_message_id.trim().is_empty() {
        Some(msg.client_message_id.clone())
    } else {
        None
    }
}

#[doc(hidden)]
pub fn resolve_pinned_items(
    thread: &crate::chat::Thread,
    board_pins: &[crate::chat::BoardTopic],
    limit: usize,
) -> Vec<PinnedMessageItem> {
    use std::collections::HashSet;

    let sanitize = |text: &str| {
        let cleaned = crate::gui::winui_bridge::sanitize_preview_text(text);
        if cleaned.trim().is_empty() {
            "[Tin nhắn]".to_owned()
        } else {
            util::truncate_chars(cleaned.trim(), limit)
        }
    };
    let format_msg_preview = |msg: &crate::chat::ChatMessage| {
        let text = sanitize(&msg.text);
        if msg.sender.trim().is_empty() {
            text
        } else {
            format!("{}: {text}", msg.sender)
        }
    };

    let mut loaded_topic_ids: HashSet<&str> = HashSet::new();
    let mut loaded_indices: HashSet<usize> = HashSet::new();
    let mut items: Vec<PinnedMessageItem> = Vec::new();

    for (idx, message) in thread.messages.iter().enumerate().rev() {
        if !message.is_pinned {
            continue;
        }
        if !message.board_topic_id.is_empty() {
            loaded_topic_ids.insert(message.board_topic_id.as_str());
        }
        loaded_indices.insert(idx);
        items.push(PinnedMessageItem {
            preview: format_msg_preview(message),
            message_id: non_empty_message_id(message),
        });
    }

    for topic in board_pins {
        if loaded_topic_ids.contains(topic.id.as_str()) {
            continue;
        }
        if let Some(idx) = topic.message_index(&thread.messages) {
            if loaded_indices.insert(idx) {
                if let Some(message) = thread.messages.get(idx) {
                    items.push(PinnedMessageItem {
                        preview: format_msg_preview(message),
                        message_id: non_empty_message_id(message),
                    });
                }
            }
            continue;
        }
        let message_id = topic
            .server_message_id
            .as_deref()
            .map(str::trim)
            .filter(|id| !id.is_empty())
            .or_else(|| {
                topic
                    .client_message_id
                    .as_deref()
                    .map(str::trim)
                    .filter(|id| !id.is_empty())
            })
            .map(str::to_owned);
        items.push(PinnedMessageItem {
            preview: sanitize(&topic.title),
            message_id,
        });
    }

    items
}

#[doc(hidden)]
pub fn compute_transcript_jump_offset(
    target_row_idx: usize,
    prefix_height: f64,
    target_height: f64,
    viewport_height: f64,
    extent_height: f64,
) -> f64 {
    const TOP_PADDING: f64 = 12.0;
    const ROW_SPACING: f64 = 2.0;
    if !prefix_height.is_finite()
        || !target_height.is_finite()
        || !viewport_height.is_finite()
        || !extent_height.is_finite()
    {
        return 0.0;
    }
    let max_offset = (extent_height - viewport_height).max(0.0);
    if max_offset <= 0.5 {
        return 0.0;
    }
    let target_top = TOP_PADDING
        + if target_row_idx > 0 {
            prefix_height.max(0.0) + ROW_SPACING
        } else {
            0.0
        };
    let desired = (target_top - (viewport_height - target_height.max(0.0)).max(0.0) * 0.5).max(0.0);
    desired.min(max_offset)
}

#[doc(hidden)]
pub fn resolve_message_sender_profile(
    thread: &crate::chat::Thread,
    all_threads: &[crate::chat::Thread],
    own_uin: &str,
    msg: &crate::chat::ChatMessage,
    resolved_sender_name: &str,
) -> Option<(String, String)> {
    let trimmed_resolved = resolved_sender_name.trim();
    if msg.is_outgoing {
        return crate::account_manager::is_safe_uin(own_uin)
            .then(|| (own_uin.to_owned(), trimmed_resolved.to_owned()));
    }
    if !thread.is_group {
        if crate::chat::is_cloud_thread(thread, own_uin)
            || crate::chat::is_oa_or_system_thread(thread)
        {
            return None;
        }
        let uid = crate::chat::sidebar_sender_id(msg)
            .filter(|id| crate::account_manager::is_safe_uin(id))
            .unwrap_or_else(|| thread.id.clone());
        if !crate::account_manager::is_safe_uin(&uid) {
            return None;
        }
        let display_name = if !trimmed_resolved.is_empty() {
            trimmed_resolved
        } else if !thread.name.trim().is_empty() {
            thread.name.trim()
        } else {
            msg.sender.trim()
        };
        return Some((uid, display_name.to_owned()));
    }

    let mut uid = crate::chat::sidebar_sender_id(msg)
        .filter(|id| crate::account_manager::is_safe_uin(id))
        .unwrap_or_default();
    let mut member_name: Option<&str> = None;
    let resolved_lower = trimmed_resolved.to_lowercase();
    let sender_lower = msg.sender.trim().to_lowercase();

    if !uid.is_empty() {
        member_name = thread
            .presentation
            .members
            .iter()
            .find(|m| m.id == uid && !m.name.trim().is_empty())
            .map(|m| m.name.trim());
    } else if !resolved_lower.is_empty() || !sender_lower.is_empty() {
        if let Some(member) = thread.presentation.members.iter().find(|m| {
            let name_lower = m.name.trim().to_lowercase();
            !name_lower.is_empty()
                && (( !resolved_lower.is_empty() && name_lower == resolved_lower)
                    || (!sender_lower.is_empty() && name_lower == sender_lower))
                && crate::account_manager::is_safe_uin(&m.id)
        }) {
            uid = member.id.clone();
            member_name = Some(member.name.trim());
        }
    }

    if uid.is_empty() && (!resolved_lower.is_empty() || !sender_lower.is_empty()) {
        if let Some(friend) = all_threads.iter().find(|t| {
            !t.is_group
                && !crate::chat::is_cloud_thread(t, own_uin)
                && !crate::chat::is_oa_or_system_thread(t)
                && crate::account_manager::is_safe_uin(&t.id)
                && {
                    let name_lower = t.name.trim().to_lowercase();
                    !name_lower.is_empty()
                        && ((!resolved_lower.is_empty() && name_lower == resolved_lower)
                            || (!sender_lower.is_empty() && name_lower == sender_lower))
                }
        }) {
            uid = friend.id.clone();
            if member_name.is_none() && !friend.name.trim().is_empty() {
                member_name = Some(friend.name.trim());
            }
        }
    }

    if !crate::account_manager::is_safe_uin(&uid) {
        return None;
    }
    let display_name = if !trimmed_resolved.is_empty() {
        trimmed_resolved
    } else if let Some(name) = member_name {
        name
    } else {
        msg.sender.trim()
    };
    Some((uid, display_name.to_owned()))
}

#[doc(hidden)]
pub fn is_all_mention_token(mention_with_at: &str) -> bool {
    let lower = mention_with_at.trim().to_lowercase();
    matches!(lower.as_str(), "@all" | "@tất cả" | "@tat ca")
}

fn json_mention_uid(item: &serde_json::Value) -> Option<String> {
    let uid = item
        .get("uid")
        .or_else(|| item.get("userId"))
        .and_then(|v| {
            v.as_str()
                .map(str::to_string)
                .or_else(|| v.as_u64().map(|n| n.to_string()))
        })?;
    if uid == "-1" || !crate::account_manager::is_safe_uin(&uid) {
        return None;
    }
    Some(uid)
}

fn match_mention_in_source(
    list: &[serde_json::Value],
    source_text: &str,
    clean_lower: &str,
) -> Option<String> {
    let utf16: Vec<u16> = source_text.encode_utf16().collect();
    for item in list {
        let Some(item_uid) = json_mention_uid(item) else {
            continue;
        };
        let pos = item
            .get("pos")
            .and_then(|v| v.as_u64().or_else(|| v.as_str().and_then(|s| s.parse().ok())))
            .map(|n| n as usize);
        let len = item
            .get("len")
            .and_then(|v| v.as_u64().or_else(|| v.as_str().and_then(|s| s.parse().ok())))
            .map(|n| n as usize);
        if let (Some(p), Some(l)) = (pos, len) {
            if let Some(slice) = utf16.get(p..p.saturating_add(l)) {
                if let Ok(sub) = String::from_utf16(slice) {
                    if sub.trim().trim_start_matches('@').trim().to_lowercase() == clean_lower {
                        return Some(item_uid);
                    }
                }
            }
        }
    }
    None
}

#[doc(hidden)]
pub fn resolve_mention_user_profile(
    thread: &crate::chat::Thread,
    all_threads: &[crate::chat::Thread],
    own_uin: &str,
    own_name: &str,
    msg: &crate::chat::ChatMessage,
    text_value: &str,
    mention_with_at: &str,
) -> Option<(String, String)> {
    if is_all_mention_token(mention_with_at) {
        return None;
    }
    let clean = mention_with_at.trim().trim_start_matches('@').trim();
    if clean.is_empty() {
        return None;
    }
    let clean_lower = clean.to_lowercase();
    let mut uid = String::new();
    let mut name = clean.to_owned();

    let raw_mentions = msg.wire_ref.fields.get("mentions").or_else(|| {
        msg.history_source
            .as_ref()
            .and_then(|s| s.pointer("/meta/mentionsList"))
    });
    if let Some(raw) = raw_mentions {
        let parsed: Option<Vec<serde_json::Value>> = match raw {
            serde_json::Value::Array(a) => Some(a.clone()),
            serde_json::Value::String(s) => serde_json::from_str(s).ok(),
            _ => None,
        };
        if let Some(list) = parsed {
            if let Some(found) = match_mention_in_source(&list, &msg.text, &clean_lower).or_else(|| {
                (text_value != msg.text)
                    .then(|| match_mention_in_source(&list, text_value, &clean_lower))
                    .flatten()
            }) {
                uid = found;
            }
        }
    }

    if uid.is_empty() {
        for (k, v) in &msg.resolved_mention_uids {
            if k.trim().trim_start_matches('@').trim().to_lowercase() == clean_lower
                && crate::account_manager::is_safe_uin(v)
            {
                uid = v.clone();
                break;
            }
        }
    }

    let member_match = if !uid.is_empty() {
        thread.presentation.members.iter().find(|m| m.id == uid)
    } else {
        thread.presentation.members.iter().find(|m| {
            m.name.trim().to_lowercase() == clean_lower
                && crate::account_manager::is_safe_uin(&m.id)
        })
    };
    if let Some(member) = member_match {
        if uid.is_empty() {
            uid = member.id.clone();
        }
        if !member.name.trim().is_empty() {
            name = member.name.trim().to_owned();
        }
    }

    if uid.is_empty() && msg.sender.trim().to_lowercase() == clean_lower {
        if msg.is_outgoing && crate::account_manager::is_safe_uin(own_uin) {
            uid = own_uin.to_owned();
        } else if let Some(sid) =
            crate::chat::sidebar_sender_id(msg).filter(|id| crate::account_manager::is_safe_uin(id))
        {
            uid = sid;
        }
    }

    if uid.is_empty()
        && msg
            .reply_to_sender
            .as_deref()
            .is_some_and(|s| s.trim().to_lowercase() == clean_lower)
    {
        if let Some(rid) = msg.reply_to_id.as_deref() {
            if let Some(quoted) = thread
                .messages
                .iter()
                .find(|c| crate::message_navigation::message_matches_reference(c, rid))
            {
                if quoted.is_outgoing && crate::account_manager::is_safe_uin(own_uin) {
                    uid = own_uin.to_owned();
                } else if let Some(sid) = crate::chat::sidebar_sender_id(quoted)
                    .filter(|id| crate::account_manager::is_safe_uin(id))
                {
                    uid = sid;
                }
            }
        }
    }

    if uid.is_empty()
        && !thread.is_group
        && !crate::chat::is_cloud_thread(thread, own_uin)
        && !crate::chat::is_oa_or_system_thread(thread)
        && thread.name.trim().to_lowercase() == clean_lower
        && crate::account_manager::is_safe_uin(&thread.id)
    {
        uid = thread.id.clone();
    }

    if uid.is_empty()
        && !own_name.trim().is_empty()
        && own_name.trim().to_lowercase() == clean_lower
        && crate::account_manager::is_safe_uin(own_uin)
    {
        uid = own_uin.to_owned();
    }

    if uid.is_empty() {
        if let Some(friend) = all_threads.iter().find(|t| {
            !t.is_group
                && !crate::chat::is_oa_or_system_thread(t)
                && !crate::chat::is_cloud_thread(t, own_uin)
                && crate::account_manager::is_safe_uin(&t.id)
                && t.name.trim().to_lowercase() == clean_lower
        }) {
            uid = friend.id.clone();
        }
    }

    if !crate::account_manager::is_safe_uin(&uid) {
        return None;
    }

    if let Some(friend) = all_threads.iter().find(|t| {
        !t.is_group
            && !crate::chat::is_oa_or_system_thread(t)
            && !crate::chat::is_cloud_thread(t, own_uin)
            && t.id == uid
            && !t.name.trim().is_empty()
    }) {
        name = friend.name.trim().to_owned();
    } else if uid == own_uin && !own_name.trim().is_empty() && name == clean {
        name = own_name.trim().to_owned();
    }

    Some((uid, name))
}

#[doc(hidden)]
pub fn record_live_incoming_unread(
    thread: &mut crate::chat::Thread,
    incoming_msgs: &[crate::chat::ChatMessage],
    prev_known_ids: &std::collections::HashSet<String>,
    is_active_foreground: bool,
    account_uin: &str,
) -> bool {
    let before = (
        thread.unread.unread_ids.len(),
        thread.unread.mention_ids.len(),
        thread.unread.marked_unread,
        thread.unread.last_seen_id.clone(),
    );
    for msg in incoming_msgs {
        if msg.is_outgoing && !msg.id.trim().is_empty() {
            thread.unread.advance_seen(&msg.id);
            thread.unread.marked_unread = false;
        }
    }
    if is_active_foreground {
        thread.unread.read_visible(&thread.messages);
        thread.unread.unread_ids.clear();
        thread.unread.mention_ids.clear();
        thread.unread.marked_unread = false;
    } else {
        if thread.unread.last_seen_id.is_some() {
            thread.unread.observe_for_account(incoming_msgs, account_uin);
        }
        for msg in incoming_msgs {
            if !msg.is_outgoing
                && msg.kind != crate::message_model::MessageKind::System
                && msg.unread_policy.counts_unread()
                && !msg.id.trim().is_empty()
                && !prev_known_ids.contains(&msg.id)
                && thread.unread.last_seen_id.as_deref().is_none_or(|seen| {
                    crate::unread::compare_ids(&msg.id, seen).is_none_or(|ord| ord.is_gt())
                })
            {
                thread.unread.unread_ids.insert(msg.id.clone());
                thread
                    .unread
                    .observe_mentions(std::slice::from_ref(msg), account_uin);
            }
        }
    }
    before
        != (
            thread.unread.unread_ids.len(),
            thread.unread.mention_ids.len(),
            thread.unread.marked_unread,
            thread.unread.last_seen_id.clone(),
        )
}

#[doc(hidden)]
pub fn format_typing_indicator_label(
    thread: &crate::chat::Thread,
    all_threads: &[crate::chat::Thread],
    typing_uid: &str,
) -> String {
    let name = if !thread.is_group {
        let tname = thread.name.trim();
        if !tname.is_empty() && crate::gui::is_displayable_sender_name(tname) {
            tname
        } else {
            "Người dùng"
        }
    } else {
        thread
            .presentation
            .members
            .iter()
            .find(|m| m.id == typing_uid && crate::gui::is_displayable_sender_name(&m.name))
            .map(|m| m.name.trim())
            .or_else(|| {
                all_threads
                    .iter()
                    .find(|t| {
                        !t.is_group
                            && t.id == typing_uid
                            && crate::gui::is_displayable_sender_name(&t.name)
                    })
                    .map(|t| t.name.trim())
            })
            .unwrap_or("Ai đó")
    };
    format!("{name} đang soạn tin")
}

/// Number of messages added per WinUI older-history pagination step.
pub const WINUI_MESSAGE_WINDOW_STEP: usize = 80;

/// Return `true` when the WinUI transcript still has older messages in memory or on the server.
pub fn can_load_older_messages(
    total_messages: usize,
    message_window: usize,
    history_start_reached: bool,
) -> bool {
    total_messages > 0
        && (total_messages > message_window.max(WINUI_MESSAGE_WINDOW_STEP)
            || !history_start_reached)
}

/// Next action for a WinUI "load older messages" click.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LoadOlderStep {
    pub next_window: usize,
    pub fetch_remote: bool,
    pub already_at_start: bool,
}

/// Plan whether a WinUI older-message click should widen the in-memory render window first
/// or fetch deeper history from SQLite/cloud.
pub fn plan_load_older_step(
    total_messages: usize,
    message_window: usize,
    history_start_reached: bool,
) -> LoadOlderStep {
    let cur = message_window.max(WINUI_MESSAGE_WINDOW_STEP);
    if total_messages > cur {
        LoadOlderStep {
            next_window: cur.saturating_add(WINUI_MESSAGE_WINDOW_STEP),
            fetch_remote: false,
            already_at_start: false,
        }
    } else if history_start_reached {
        LoadOlderStep {
            next_window: cur,
            fetch_remote: false,
            already_at_start: true,
        }
    } else {
        LoadOlderStep {
            next_window: cur.saturating_add(WINUI_MESSAGE_WINDOW_STEP),
            fetch_remote: true,
            already_at_start: false,
        }
    }
}
