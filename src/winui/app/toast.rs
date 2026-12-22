use std::collections::VecDeque;
use std::ffi::c_void;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};

use windows::Data::Xml::Dom::XmlDocument;
use windows::Foundation::{IPropertyValue, TypedEventHandler};
use windows::UI::Notifications::{
    ToastActivatedEventArgs, ToastNotification, ToastNotificationManager, ToastNotifier,
};
use windows::Win32::Foundation::{CLASS_E_NOAGGREGATION, E_POINTER};
use windows::Win32::System::Com::{
    CoRegisterClassObject, CoRevokeClassObject, IClassFactory, IClassFactory_Impl,
    CLSCTX_LOCAL_SERVER, REGCLS_MULTIPLEUSE,
};
use windows::Win32::UI::Notifications::{
    INotificationActivationCallback, INotificationActivationCallback_Impl,
    NOTIFICATION_USER_INPUT_DATA,
};
use windows::Win32::UI::Shell::SetCurrentProcessExplicitAppUserModelID;
use windows_core::{implement, Error, IInspectable, IUnknown, Interface, Ref, BOOL, GUID, HSTRING, PCWSTR};
use windows_sys::Win32::Foundation::ERROR_SUCCESS;
use windows_sys::Win32::System::Registry::{RegSetKeyValueW, HKEY_CURRENT_USER, REG_SZ};

use crate::winui::{build_toast_xml, parse_toast_activation, ToastAction, ToastPayload};

const AUMID: &str = "Zaslop.Desktop";
const CLSID_STR: &str = "{7E4C9A21-5B3E-4D1F-9A8C-3E6B1F2D8C4A}";
const ACTIVATOR_CLSID: GUID = GUID::from_u128(0x7E4C9A21_5B3E_4D1F_9A8C_3E6B1F2D8C4A);
const APP_ICON_PNG: &[u8] = include_bytes!("../../assets/app_icon.png");

type WakeFn = Box<dyn Fn() + Send + Sync>;

static PENDING_ACTIONS: OnceLock<Mutex<VecDeque<ToastAction>>> = OnceLock::new();
static SEEN_SEQS: OnceLock<Mutex<VecDeque<u64>>> = OnceLock::new();
static TOAST_WAKE: OnceLock<Mutex<Option<WakeFn>>> = OnceLock::new();
static NEXT_TOAST_SEQ: AtomicU64 = AtomicU64::new(1);

fn pending_actions() -> &'static Mutex<VecDeque<ToastAction>> {
    PENDING_ACTIONS.get_or_init(|| Mutex::new(VecDeque::new()))
}

fn seen_seqs() -> &'static Mutex<VecDeque<u64>> {
    SEEN_SEQS.get_or_init(|| Mutex::new(VecDeque::new()))
}

fn toast_wake() -> &'static Mutex<Option<WakeFn>> {
    TOAST_WAKE.get_or_init(|| Mutex::new(None))
}

fn enqueue_activation(args: &str, reply_text: Option<&str>) {
    let (seq, action) = parse_toast_activation(args, reply_text);
    if seq != 0 {
        if let Ok(mut seen) = seen_seqs().lock() {
            if seen.contains(&seq) {
                return;
            }
            if seen.len() >= 64 {
                seen.pop_front();
            }
            seen.push_back(seq);
        }
    }
    if let Ok(mut queue) = pending_actions().lock() {
        queue.push_back(action);
    }
    if let Ok(guard) = toast_wake().lock() {
        if let Some(wake) = guard.as_ref() {
            wake();
        }
    }
}

pub(super) fn take_actions() -> Vec<ToastAction> {
    let Ok(mut queue) = pending_actions().lock() else {
        return Vec::new();
    };
    queue.drain(..).collect()
}

pub(super) struct ToastRequest<'a> {
    pub(super) thread_id: Option<&'a str>,
    pub(super) is_group: bool,
    pub(super) title: &'a str,
    pub(super) subtitle: Option<&'a str>,
    pub(super) body: &'a str,
    pub(super) avatar_path: Option<&'a Path>,
    pub(super) hero_image_path: Option<&'a Path>,
    pub(super) allow_reply: bool,
}

#[implement(INotificationActivationCallback)]
struct ToastActivator;

impl INotificationActivationCallback_Impl for ToastActivator_Impl {
    fn Activate(
        &self,
        _appusermodelid: &PCWSTR,
        invokedargs: &PCWSTR,
        data: *const NOTIFICATION_USER_INPUT_DATA,
        count: u32,
    ) -> windows_core::Result<()> {
        let args = if invokedargs.is_null() {
            String::new()
        } else {
            unsafe { invokedargs.to_string() }.unwrap_or_default()
        };
        let mut reply: Option<String> = None;
        if !data.is_null() && count > 0 {
            let items = unsafe { std::slice::from_raw_parts(data, count as usize) };
            for item in items {
                let key = if item.Key.is_null() {
                    String::new()
                } else {
                    unsafe { item.Key.to_string() }.unwrap_or_default()
                };
                if key == "reply" && !item.Value.is_null() {
                    reply = unsafe { item.Value.to_string() }.ok();
                    break;
                }
            }
        }
        enqueue_activation(&args, reply.as_deref());
        Ok(())
    }
}

