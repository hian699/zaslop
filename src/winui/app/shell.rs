use super::*;
use crate::gui::windows_tray::{Action, Tray};
use std::io;
use std::os::windows::ffi::OsStrExt;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicUsize, Ordering};
use windows_sys::core::BOOL;
use windows_sys::Win32::{
    Foundation::{
        ERROR_FILE_NOT_FOUND, ERROR_PATH_NOT_FOUND, ERROR_SUCCESS, HWND, LPARAM, LRESULT,
        POINT, RECT, WPARAM,
    },
    Graphics::{
        Dwm::{DwmSetWindowAttribute, DWMWA_BORDER_COLOR, DWMWA_COLOR_NONE},
        Gdi::{ClientToScreen, ScreenToClient},
    },
    System::LibraryLoader::GetModuleHandleW,
    System::Registry::{
        RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW, HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_SZ,
    },
    System::Threading::{GetCurrentProcessId, GetCurrentThreadId},
    UI::{Shell::*, WindowsAndMessaging::*},
};

const WM_POINTERWHEEL: u32 = 0x024E;
/// Carries only the signed wheel delta in the high word of `wparam`.
const WM_APP_TRANSCRIPT_WHEEL: u32 = WM_APP + 0x21;
const WM_APP_MEDIA_WHEEL: u32 = WM_APP + 0x22;
const MK_CONTROL: usize = 0x0008;
const WHEEL_SUBCLASS_ID: usize = 2;
const MEDIA_WINDOW_SUBCLASS_ID: usize = 3;

const RUN_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
const RUN_VALUE: &str = "Zaslop";

fn wide_nul(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(Some(0)).collect()
}

fn autostart_result(status: u32) -> io::Result<bool> {
    match status {
        ERROR_SUCCESS => Ok(true),
        ERROR_FILE_NOT_FOUND | ERROR_PATH_NOT_FOUND => Ok(false),
        status => Err(io::Error::from_raw_os_error(status as i32)),
    }
}

pub(super) fn autostart_enabled() -> io::Result<bool> {
    let key = wide_nul(RUN_KEY);
    let name = wide_nul(RUN_VALUE);
    let mut size = 0;
    // SAFETY: Both strings are NUL-terminated; the call queries only the value's size.
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            key.as_ptr(),
            name.as_ptr(),
            RRF_RT_REG_SZ,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            &mut size,
        )
    };
    autostart_result(status)
}

pub(super) fn set_autostart(enabled: bool) -> io::Result<()> {
    let key = wide_nul(RUN_KEY);
    let name = wide_nul(RUN_VALUE);
    if !enabled {
        // SAFETY: Both strings are NUL-terminated and live throughout the call.
        let status = unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr()) };
        return autostart_result(status).map(|_| ());
    }

    let exe = std::env::current_exe()?;
    let data = std::env::current_dir()?;
    let mut command: Vec<u16> = "\"".encode_utf16().collect();
    command.extend(exe.as_os_str().encode_wide());
    command.extend("\" --gui --data-dir \"".encode_utf16());
    command.extend(data.as_os_str().encode_wide());
    let trailing_separators = command
        .iter()
        .rev()
        .take_while(|&&unit| unit == u16::from(b'\\'))
        .count();
    command.extend(std::iter::repeat_n(u16::from(b'\\'), trailing_separators));
    command.extend(wide_nul("\""));
    if command.len() > 261 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Startup command is too long",
        ));
    }
    // SAFETY: The NUL-terminated UTF-16 buffer is sized in bytes and is valid for this call.
    let status = unsafe {
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            key.as_ptr(),
            name.as_ptr(),
            REG_SZ,
            command.as_ptr().cast(),
            (command.len() * size_of::<u16>()) as u32,
        )
    };
    if status == ERROR_SUCCESS {
        Ok(())
    } else {
        Err(io::Error::from_raw_os_error(status as i32))
    }
}

pub(super) struct TranscriptWheelHookState {
    pub(super) main_hwnd: HWND,
    pub(super) transcript_ref: ElementRef<ScrollView>,
    pub(super) active: Rc<Cell<bool>>,
    pub(super) pointer_over: Rc<Cell<bool>>,
    pub(super) metrics: Rc<Cell<Option<ScrollViewMetrics>>>,
    pub(super) bounds: Rc<Cell<(f64, f64, f64, f64)>>,
    pub(super) window_size_dips: Rc<Cell<(f64, f64)>>,
    pub(super) target_y: Rc<Cell<Option<(f64, Instant)>>>,
    pub(super) last_scroll_at: Rc<Cell<Option<Instant>>>,
    pub(super) pin_to_latest: Rc<Cell<bool>>,
    pub(super) hover_mounted: Rc<Cell<bool>>,
    pub(super) scroll_speed: Rc<Cell<f32>>,
    pub(super) wake: LocalSender<Message>,
}

static SHARED_WHEEL_ACTIVE: AtomicBool = AtomicBool::new(false);
static SHARED_MAIN_HWND: AtomicUsize = AtomicUsize::new(0);
static SHARED_RECT_LEFT: AtomicI32 = AtomicI32::new(0);
static SHARED_RECT_TOP: AtomicI32 = AtomicI32::new(0);
static SHARED_RECT_RIGHT: AtomicI32 = AtomicI32::new(0);
static SHARED_RECT_BOTTOM: AtomicI32 = AtomicI32::new(0);