#[implement(IClassFactory)]
struct ToastActivatorFactory;

impl IClassFactory_Impl for ToastActivatorFactory_Impl {
    fn CreateInstance(
        &self,
        punkouter: Ref<IUnknown>,
        riid: *const GUID,
        ppvobject: *mut *mut c_void,
    ) -> windows_core::Result<()> {
        if ppvobject.is_null() || riid.is_null() {
            return Err(Error::from_hresult(E_POINTER));
        }
        unsafe {
            *ppvobject = std::ptr::null_mut();
        }
        if !punkouter.is_null() {
            return Err(Error::from_hresult(CLASS_E_NOAGGREGATION));
        }
        let obj: INotificationActivationCallback = ToastActivator.into();
        unsafe { obj.query(riid, ppvobject).ok() }
    }

    fn LockServer(&self, _flock: BOOL) -> windows_core::Result<()> {
        Ok(())
    }
}

pub(super) struct ToastManager {
    notifier: ToastNotifier,
    com_cookie: Option<u32>,
    recent: VecDeque<ToastNotification>,
}

impl Drop for ToastManager {
    fn drop(&mut self) {
        if let Some(cookie) = self.com_cookie.take() {
            unsafe {
                let _ = CoRevokeClassObject(cookie);
            }
        }
    }
}

impl ToastManager {
    pub(super) fn install(wake: WakeFn) -> Option<Self> {
        if let Ok(mut slot) = toast_wake().lock() {
            *slot = Some(wake);
        }
        let icon_path = ensure_app_icon_file();
        let aumid_wide = HSTRING::from(AUMID);
        if let Err(err) = unsafe { SetCurrentProcessExplicitAppUserModelID(&aumid_wide) } {
            crate::logger::log_error(
                "winui::toast",
                &format!("SetCurrentProcessExplicitAppUserModelID failed: {err}"),
            );
        }
        register_aumid_registry(icon_path.as_deref());
        let com_cookie = match register_activator_class() {
            Ok(cookie) => Some(cookie),
            Err(err) => {
                crate::logger::log_error(
                    "winui::toast",
                    &format!("Could not register toast COM activator: {err}"),
                );
                None
            }
        };
        match ToastNotificationManager::CreateToastNotifierWithId(&aumid_wide) {
            Ok(notifier) => Some(Self {
                notifier,
                com_cookie,
                recent: VecDeque::new(),
            }),
            Err(err) => {
                if let Some(cookie) = com_cookie {
                    unsafe {
                        let _ = CoRevokeClassObject(cookie);
                    }
                }
                crate::logger::log_error(
                    "winui::toast",
                    &format!("CreateToastNotifierWithId failed: {err}"),
                );
                None
            }
        }
    }

    pub(super) fn show(&mut self, request: ToastRequest<'_>) -> bool {
        let seq = NEXT_TOAST_SEQ.fetch_add(1, Ordering::Relaxed);
        let xml = build_toast_xml(&ToastPayload {
            seq,
            thread_id: request.thread_id,
            is_group: request.is_group,
            title: request.title,
            subtitle: request.subtitle,
            body: request.body,
            avatar_path: request.avatar_path,
            hero_image_path: request.hero_image_path,
            allow_reply: request.allow_reply,
        });
        let doc = match XmlDocument::new() {
            Ok(doc) => doc,
            Err(err) => {
                crate::logger::log_error("winui::toast", &format!("XmlDocument failed: {err}"));
                return false;
            }
        };
        if let Err(err) = doc.LoadXml(&HSTRING::from(xml)) {
            crate::logger::log_error("winui::toast", &format!("LoadXml failed: {err}"));
            return false;
        }
        let toast = match ToastNotification::CreateToastNotification(&doc) {
            Ok(toast) => toast,
            Err(err) => {
                crate::logger::log_error(
                    "winui::toast",
                    &format!("CreateToastNotification failed: {err}"),
                );
                return false;
            }
        };
        let _ = toast.SetTag(&HSTRING::from(format!("m{seq}")));
        let group = sanitize_toast_group(request.thread_id.unwrap_or("general"));
        let _ = toast.SetGroup(&HSTRING::from(group));
        let handler = TypedEventHandler::<ToastNotification, IInspectable>::new(
            move |_sender, args| {
                if let Some(activated) = args
                    .as_ref()
                    .and_then(|obj| obj.cast::<ToastActivatedEventArgs>().ok())
                {
                    let invoked = activated
                        .Arguments()
                        .map(|s| s.to_string_lossy())
                        .unwrap_or_default();
                    let reply = activated.UserInput().ok().and_then(|inputs| {
                        let value = inputs.Lookup(&HSTRING::from("reply")).ok()?;
                        let prop = value.cast::<IPropertyValue>().ok()?;
                        prop.GetString().ok().map(|s| s.to_string_lossy())
                    });
                    enqueue_activation(&invoked, reply.as_deref());
                }
                Ok(())
            },
        );
        let _ = toast.Activated(&handler);
        match self.notifier.Show(&toast) {
            Ok(()) => {
                if self.recent.len() >= 16 {
                    self.recent.pop_front();
                }
                self.recent.push_back(toast);
                true
            }
            Err(err) => {
                crate::logger::log_error("winui::toast", &format!("Toast show failed: {err}"));
                false
            }
        }
    }