struct MediaWheelHookState {
    hwnd: HWND,
    active: Rc<Cell<bool>>,
    canvas_bounds_dips: Rc<Cell<(f64, f64, f64, f64)>>,
    window_size_dips: Rc<Cell<(f64, f64)>>,
    on_wheel: Box<dyn Fn(i16, f64, f64)>,
}

static MEDIA_WHEEL_ACTIVE: AtomicBool = AtomicBool::new(false);
static MEDIA_WHEEL_HWND: AtomicUsize = AtomicUsize::new(0);
static MEDIA_RECT_LEFT: AtomicI32 = AtomicI32::new(0);
static MEDIA_RECT_TOP: AtomicI32 = AtomicI32::new(0);
static MEDIA_RECT_RIGHT: AtomicI32 = AtomicI32::new(0);
static MEDIA_RECT_BOTTOM: AtomicI32 = AtomicI32::new(0);

thread_local! {
    static CLOSE_REQUESTED: Cell<bool> = const { Cell::new(false) };
    static ALLOW_CLOSE: Cell<bool> = const { Cell::new(false) };
    static SHELL_WAKE: std::cell::RefCell<Option<LocalSender<Message>>> =
        const { std::cell::RefCell::new(None) };
    static WHEEL_HOOK: Cell<HHOOK> = const { Cell::new(std::ptr::null_mut()) };
    static MEDIA_MOUSE_LL_HOOK: Cell<HHOOK> = const { Cell::new(std::ptr::null_mut()) };
    static WHEEL_STATE: std::cell::RefCell<Option<TranscriptWheelHookState>> =
        const { std::cell::RefCell::new(None) };
    static MEDIA_WHEEL_STATE: std::cell::RefCell<Option<MediaWheelHookState>> =
        const { std::cell::RefCell::new(None) };
    static SUBCLASSED_HWNDS: std::cell::RefCell<HashSet<usize>> =
        std::cell::RefCell::new(HashSet::new());
    static CHILD_HOOKS: std::cell::RefCell<HashMap<u32, usize>> =
        std::cell::RefCell::new(HashMap::new());
}

fn apply_window_chrome(hwnd: HWND) {
    let border_result = unsafe {
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_BORDER_COLOR as u32,
            (&DWMWA_COLOR_NONE as *const u32).cast(),
            size_of::<u32>() as u32,
        )
    };
    if border_result < 0 {
        crate::logger::log_error(
            "winui::shell",
            &format!("Could not suppress the DWM border: 0x{border_result:08x}"),
        );
    }
    unsafe {
        let instance = GetModuleHandleW(std::ptr::null());
        let big_icon = LoadImageW(
            instance,
            1_usize as windows_sys::core::PCWSTR,
            IMAGE_ICON,
            GetSystemMetrics(SM_CXICON),
            GetSystemMetrics(SM_CYICON),
            LR_DEFAULTCOLOR | LR_SHARED,
        );
        if !big_icon.is_null() {
            SendMessageW(hwnd, WM_SETICON, ICON_BIG as WPARAM, big_icon as LPARAM);
        }
        let small_icon = LoadImageW(
            instance,
            1_usize as windows_sys::core::PCWSTR,
            IMAGE_ICON,
            GetSystemMetrics(SM_CXSMICON),
            GetSystemMetrics(SM_CYSMICON),
            LR_DEFAULTCOLOR | LR_SHARED,
        );
        if !small_icon.is_null() {
            SendMessageW(hwnd, WM_SETICON, ICON_SMALL as WPARAM, small_icon as LPARAM);
        }
    }
}

pub(super) fn install_media_window_shell(
    hwnd_raw: usize,
    active: Rc<Cell<bool>>,
    canvas_bounds_dips: Rc<Cell<(f64, f64, f64, f64)>>,
    window_size_dips: Rc<Cell<(f64, f64)>>,
    on_wheel: impl Fn(i16, f64, f64) + 'static,
) {
    let hwnd = hwnd_raw as HWND;
    if hwnd.is_null() {
        return;
    }
    apply_window_chrome(hwnd);
    MEDIA_WHEEL_STATE.with(|slot| {
        *slot.borrow_mut() = Some(MediaWheelHookState {
            hwnd,
            active,
            canvas_bounds_dips,
            window_size_dips,
            on_wheel: Box::new(on_wheel),
        });
    });
    MEDIA_WHEEL_HWND.store(hwnd_raw, Ordering::Release);
    if MEDIA_MOUSE_LL_HOOK.with(Cell::get).is_null() {
        let instance = unsafe { GetModuleHandleW(std::ptr::null()) };
        let hook = unsafe {
            SetWindowsHookExW(WH_MOUSE_LL, Some(media_mouse_ll_hook), instance, 0)
        };
        if hook.is_null() {
            crate::logger::log_error("winui::shell", "Could not install media mouse wheel hook");
        } else {
            MEDIA_MOUSE_LL_HOOK.with(|cell| cell.set(hook));
        }
    }
    if WHEEL_HOOK.with(Cell::get).is_null() {
        let hook = unsafe {
            SetWindowsHookExW(
                WH_GETMESSAGE,
                Some(wheel_hook_proc),
                std::ptr::null_mut(),
                GetCurrentThreadId(),
            )
        };
        if !hook.is_null() {
            WHEEL_HOOK.with(|cell| cell.set(hook));
        }
    }
    unsafe {
        SetWindowSubclass(
            hwnd,
            Some(media_window_subclass_proc),
            MEDIA_WINDOW_SUBCLASS_ID,
            0,
        );
    }
    ensure_child_wheel_hooks_for(hwnd);
}

fn refresh_media_wheel_screen_bounds_from_state() {
    let snapshot = MEDIA_WHEEL_STATE.with(|slot| {
        slot.borrow().as_ref().map(|state| {
            (
                state.hwnd as usize,
                state.active.get(),
                state.canvas_bounds_dips.get(),
                state.window_size_dips.get(),
            )
        })
    });
    if let Some((hwnd_raw, active, canvas_bounds_dips, window_size_dips)) = snapshot {
        sync_media_wheel_screen_bounds(hwnd_raw, active, canvas_bounds_dips, window_size_dips);
    }
}

pub(super) fn ensure_media_window_wheel_ready(hwnd_raw: usize) {
    if hwnd_raw == 0 {
        return;
    }
    ensure_child_wheel_hooks_for(hwnd_raw as HWND);
    refresh_media_wheel_screen_bounds_from_state();
}

pub(super) fn sync_media_wheel_screen_bounds(
    hwnd_raw: usize,
    active: bool,
    canvas_bounds_dips: (f64, f64, f64, f64),
    window_size_dips: (f64, f64),
) {
    let hwnd = hwnd_raw as HWND;
    if hwnd.is_null() || !active || MEDIA_WHEEL_HWND.load(Ordering::Acquire) != hwnd_raw {
        MEDIA_WHEEL_ACTIVE.store(false, Ordering::Release);
        return;
    }
    ensure_child_wheel_hooks_for(hwnd);
    let (bl, bt, br, bb) = canvas_bounds_dips;
    let (win_w, win_h) = window_size_dips;
    if br <= bl || bb <= bt || win_w <= 0.0 || win_h <= 0.0 {
        MEDIA_WHEEL_ACTIVE.store(false, Ordering::Release);
        return;
    }
    let mut rect = RECT {
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
    };
    if unsafe { GetClientRect(hwnd, &mut rect) } == 0 {
        MEDIA_WHEEL_ACTIVE.store(false, Ordering::Release);
        return;
    }
    let cw = f64::from(rect.right - rect.left);
    let ch = f64::from(rect.bottom - rect.top);
    if cw <= 0.0 || ch <= 0.0 {
        MEDIA_WHEEL_ACTIVE.store(false, Ordering::Release);
        return;
    }
    let sx = cw / win_w;
    let sy = ch / win_h;
    let mut tl = POINT {
        x: (bl * sx).round() as i32,
        y: (bt * sy).round() as i32,
    };
    let mut br_pt = POINT {
        x: (br * sx).round() as i32,
        y: (bb * sy).round() as i32,
    };
    unsafe {
        ClientToScreen(hwnd, &mut tl);
        ClientToScreen(hwnd, &mut br_pt);
    }
    MEDIA_RECT_LEFT.store(tl.x, Ordering::Release);
    MEDIA_RECT_TOP.store(tl.y, Ordering::Release);
    MEDIA_RECT_RIGHT.store(br_pt.x, Ordering::Release);
    MEDIA_RECT_BOTTOM.store(br_pt.y, Ordering::Release);
    MEDIA_WHEEL_ACTIVE.store(br_pt.x > tl.x && br_pt.y > tl.y, Ordering::Release);
}

fn uninstall_media_mouse_ll_hook() {
    let hook = MEDIA_MOUSE_LL_HOOK.with(|cell| cell.replace(std::ptr::null_mut()));
    if !hook.is_null() {
        unsafe {
            UnhookWindowsHookEx(hook);
        }
    }
}

fn is_hwnd_within(target: HWND, root: HWND) -> bool {
    if target.is_null() || root.is_null() {
        return false;
    }
    target == root || unsafe { GetAncestor(target, GA_ROOT) } == root
}

pub(super) fn uninstall_media_window_shell(hwnd_raw: usize) {
    if hwnd_raw == 0 {
        return;
    }
    if MEDIA_WHEEL_HWND.load(Ordering::Acquire) == hwnd_raw {
        MEDIA_WHEEL_ACTIVE.store(false, Ordering::Release);
        MEDIA_WHEEL_HWND.store(0, Ordering::Release);
        MEDIA_WHEEL_STATE.with(|slot| {
            slot.borrow_mut().take();
        });
        uninstall_media_mouse_ll_hook();
    }
    let hwnd = hwnd_raw as HWND;
    unsafe {
        RemoveWindowSubclass(
            hwnd,
            Some(media_window_subclass_proc),
            MEDIA_WINDOW_SUBCLASS_ID,
        );
    }
}

fn uninstall_wheel_hook() {
    uninstall_media_mouse_ll_hook();
    SHARED_WHEEL_ACTIVE.store(false, Ordering::Release);
    SHARED_MAIN_HWND.store(0, Ordering::Release);
    WHEEL_STATE.with(|slot| {
        slot.borrow_mut().take();
    });
    let hook = WHEEL_HOOK.with(|cell| cell.replace(std::ptr::null_mut()));
    if !hook.is_null() {
        unsafe {
            UnhookWindowsHookEx(hook);
        }
    }
    CHILD_HOOKS.with(|hooks| {
        for (_, raw) in hooks.borrow_mut().drain() {
            let h = raw as HHOOK;
            if !h.is_null() {
                unsafe {
                    UnhookWindowsHookEx(h);
                }
            }
        }
    });
    SUBCLASSED_HWNDS.with(|set| {
        for raw in set.borrow_mut().drain() {
            let h = raw as HWND;
            if !h.is_null() {
                unsafe {
                    RemoveWindowSubclass(h, Some(child_wheel_subclass_proc), WHEEL_SUBCLASS_ID);
                }
            }
        }
    });
}