    pub(super) fn clear_group(&self, thread_id: &str) {
        let group = sanitize_toast_group(thread_id);
        if let Ok(history) = ToastNotificationManager::History() {
            let _ = history.RemoveGroupWithId(&HSTRING::from(group), &HSTRING::from(AUMID));
        }
    }
}

fn sanitize_toast_group(raw: &str) -> String {
    let cleaned: String = raw
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.'))
        .take(64)
        .collect();
    if cleaned.is_empty() {
        "general".to_owned()
    } else {
        cleaned
    }
}

fn register_activator_class() -> windows_core::Result<u32> {
    let factory: IClassFactory = ToastActivatorFactory.into();
    let unknown: IUnknown = factory.cast()?;
    unsafe {
        CoRegisterClassObject(
            &ACTIVATOR_CLSID,
            &unknown,
            CLSCTX_LOCAL_SERVER,
            REGCLS_MULTIPLEUSE,
        )
    }
}

fn wide_nul(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(Some(0)).collect()
}

fn set_hkcu_sz(subkey: &str, name: Option<&str>, value: &str) -> bool {
    let key_w = wide_nul(subkey);
    let name_w = name.map(wide_nul);
    let val_w = wide_nul(value);
    let name_ptr = name_w
        .as_ref()
        .map_or(std::ptr::null(), |buf| buf.as_ptr());
    let status = unsafe {
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            key_w.as_ptr(),
            name_ptr,
            REG_SZ,
            val_w.as_ptr().cast(),
            (val_w.len() * size_of::<u16>()) as u32,
        )
    };
    status == ERROR_SUCCESS
}

fn strip_verbatim(raw: &str) -> String {
    if let Some(rest) = raw.strip_prefix(r"\\?\UNC\") {
        format!(r"\\{rest}")
    } else if let Some(rest) = raw.strip_prefix(r"\\?\") {
        rest.to_owned()
    } else {
        raw.to_owned()
    }
}

fn ensure_app_icon_file() -> Option<String> {
    let dir = crate::account_manager::ensure_media_cache_dir();
    let path = dir.join("zaslop_app_icon.png");
    let needs_write = match std::fs::metadata(&path) {
        Ok(meta) => meta.len() != APP_ICON_PNG.len() as u64,
        Err(_) => true,
    };
    if needs_write && std::fs::write(&path, APP_ICON_PNG).is_err() {
        return None;
    }
    let resolved = std::fs::canonicalize(&path).unwrap_or(path);
    resolved.to_str().map(strip_verbatim)
}

fn register_aumid_registry(icon_path: Option<&str>) {
    let aumid_key = format!(r"Software\Classes\AppUserModelId\{AUMID}");
    if !set_hkcu_sz(&aumid_key, Some("DisplayName"), "Zaslop") {
        crate::logger::log_error("winui::toast", "Failed to write AUMID DisplayName");
    }
    let _ = set_hkcu_sz(&aumid_key, Some("IconBackgroundColor"), "0");
    if let Some(icon) = icon_path {
        let _ = set_hkcu_sz(&aumid_key, Some("IconUri"), icon);
    }
    if !set_hkcu_sz(&aumid_key, Some("CustomActivator"), CLSID_STR) {
        crate::logger::log_error("winui::toast", "Failed to write AUMID CustomActivator");
    }
    if let Ok(exe) = std::env::current_exe() {
        let exe_clean = exe
            .to_str()
            .map(strip_verbatim)
            .unwrap_or_else(|| exe.to_string_lossy().into_owned());
        let server_key = format!(r"Software\Classes\CLSID\{CLSID_STR}\LocalServer32");
        let command = format!("\"{exe_clean}\" --toast-activated");
        if !set_hkcu_sz(&server_key, None, &command) {
            crate::logger::log_error("winui::toast", "Failed to write LocalServer32 key");
        }
    }
}