fn ensure_child_wheel_hooks_for(main_hwnd: HWND) {
    if main_hwnd.is_null() {
        return;
    }
    unsafe {
        EnumChildWindows(main_hwnd, Some(enum_child_wheel_proc), 0);
    }
}

unsafe extern "system" fn enum_child_wheel_proc(child: HWND, _: LPARAM) -> BOOL {
    if child.is_null() {
        return 1;
    }
    let mut pid: u32 = 0;
    let child_tid = unsafe { GetWindowThreadProcessId(child, &mut pid) };
    if pid != unsafe { GetCurrentProcessId() } {
        return 1;
    }
    let ui_tid = unsafe { GetCurrentThreadId() };
    if child_tid == ui_tid {
        let raw = child as usize;
        let is_new = SUBCLASSED_HWNDS.with(|set| set.borrow_mut().insert(raw));
        if is_new {
            let ok = unsafe {
                SetWindowSubclass(child, Some(child_wheel_subclass_proc), WHEEL_SUBCLASS_ID, 0)
            };
            if ok == 0 {
                SUBCLASSED_HWNDS.with(|set| {
                    set.borrow_mut().remove(&raw);
                });
            }
        }
    } else if child_tid != 0 {
        let already = CHILD_HOOKS.with(|hooks| hooks.borrow().contains_key(&child_tid));
        if !already {
            let hook = unsafe {
                SetWindowsHookExW(
                    WH_GETMESSAGE,
                    Some(input_thread_wheel_hook),
                    std::ptr::null_mut(),
                    child_tid,
                )
            };
            if !hook.is_null() {
                CHILD_HOOKS.with(|hooks| {
                    hooks.borrow_mut().insert(child_tid, hook as usize);
                });
            }
        }
    }
    1
}

pub(super) fn set_wake(sender: LocalSender<Message>) {
    SHELL_WAKE.with(|slot| {
        *slot.borrow_mut() = Some(sender);
    });
}

#[derive(Default)]
pub(super) struct Shell {
    hwnd: HWND,
    requested: bool,
    tray: Option<Tray>,
    toast: Option<toast::ToastManager>,
    quit_deadline: Option<Instant>,
    settings_flushed: bool,
}

impl Shell {
    pub(super) fn hwnd(&self) -> HWND {
        self.hwnd
    }

    pub(super) fn install(
        &mut self,
        hwnd: usize,
        wake: LocalSender<Message>,
        toast_completion: ComponentCompletion<Message>,
        mut wheel_state: TranscriptWheelHookState,
    ) {
        self.hwnd = hwnd as HWND;
        if self.hwnd.is_null() {
            return;
        }
        wheel_state.main_hwnd = self.hwnd;
        uninstall_wheel_hook();
        WHEEL_STATE.with(|slot| {
            *slot.borrow_mut() = Some(wheel_state);
        });
        let hook = unsafe {
            SetWindowsHookExW(
                WH_GETMESSAGE,
                Some(wheel_hook_proc),
                std::ptr::null_mut(),
                GetCurrentThreadId(),
            )
        };
        if hook.is_null() {
            WHEEL_STATE.with(|slot| {
                slot.borrow_mut().take();
            });
            crate::logger::log_error("winui::shell", "Could not install mouse wheel hook");
        } else {
            WHEEL_HOOK.with(|cell| cell.set(hook));
        }
        SHARED_MAIN_HWND.store(self.hwnd as usize, Ordering::Release);
        ensure_child_wheel_hooks_for(self.hwnd);
        apply_window_chrome(self.hwnd);
        unsafe {
            if SetWindowSubclass(self.hwnd, Some(window_callback), 1, 0) == 0 {
                crate::logger::log_error("winui::shell", "Could not install close handler");
            }
        }
        set_wake(wake.clone());
        match Tray::for_winui(
            self.hwnd,
            Some(Box::new(move || {
                let _ = wake.send(Message::ShellEvent);
            })),
        ) {
            Ok(tray) => self.tray = Some(tray),
            Err(error) => crate::logger::log_error("winui::tray", &error.to_string()),
        }
        self.toast = toast::ToastManager::install(Box::new(move || {
            let _ = toast_completion.clone().complete(Message::ShellEvent);
        }));
    }

    pub(super) fn quit_deadline(&self) -> Option<Instant> {
        self.quit_deadline
    }

    pub(super) fn is_requested(&self) -> bool {
        self.requested
    }

    pub(super) fn is_foreground(&self) -> bool {
        // SAFETY: GetForegroundWindow takes no parameters and returns a borrowed HWND.
        !self.hwnd.is_null() && self.hwnd == unsafe { GetForegroundWindow() }
    }

    pub(super) fn notify_toast(&mut self, request: toast::ToastRequest<'_>) -> bool {
        let title = request.title;
        let body = request.body;
        if self.toast.as_mut().is_some_and(|toast| toast.show(request)) {
            return true;
        }
        self.tray
            .as_ref()
            .is_some_and(|tray| tray.notify_with_title(title, body))
    }

    pub(super) fn notify(&mut self, title: &str, body: &str) -> bool {
        self.notify_toast(toast::ToastRequest {
            thread_id: None,
            is_group: false,
            title,
            subtitle: None,
            body,
            avatar_path: None,
            hero_image_path: None,
            allow_reply: false,
        })
    }

    pub(super) fn clear_thread_notifications(&self, thread_id: &str) {
        if let Some(toast) = &self.toast {
            toast.clear_group(thread_id);
        }
    }

    pub(super) fn ensure_child_wheel_hooks(&self) {
        ensure_child_wheel_hooks_for(self.hwnd);
    }

    pub(super) fn sync_wheel_screen_bounds(
        &self,
        active: bool,
        bounds_dips: (f64, f64, f64, f64),
        window_size_dips: (f64, f64),
    ) {
        if self.hwnd.is_null() || !active {
            SHARED_WHEEL_ACTIVE.store(false, Ordering::Release);
            return;
        }
        let (bl, bt, br, bb) = bounds_dips;
        let (win_w, win_h) = window_size_dips;
        if br <= bl || bb <= bt || win_w <= 0.0 || win_h <= 0.0 {
            SHARED_WHEEL_ACTIVE.store(false, Ordering::Release);
            return;
        }
        let mut rect = RECT {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        };
        if unsafe { GetClientRect(self.hwnd, &mut rect) } == 0 {
            SHARED_WHEEL_ACTIVE.store(false, Ordering::Release);
            return;
        }
        let cw = f64::from(rect.right - rect.left);
        let ch = f64::from(rect.bottom - rect.top);
        if cw <= 0.0 || ch <= 0.0 {
            SHARED_WHEEL_ACTIVE.store(false, Ordering::Release);
            return;
        }
        let sx = cw / win_w;
        let sy = ch / win_h;
        let mut tl = POINT {
            x: (bl * sx).round() as i32,
            y: (bt * sy).round() as i32,
        };
        let mut br_pt = POINT {
            x: (br * sx).round() as i32,
            y: (bb * sy).round() as i32,
        };
        unsafe {
            ClientToScreen(self.hwnd, &mut tl);
            ClientToScreen(self.hwnd, &mut br_pt);
        }
        SHARED_RECT_LEFT.store(tl.x, Ordering::Release);
        SHARED_RECT_TOP.store(tl.y, Ordering::Release);
        SHARED_RECT_RIGHT.store(br_pt.x, Ordering::Release);
        SHARED_RECT_BOTTOM.store(br_pt.y, Ordering::Release);
        SHARED_MAIN_HWND.store(self.hwnd as usize, Ordering::Release);
        SHARED_WHEEL_ACTIVE.store(br_pt.x > tl.x && br_pt.y > tl.y, Ordering::Release);
    }
}

impl WinUiApp {
    pub(super) fn tick_shell(&mut self, context: &ComponentContext<Self>) {
        if !self.shell.requested {
            self.shell.requested =
                context.run_window(|window| Message::ShellReady(window.as_raw() as usize));
        }
        let activate = crate::single_instance::take_show_request();
        let action = self.shell.tray.as_ref().and_then(Tray::take_action);
        match action {
            Some(Action::Quit) => self.begin_quit(),
            Some(Action::ExplorerRestarted) => {
                if let Some(tray) = &mut self.shell.tray {
                    if !tray.register() {
                        tray.unpark_window();
                        self.shell.tray = None;
                    }
                }
            }
            _ => {}
        }
        let mut toast_activate = false;
        let mut toast_open_thread: Option<String> = None;
        for toast_action in toast::take_actions() {
            match toast_action {
                crate::winui::ToastAction::OpenApp => {
                    toast_activate = true;
                }
                crate::winui::ToastAction::OpenThread { thread_id } => {
                    toast_activate = true;
                    toast_open_thread = Some(thread_id);
                }
                crate::winui::ToastAction::QuickReply {
                    thread_id,
                    is_group,
                    text,
                } => {
                    if self.app_locked || !self.is_logged_in || self.account_switch_in_flight {
                        toast_activate = true;
                    } else {
                        let resolved_group = self
                            .threads
                            .iter()
                            .find(|thread| thread.id == thread_id)
                            .map_or(is_group, |thread| thread.is_group);
                        let _ = Self::send_worker(WorkerCmd::SendMessage {
                            to_id: thread_id,
                            text,
                            is_group: resolved_group,
                        });
                    }
                }
            }
        }
        if (activate || action == Some(Action::Open) || toast_activate)
            && self.shell.quit_deadline.is_none()
        {
            if let Some(tray) = &mut self.shell.tray {
                tray.unpark_window();
            }
            // SAFETY: The HWND belongs to this live component. Restore a taskbar-minimized window.
            unsafe {
                if !self.shell.hwnd.is_null() && IsIconic(self.shell.hwnd) != 0 {
                    ShowWindow(self.shell.hwnd, SW_RESTORE);
                }
            }
            let _ = context.activate_window();
        }
        if let Some(thread_id) = toast_open_thread {
            if !self.app_locked
                && self.is_logged_in
                && !self.account_switch_in_flight
                && self.shell.quit_deadline.is_none()
            {
                self.social.workspace = social::Workspace::Chat;
                self.open_thread(thread_id);
            }
        }
        if CLOSE_REQUESTED.with(|requested| requested.replace(false))
            && self.shell.quit_deadline.is_none()
        {
            let parked = self.settings.winui_close_to_tray()
                && self
                    .shell
                    .tray
                    .as_mut()
                    .is_some_and(|tray| match tray.park_window() {
                        Ok(()) => true,
                        Err(error) => {
                            crate::logger::log_error("winui::tray", &error.to_string());
                            false
                        }
                    });
            if !parked {
                self.begin_quit();
            }
        }
        if let Some(deadline) = self.shell.quit_deadline {
            if self.shell.settings_flushed || Instant::now() >= deadline {
                ALLOW_CLOSE.with(|allow| allow.set(true));
                let _ = context.close_window();
            }
        }
    }

    pub(super) fn begin_quit(&mut self) {
        if self.shell.quit_deadline.is_some() {
            return;
        }
        self.close_media_window();
        Self::send_worker(WorkerCmd::EndCall);
        self.save_settings();
        self.shell.settings_flushed = !crate::gui::winui_bridge::flush_settings();
        self.shell.quit_deadline = Some(Instant::now() + Duration::from_secs(2));
    }

    pub(super) fn mark_settings_flushed(&mut self) {
        self.shell.settings_flushed = true;
    }
}

unsafe extern "system" fn window_callback(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    id: usize,
    _: usize,
) -> LRESULT {
    if message == WM_CLOSE && !ALLOW_CLOSE.with(Cell::get) {
        CLOSE_REQUESTED.with(|requested| requested.set(true));
        SHELL_WAKE.with(|wake| {
            if let Some(sender) = wake.borrow().as_ref() {
                let _ = sender.send(Message::ShellEvent);
            }
        });
        return 0;
    }
    if message == WM_MOUSEWHEEL || message == WM_POINTERWHEEL || message == WM_APP_TRANSCRIPT_WHEEL
    {
        if try_handle_transcript_wheel(hwnd, message, wparam, lparam) {
            return 0;
        }
    }
    if matches!(message, WM_PARENTNOTIFY | WM_ACTIVATE | WM_SHOWWINDOW) {
        ensure_child_wheel_hooks_for(hwnd);
        refresh_media_wheel_screen_bounds_from_state();
    } else if matches!(message, WM_MOVE | WM_SIZE | WM_WINDOWPOSCHANGED) {
        refresh_media_wheel_screen_bounds_from_state();
    }
    // SAFETY: This callback is installed on the window's UI thread. Forward all unhandled messages.
    unsafe {
        if message == WM_NCDESTROY {
            uninstall_wheel_hook();
            SHELL_WAKE.with(|wake| {
                wake.borrow_mut().take();
            });
            RemoveWindowSubclass(hwnd, Some(window_callback), id);
        }
        DefSubclassProc(hwnd, message, wparam, lparam)
    }
}

fn try_handle_transcript_wheel(hwnd: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> bool {
    let ctrl_down = message == WM_MOUSEWHEEL && (wparam & MK_CONTROL) != 0;
    let delta = ((wparam >> 16) & 0xFFFF) as u16 as i16;
    if ctrl_down || delta == 0 {
        return false;
    }
    let media_hwnd = MEDIA_WHEEL_HWND.load(Ordering::Acquire) as HWND;
    if !media_hwnd.is_null() {
        let pt = POINT {
            x: (lparam as u32 & 0xFFFF) as i16 as i32,
            y: ((lparam as u32 >> 16) & 0xFFFF) as i16 as i32,
        };
        let under = unsafe { WindowFromPoint(pt) };
        if is_hwnd_within(under, media_hwnd) {
            return false;
        }
    }
    WHEEL_STATE.with(|slot| {
        let guard = slot.borrow();
        let Some(state) = guard.as_ref() else {
            return false;
        };
        if state.main_hwnd.is_null() || !state.active.get() {
            return false;
        }
        if !is_hwnd_within(hwnd, state.main_hwnd) {
            return false;
        }
        let (bl, bt, br, bb) = state.bounds.get();
        let (win_w, win_h) = state.window_size_dips.get();
        let inside = if br > bl && bb > bt && win_w > 0.0 && win_h > 0.0 {
            let mut pt = POINT {
                x: (lparam as u32 & 0xFFFF) as i16 as i32,
                y: ((lparam as u32 >> 16) & 0xFFFF) as i16 as i32,
            };
            let mut rect = RECT {
                left: 0,
                top: 0,
                right: 0,
                bottom: 0,
            };
            let ok = unsafe {
                ScreenToClient(state.main_hwnd, &mut pt) != 0
                    && GetClientRect(state.main_hwnd, &mut rect) != 0
            };
            let cw = f64::from(rect.right - rect.left);
            let ch = f64::from(rect.bottom - rect.top);
            if ok && cw > 0.0 && ch > 0.0 {
                let dx = f64::from(pt.x) * (win_w / cw);
                let dy = f64::from(pt.y) * (win_h / ch);
                dx >= bl && dx <= br && dy >= bt && dy <= bb
            } else {
                state.pointer_over.get()
            }
        } else {
            state.pointer_over.get()
        };
        if !inside {
            return false;
        }
        let Some(metrics) = state.metrics.get() else {
            return false;
        };
        let mut wheel_lines: u32 = 3;
        let ok = unsafe {
            SystemParametersInfoW(
                SPI_GETWHEELSCROLLLINES,
                0,
                (&mut wheel_lines as *mut u32).cast(),
                0,
            )
        };
        if ok == 0 {
            wheel_lines = 3;
        }
        let now = Instant::now();
        let scroll_speed = state.scroll_speed.get();
        let Some((next_y, animate)) = crate::winui::compute_wheel_scroll_target_with_speed(
            metrics.viewport_height,
            metrics.extent_height,
            metrics.vertical_offset,
            delta,
            wheel_lines,
            state.target_y.get(),
            now,
            scroll_speed,
        ) else {
            return false;
        };
        if (next_y - metrics.vertical_offset).abs() <= 0.5
            && state
                .target_y
                .get()
                .is_none_or(|(y, _)| (y - next_y).abs() <= 0.5)
        {
            return true;
        }
        if state
            .transcript_ref
            .request_scroll_to(0.0, next_y, animate, |_| {})
        {
            let max_offset = (metrics.extent_height - metrics.viewport_height).max(0.0);
            if delta > 0 && next_y < max_offset - 16.0 {
                state.pin_to_latest.set(false);
            } else if delta < 0 && next_y >= max_offset - 16.0 {
                state.pin_to_latest.set(true);
            }
            state.target_y.set(Some((next_y, now)));
            state.last_scroll_at.set(Some(now));
            if state.hover_mounted.replace(false) {
                let _ = state.wake.send(Message::ClearHoveredMessageActions);
            }
            return true;
        }
        false
    })
}

fn try_handle_media_ll_wheel(delta: i16, screen_pt: POINT) -> bool {
    let media_hwnd = MEDIA_WHEEL_HWND.load(Ordering::Acquire) as HWND;
    if media_hwnd.is_null()
        || unsafe { IsWindowVisible(media_hwnd) == 0 || IsIconic(media_hwnd) != 0 }
    {
        return false;
    }
    let under = unsafe { WindowFromPoint(screen_pt) };
    if !is_hwnd_within(under, media_hwnd) {
        return false;
    }
    MEDIA_WHEEL_STATE.with(|slot| {
        let Ok(guard) = slot.try_borrow() else {
            return false;
        };
        let Some(state) = guard.as_ref() else {
            return false;
        };
        if state.hwnd != media_hwnd || !state.active.get() {
            return false;
        }
        let mut pt = screen_pt;
        let mut rect = RECT {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        };
        let ok = unsafe {
            ScreenToClient(media_hwnd, &mut pt) != 0 && GetClientRect(media_hwnd, &mut rect) != 0
        };
        if !ok {
            return false;
        }
        let Some((cx, cy)) = crate::winui::media_viewer_client_point_to_canvas(
            pt.x,
            pt.y,
            rect.right - rect.left,
            rect.bottom - rect.top,
            state.window_size_dips.get(),
            state.canvas_bounds_dips.get(),
        ) else {
            return false;
        };
        (state.on_wheel)(delta, cx, cy);
        true
    })
}

unsafe extern "system" fn media_mouse_ll_hook(
    code: i32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if code == HC_ACTION as i32 && wparam as u32 == WM_MOUSEWHEEL && lparam != 0 {
        let info = unsafe { &*(lparam as *const MSLLHOOKSTRUCT) };
        let delta = ((info.mouseData >> 16) & 0xFFFF) as u16 as i16;
        if delta != 0 && try_handle_media_ll_wheel(delta, info.pt) {
            return 1;
        }
    }
    unsafe { CallNextHookEx(std::ptr::null_mut(), code, wparam, lparam) }
}

fn try_handle_media_wheel(hwnd: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> bool {
    let delta = ((wparam >> 16) & 0xFFFF) as u16 as i16;
    if delta == 0 {
        return false;
    }
    MEDIA_WHEEL_STATE.with(|slot| {
        let Ok(guard) = slot.try_borrow() else {
            return false;
        };
        let Some(state) = guard.as_ref() else {
            return false;
        };
        if state.hwnd.is_null() || !state.active.get() {
            return false;
        }
        if !is_hwnd_within(hwnd, state.hwnd) && message != WM_APP_MEDIA_WHEEL {
            return false;
        }
        let mut pt = POINT {
            x: (lparam as u32 & 0xFFFF) as i16 as i32,
            y: ((lparam as u32 >> 16) & 0xFFFF) as i16 as i32,
        };
        let mut rect = RECT {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        };
        let ok = unsafe {
            ScreenToClient(state.hwnd, &mut pt) != 0 && GetClientRect(state.hwnd, &mut rect) != 0
        };
        if !ok {
            return false;
        }
        let Some((cx, cy)) = crate::winui::media_viewer_client_point_to_canvas(
            pt.x,
            pt.y,
            rect.right - rect.left,
            rect.bottom - rect.top,
            state.window_size_dips.get(),
            state.canvas_bounds_dips.get(),
        ) else {
            return false;
        };
        (state.on_wheel)(delta, cx, cy);
        true
    })
}

unsafe extern "system" fn media_window_subclass_proc(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    id: usize,
    _: usize,
) -> LRESULT {
    if (message == WM_MOUSEWHEEL || message == WM_POINTERWHEEL || message == WM_APP_MEDIA_WHEEL)
        && try_handle_media_wheel(hwnd, message, wparam, lparam)
    {
        return 0;
    }
    if matches!(message, WM_PARENTNOTIFY | WM_ACTIVATE | WM_SHOWWINDOW) {
        ensure_child_wheel_hooks_for(hwnd);
        refresh_media_wheel_screen_bounds_from_state();
    } else if matches!(message, WM_MOVE | WM_SIZE | WM_WINDOWPOSCHANGED) {
        refresh_media_wheel_screen_bounds_from_state();
    }
    if message == WM_NCDESTROY {
        let hwnd_raw = hwnd as usize;
        if MEDIA_WHEEL_HWND.load(Ordering::Acquire) == hwnd_raw {
            MEDIA_WHEEL_ACTIVE.store(false, Ordering::Release);
            MEDIA_WHEEL_HWND.store(0, Ordering::Release);
            MEDIA_WHEEL_STATE.with(|slot| {
                slot.borrow_mut().take();
            });
            uninstall_media_mouse_ll_hook();
        }
        unsafe {
            RemoveWindowSubclass(hwnd, Some(media_window_subclass_proc), id);
        }
    }
    unsafe { DefSubclassProc(hwnd, message, wparam, lparam) }
}

unsafe extern "system" fn child_wheel_subclass_proc(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    id: usize,
    _: usize,
) -> LRESULT {
    if (message == WM_MOUSEWHEEL || message == WM_POINTERWHEEL)
        && (try_handle_media_wheel(hwnd, message, wparam, lparam)
            || try_handle_transcript_wheel(hwnd, message, wparam, lparam))
    {
        return 0;
    }
    if message == WM_NCDESTROY {
        SUBCLASSED_HWNDS.with(|set| {
            set.borrow_mut().remove(&(hwnd as usize));
        });
        unsafe {
            RemoveWindowSubclass(hwnd, Some(child_wheel_subclass_proc), id);
        }
    }
    unsafe { DefSubclassProc(hwnd, message, wparam, lparam) }
}

unsafe extern "system" fn input_thread_wheel_hook(
    code: i32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if code == HC_ACTION as i32 && (wparam as u32 & PM_REMOVE) != 0 && lparam != 0 {
        let msg = unsafe { &mut *(lparam as *mut MSG) };
        if msg.message == WM_MOUSEWHEEL || msg.message == WM_POINTERWHEEL {
            let ctrl_down = msg.message == WM_MOUSEWHEEL && (msg.wParam & MK_CONTROL) != 0;
            let delta = ((msg.wParam >> 16) & 0xFFFF) as u16 as i16;
            if delta != 0 {
                let sx = (msg.lParam as u32 & 0xFFFF) as i16 as i32;
                let sy = ((msg.lParam as u32 >> 16) & 0xFFFF) as i16 as i32;
                let mut target_root = unsafe {
                    let under = WindowFromPoint(POINT { x: sx, y: sy });
                    if !under.is_null() {
                        GetAncestor(under, GA_ROOT)
                    } else {
                        std::ptr::null_mut()
                    }
                };
                if target_root.is_null() && !msg.hwnd.is_null() {
                    target_root = unsafe { GetAncestor(msg.hwnd, GA_ROOT) };
                }
                let media_hwnd = MEDIA_WHEEL_HWND.load(Ordering::Acquire) as HWND;
                let main_hwnd = SHARED_MAIN_HWND.load(Ordering::Acquire) as HWND;
                if !media_hwnd.is_null() && target_root == media_hwnd {
                    if MEDIA_WHEEL_ACTIVE.load(Ordering::Acquire) {
                        let left = MEDIA_RECT_LEFT.load(Ordering::Acquire);
                        let top = MEDIA_RECT_TOP.load(Ordering::Acquire);
                        let right = MEDIA_RECT_RIGHT.load(Ordering::Acquire);
                        let bottom = MEDIA_RECT_BOTTOM.load(Ordering::Acquire);
                        if sx >= left
                            && sx <= right
                            && sy >= top
                            && sy <= bottom
                            && unsafe {
                                PostMessageW(
                                    media_hwnd,
                                    WM_APP_MEDIA_WHEEL,
                                    msg.wParam & 0xFFFF_0000,
                                    msg.lParam,
                                ) != 0
                            }
                        {
                            msg.message = WM_NULL;
                        }
                    }
                } else if !ctrl_down
                    && !main_hwnd.is_null()
                    && target_root == main_hwnd
                    && SHARED_WHEEL_ACTIVE.load(Ordering::Acquire)
                {
                    let left = SHARED_RECT_LEFT.load(Ordering::Acquire);
                    let top = SHARED_RECT_TOP.load(Ordering::Acquire);
                    let right = SHARED_RECT_RIGHT.load(Ordering::Acquire);
                    let bottom = SHARED_RECT_BOTTOM.load(Ordering::Acquire);
                    if sx >= left
                        && sx <= right
                        && sy >= top
                        && sy <= bottom
                        && unsafe {
                            PostMessageW(
                                main_hwnd,
                                WM_APP_TRANSCRIPT_WHEEL,
                                msg.wParam & 0xFFFF_0000,
                                msg.lParam,
                            ) != 0
                        }
                    {
                        msg.message = WM_NULL;
                    }
                }
            }
        }
    }
    unsafe { CallNextHookEx(std::ptr::null_mut(), code, wparam, lparam) }
}

unsafe extern "system" fn wheel_hook_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 && (wparam as u32 & PM_REMOVE) != 0 && lparam != 0 {
        let msg = unsafe { &mut *(lparam as *mut MSG) };
        if (msg.message == WM_MOUSEWHEEL || msg.message == WM_POINTERWHEEL)
            && (try_handle_media_wheel(msg.hwnd, msg.message, msg.wParam, msg.lParam)
                || try_handle_transcript_wheel(msg.hwnd, msg.message, msg.wParam, msg.lParam))
        {
            msg.message = WM_NULL;
        }
    }
    unsafe { CallNextHookEx(std::ptr::null_mut(), code, wparam, lparam) }
}
