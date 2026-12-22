use super::assets::{self, ZaloIcon};
use super::*;
use crate::gui::winui_bridge as bridge;
use crate::storage_manager::{self, MediaCategory};
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicI32, AtomicU32, Ordering};
use std::sync::{Arc, OnceLock};
use windows::Win32::Foundation::RECT;
use windows::Win32::Graphics::Direct3D::{
    D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_WARP, D3D_FEATURE_LEVEL_10_0,
    D3D_FEATURE_LEVEL_10_1, D3D_FEATURE_LEVEL_11_0, D3D_FEATURE_LEVEL_11_1,
};
use windows::Win32::Graphics::Direct3D11::{
    D3D11CreateDevice, ID3D11Device, ID3D11Multithread, ID3D11Texture2D,
    D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_CREATE_DEVICE_FLAG,
    D3D11_CREATE_DEVICE_VIDEO_SUPPORT, D3D11_SDK_VERSION,
};
use windows::Win32::Graphics::Dxgi::Common::{
    DXGI_ALPHA_MODE_IGNORE, DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_SAMPLE_DESC,
};
use windows::Win32::Graphics::Dxgi::{
    IDXGIDevice, IDXGIFactory2, IDXGISwapChain1, IDXGISwapChain2, DXGI_MATRIX_3X2_F,
    DXGI_PRESENT, DXGI_SCALING_STRETCH, DXGI_SWAP_CHAIN_DESC1, DXGI_SWAP_CHAIN_FLAG,
    DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL, DXGI_USAGE_RENDER_TARGET_OUTPUT,
};
use windows::Win32::Media::MediaFoundation::{
    CLSID_MFMediaEngineClassFactory, IMFMediaEngine, IMFMediaEngineClassFactory,
    IMFMediaEngineNotify, IMFMediaEngineNotify_Impl, IMFDXGIDeviceManager,
    MFCreateAttributes, MFCreateDXGIDeviceManager, MFStartup, MFARGB,
    MFSTARTUP_NOSOCKET, MF_MEDIA_ENGINE_CALLBACK, MF_MEDIA_ENGINE_DXGI_MANAGER,
    MF_MEDIA_ENGINE_EVENT_BUFFERINGENDED, MF_MEDIA_ENGINE_EVENT_BUFFERINGSTARTED,
    MF_MEDIA_ENGINE_EVENT_CANPLAY, MF_MEDIA_ENGINE_EVENT_CANPLAYTHROUGH,
    MF_MEDIA_ENGINE_EVENT_ENDED, MF_MEDIA_ENGINE_EVENT_ERROR,
    MF_MEDIA_ENGINE_EVENT_FIRSTFRAMEREADY, MF_MEDIA_ENGINE_EVENT_LOADEDDATA,
    MF_MEDIA_ENGINE_EVENT_LOADEDMETADATA, MF_MEDIA_ENGINE_EVENT_PAUSE,
    MF_MEDIA_ENGINE_EVENT_PLAY, MF_MEDIA_ENGINE_EVENT_PLAYING, MF_MEDIA_ENGINE_EVENT_SEEKED,
    MF_MEDIA_ENGINE_EVENT_TIMEUPDATE, MF_MEDIA_ENGINE_EVENT_WAITING,
    MF_MEDIA_ENGINE_VIDEO_OUTPUT_FORMAT, MF_VERSION,
};
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};
use windows_core::{BSTR, IUnknown, Interface as _};
use windows_reactor::{
    Border, Brush, Button, ButtonStyle, Callback, Color, CornerRadius, ElementObservation,
    ElementRef, FontWeight, Grid, GridLength, HorizontalAlignment, InputSystemCursorShape,
    PointerEventInfo, ProgressRing, ResourceOverrides, RoutedCallback, Slider,
    StackPanel, SwapChainPanel, SwapChainPanelBinding, SwapChainPanelEvent, TextAlignment,
    TextBlock, TextWrapping, Thickness, VerticalAlignment, View,
};

const EVT_LOADED_META: u32 = 1 << 0;
const EVT_READY: u32 = 1 << 1;
const EVT_PLAY: u32 = 1 << 2;
const EVT_PAUSE: u32 = 1 << 3;
const EVT_ENDED: u32 = 1 << 4;
const EVT_TIME: u32 = 1 << 5;
const EVT_ERROR: u32 = 1 << 6;
const EVT_WAITING: u32 = 1 << 7;
const EVT_BUFFERED: u32 = 1 << 8;

static MF_INIT: OnceLock<Result<(), String>> = OnceLock::new();

fn ensure_mf_started() -> Result<(), String> {
    MF_INIT
        .get_or_init(|| {
            unsafe { MFStartup(MF_VERSION, MFSTARTUP_NOSOCKET) }.map_err(|err| err.to_string())
        })
        .clone()
}

#[windows_core::implement(IMFMediaEngineNotify)]
struct MediaEngineNotify {
    events: Arc<AtomicU32>,
    error_code: Arc<AtomicU32>,
    error_hr: Arc<AtomicI32>,
}

impl IMFMediaEngineNotify_Impl for MediaEngineNotify_Impl {
    fn EventNotify(&self, event: u32, param1: usize, param2: u32) -> windows_core::Result<()> {
        let bit = if event == MF_MEDIA_ENGINE_EVENT_LOADEDMETADATA.0 as u32 {
            EVT_LOADED_META
        } else if event == MF_MEDIA_ENGINE_EVENT_FIRSTFRAMEREADY.0 as u32
            || event == MF_MEDIA_ENGINE_EVENT_CANPLAY.0 as u32
            || event == MF_MEDIA_ENGINE_EVENT_LOADEDDATA.0 as u32
        {
            EVT_READY
        } else if event == MF_MEDIA_ENGINE_EVENT_PLAY.0 as u32
            || event == MF_MEDIA_ENGINE_EVENT_PLAYING.0 as u32
        {
            EVT_PLAY
        } else if event == MF_MEDIA_ENGINE_EVENT_PAUSE.0 as u32 {
            EVT_PAUSE
        } else if event == MF_MEDIA_ENGINE_EVENT_ENDED.0 as u32 {
            EVT_ENDED
        } else if event == MF_MEDIA_ENGINE_EVENT_TIMEUPDATE.0 as u32
            || event == MF_MEDIA_ENGINE_EVENT_SEEKED.0 as u32
        {
            EVT_TIME
        } else if event == MF_MEDIA_ENGINE_EVENT_ERROR.0 as u32 {
            self.error_code.store(param1 as u32, Ordering::Release);
            self.error_hr.store(param2 as i32, Ordering::Release);
            EVT_ERROR
        } else if event == MF_MEDIA_ENGINE_EVENT_WAITING.0 as u32
            || event == MF_MEDIA_ENGINE_EVENT_BUFFERINGSTARTED.0 as u32
        {
            EVT_WAITING
        } else if event == MF_MEDIA_ENGINE_EVENT_BUFFERINGENDED.0 as u32
            || event == MF_MEDIA_ENGINE_EVENT_CANPLAYTHROUGH.0 as u32
        {
            EVT_BUFFERED
        } else {
            0
        };
        if bit != 0 {
            self.events.fetch_or(bit, Ordering::Release);
        }
        Ok(())
    }
}

fn create_d3d11_device() -> Result<ID3D11Device, String> {
    let levels = [
        D3D_FEATURE_LEVEL_11_1,
        D3D_FEATURE_LEVEL_11_0,
        D3D_FEATURE_LEVEL_10_1,
        D3D_FEATURE_LEVEL_10_0,
    ];
    let attempts = [
        (
            D3D_DRIVER_TYPE_HARDWARE,
            D3D11_CREATE_DEVICE_BGRA_SUPPORT | D3D11_CREATE_DEVICE_VIDEO_SUPPORT,
        ),
        (D3D_DRIVER_TYPE_WARP, D3D11_CREATE_DEVICE_BGRA_SUPPORT),
    ];
    let mut last_err = String::from("Không thể tạo thiết bị Direct3D 11.");
    for (driver, flags) in attempts {
        let mut device = None;
        let res = unsafe {
            D3D11CreateDevice(
                None,
                driver,
                windows::Win32::Foundation::HMODULE::default(),
                D3D11_CREATE_DEVICE_FLAG(flags.0),
                Some(&levels),
                D3D11_SDK_VERSION,
                Some(&mut device),
                None,
                None,
            )
        };
        match res {
            Ok(()) => {
                if let Some(device) = device {
                    return Ok(device);
                }
            }
            Err(err) => {
                last_err = err.to_string();
            }
        }
    }
    Err(last_err)
}

fn apply_swap_chain_scale(
    swap_chain: &IDXGISwapChain1,
    scale_x: f32,
    scale_y: f32,
) -> Result<(), String> {
    let chain2: IDXGISwapChain2 = swap_chain.cast().map_err(|err| err.to_string())?;
    let sx = if scale_x.is_finite() {
        scale_x.max(0.25)
    } else {
        1.0
    };
    let sy = if scale_y.is_finite() {
        scale_y.max(0.25)
    } else {
        1.0
    };
    let matrix = DXGI_MATRIX_3X2_F {
        _11: 1.0 / sx,
        _12: 0.0,
        _21: 0.0,
        _22: 1.0 / sy,
        _31: 0.0,
        _32: 0.0,
    };
    unsafe { chain2.SetMatrixTransform(&matrix) }.map_err(|err| err.to_string())
}

fn swap_chain_to_reactor_unknown(
    swap_chain: &IDXGISwapChain1,
) -> Result<windows_core_101::IUnknown, String> {
    let unknown: IUnknown = swap_chain.cast().map_err(|err| err.to_string())?;
    let raw = unknown.into_raw();
    Ok(unsafe { <windows_core_101::IUnknown as windows_core_101::Interface>::from_raw(raw) })
}

struct NativePlayer {
    _device: ID3D11Device,
    _dxgi_manager: IMFDXGIDeviceManager,
    swap_chain: IDXGISwapChain1,
    engine: IMFMediaEngine,
    events: Arc<AtomicU32>,
    error_code: Arc<AtomicU32>,
    error_hr: Arc<AtomicI32>,
    surface_w: u32,
    surface_h: u32,
    scale_x: f32,
    scale_y: f32,
    video_w: u32,
    video_h: u32,
    has_frame: bool,
    needs_redraw: bool,
}

impl Drop for NativePlayer {
    fn drop(&mut self) {
        let _ = unsafe { self.engine.Shutdown() };
    }
}

impl NativePlayer {
    fn create(
        phys_w: u32,
        phys_h: u32,
        scale_x: f32,
        scale_y: f32,
        source: &str,
    ) -> Result<Self, String> {
        ensure_mf_started()?;
        let device = create_d3d11_device()?;
        if let Ok(multithread) = device.cast::<ID3D11Multithread>() {
            let _ = unsafe { multithread.SetMultithreadProtected(true) };
        }
        let mut reset_token = 0u32;
        let mut manager_opt: Option<IMFDXGIDeviceManager> = None;
        unsafe { MFCreateDXGIDeviceManager(&mut reset_token, &mut manager_opt) }
            .map_err(|err| err.to_string())?;
        let dxgi_manager = manager_opt
            .ok_or_else(|| "Không thể khởi tạo DXGI Device Manager.".to_owned())?;
        unsafe { dxgi_manager.ResetDevice(&device, reset_token) }
            .map_err(|err| err.to_string())?;

        let dxgi_device: IDXGIDevice = device.cast().map_err(|err| err.to_string())?;
        let adapter = unsafe { dxgi_device.GetAdapter() }.map_err(|err| err.to_string())?;
        let dxgi_factory: IDXGIFactory2 =
            unsafe { adapter.GetParent() }.map_err(|err| err.to_string())?;
        let desc = DXGI_SWAP_CHAIN_DESC1 {
            Width: phys_w.max(1),
            Height: phys_h.max(1),
            Format: DXGI_FORMAT_B8G8R8A8_UNORM,
            Stereo: false.into(),
            SampleDesc: DXGI_SAMPLE_DESC {
                Count: 1,
                Quality: 0,
            },
            BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
            BufferCount: 2,
            Scaling: DXGI_SCALING_STRETCH,
            SwapEffect: DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL,
            AlphaMode: DXGI_ALPHA_MODE_IGNORE,
            Flags: 0,
        };
        let swap_chain = unsafe { dxgi_factory.CreateSwapChainForComposition(&device, &desc, None) }
            .map_err(|err| err.to_string())?;
        let _ = apply_swap_chain_scale(&swap_chain, scale_x, scale_y);

        let events = Arc::new(AtomicU32::new(0));
        let error_code = Arc::new(AtomicU32::new(0));
        let error_hr = Arc::new(AtomicI32::new(0));
        let notify: IMFMediaEngineNotify = MediaEngineNotify {
            events: Arc::clone(&events),
            error_code: Arc::clone(&error_code),
            error_hr: Arc::clone(&error_hr),
        }
        .into();

        let mut attrs_opt = None;
        unsafe { MFCreateAttributes(&mut attrs_opt, 3) }.map_err(|err| err.to_string())?;
        let attrs = attrs_opt.ok_or_else(|| "Không thể tạo thuộc tính Media Foundation.".to_owned())?;
        unsafe {
            attrs
                .SetUnknown(&MF_MEDIA_ENGINE_CALLBACK, &notify)
                .map_err(|err| err.to_string())?;
            attrs
                .SetUnknown(&MF_MEDIA_ENGINE_DXGI_MANAGER, &dxgi_manager)
                .map_err(|err| err.to_string())?;
            attrs
                .SetUINT32(
                    &MF_MEDIA_ENGINE_VIDEO_OUTPUT_FORMAT,
                    DXGI_FORMAT_B8G8R8A8_UNORM.0 as u32,
                )
                .map_err(|err| err.to_string())?;
        }

        let class_factory: IMFMediaEngineClassFactory =
            unsafe { CoCreateInstance(&CLSID_MFMediaEngineClassFactory, None, CLSCTX_INPROC_SERVER) }
                .map_err(|err| err.to_string())?;
        let engine = unsafe { class_factory.CreateInstance(0, &attrs) }
            .map_err(|err| err.to_string())?;
        unsafe { engine.SetSource(&BSTR::from(source)) }.map_err(|err| err.to_string())?;
        let _ = unsafe { engine.Play() };

        Ok(Self {
            _device: device,
            _dxgi_manager: dxgi_manager,
            swap_chain,
            engine,
            events,
            error_code,
            error_hr,
            surface_w: phys_w.max(1),
            surface_h: phys_h.max(1),
            scale_x,
            scale_y,
            video_w: 0,
            video_h: 0,
            has_frame: false,
            needs_redraw: false,
        })
    }

    fn resize(&mut self, phys_w: u32, phys_h: u32, scale_x: f32, scale_y: f32) {
        let next_w = phys_w.max(1);
        let next_h = phys_h.max(1);
        let size_changed = next_w != self.surface_w || next_h != self.surface_h;
        let scale_changed =
            (scale_x - self.scale_x).abs() > 0.01 || (scale_y - self.scale_y).abs() > 0.01;
        if size_changed {
            if unsafe {
                self.swap_chain.ResizeBuffers(
                    2,
                    next_w,
                    next_h,
                    DXGI_FORMAT_B8G8R8A8_UNORM,
                    DXGI_SWAP_CHAIN_FLAG(0),
                )
            }
            .is_ok()
            {
                self.surface_w = next_w;
                self.surface_h = next_h;
                self.needs_redraw = true;
            }
        }
        if size_changed || scale_changed {
            self.scale_x = scale_x;
            self.scale_y = scale_y;
            let _ = apply_swap_chain_scale(&self.swap_chain, scale_x, scale_y);
        }
    }

    fn transfer_and_present(&mut self, sync_interval: u32) -> bool {
        let Ok(back_buffer) = (unsafe { self.swap_chain.GetBuffer::<ID3D11Texture2D>(0) }) else {
            return false;
        };
        if self.video_w == 0 || self.video_h == 0 {
            let mut vw = 0u32;
            let mut vh = 0u32;
            if unsafe { self.engine.GetNativeVideoSize(Some(&mut vw), Some(&mut vh)) }.is_ok()
                && vw > 0
                && vh > 0
            {
                self.video_w = vw;
                self.video_h = vh;
            }
        }
        let (left, top, right, bottom) = crate::winui::compute_video_letterbox_rect(
            self.video_w,
            self.video_h,
            self.surface_w,
            self.surface_h,
        );
        let dst = RECT {
            left,
            top,
            right,
            bottom,
        };
        let border = MFARGB {
            rgbBlue: 18,
            rgbGreen: 18,
            rgbRed: 18,
            rgbAlpha: 255,
        };
        let ok = unsafe { self.engine.TransferVideoFrame(&back_buffer, None, &dst, Some(&border)) }
            .is_ok();
        if ok {
            let _ = unsafe { self.swap_chain.Present(sync_interval, DXGI_PRESENT(0)) };
            self.has_frame = true;
            self.needs_redraw = false;
        }
        ok
    }
}

pub(crate) fn playback_url(msg: &ChatMessage) -> Option<String> {
    crate::winui::video_playback_url(msg)
}

/// Cache key for the video preview thumbnail decoded into `self.images`.
pub(super) fn thumb_key(msg: &ChatMessage) -> Option<String> {
    bridge::video_thumb_url(msg).map(|url| crate::gui::thumb_cache_key(&url))
}

fn cache_path(uin: &str, url: &str) -> PathBuf {
    storage_manager::media_account_dir(uin)
        .join(MediaCategory::Videos.folder_name())
        .join(crate::winui::video_cache_file_name(url))
}

pub(crate) fn cached_path_for_url(uin: &str, url: &str) -> Option<PathBuf> {
    if !media::web_url(url) {
        return None;
    }
    let path = cache_path(uin, url);
    std::fs::metadata(&path)
        .ok()
        .filter(|meta| meta.len() > 0)
        .map(|_| path)
}

pub(super) fn cached_path(uin: &str, msg: &ChatMessage) -> Option<PathBuf> {
    playback_url(msg).and_then(|url| cached_path_for_url(uin, &url))
}

pub(crate) fn file_url(path: &Path) -> Option<String> {
    crate::winui::video_file_url(path)
}

#[derive(Clone, PartialEq, Eq)]
pub(super) struct VideoFrame {
    pub(super) msg_id: String,
    pub(super) title: String,
    pub(super) remote_url: Option<String>,
    pub(super) cached_path: Option<PathBuf>,
    pub(super) cache_target: Option<PathBuf>,
}

pub(super) fn video_frame(uin: &str, msg: &ChatMessage) -> Option<VideoFrame> {
    let url = playback_url(msg)?;
    let target = media::web_url(&url).then(|| cache_path(uin, &url));
    let cached = target
        .as_ref()
        .filter(|path| std::fs::metadata(path).is_ok_and(|meta| meta.len() > 0))
        .cloned();
    let file_name = bridge::attachment_info(msg).map_or_else(
        || {
            let trimmed = msg.link_title.as_deref().map(str::trim).unwrap_or_default();
            if trimmed.is_empty() {
                "Video".to_owned()
            } else {
                trimmed.to_owned()
            }
        },
        |(_, name)| name,
    );
    let title = if file_name.trim().is_empty() {
        "Video".to_owned()
    } else {
        file_name
    };
    Some(VideoFrame {
        msg_id: msg.id.clone(),
        title,
        remote_url: Some(url),
        cached_path: cached,
        cache_target: target,
    })
}

pub(super) enum VideoUiSignal {
    None,
    Changed,
    NeedLocalFallback {
        msg_id: String,
        url: String,
        target: PathBuf,
    },
}

pub(super) struct VideoCore {
    frame: VideoFrame,
    panel: ElementRef<SwapChainPanel>,
    player: Option<NativePlayer>,
    panel_binding: Option<SwapChainPanelBinding>,
    surface_metrics: Option<(u32, u32, f32, f32)>,
    loading: bool,
    buffering: bool,
    paused: bool,
    ended: bool,
    muted: bool,
    current_time: f64,
    duration: f64,
    tried_local_fallback: bool,
    downloading_local: bool,
    error: Option<String>,
}

impl VideoCore {
    fn source_string(&self) -> Option<String> {
        if let Some(path) = &self.frame.cached_path {
            return Some(path.to_string_lossy().into_owned());
        }
        self.frame.remote_url.clone()
    }

    fn init_player(&mut self, phys_w: u32, phys_h: u32, scale_x: f32, scale_y: f32) -> bool {
        let Some(source) = self.source_string() else {
            self.error = Some("Không tìm thấy đường dẫn video để phát.".to_owned());
            self.loading = false;
            return true;
        };
        match NativePlayer::create(phys_w, phys_h, scale_x, scale_y, &source) {
            Ok(player) => {
                if let Ok(unknown) = swap_chain_to_reactor_unknown(&player.swap_chain) {
                    let _ = self.panel.request_set_swap_chain(unknown, |_| {});
                }
                let _ = unsafe { player.engine.SetMuted(self.muted) };
                self.player = Some(player);
                self.error = None;
                self.loading = true;
                self.buffering = false;
                true
            }
            Err(err) => {
                self.error = Some(err);
                self.loading = false;
                self.buffering = false;
                true
            }
        }
    }

    fn on_surface_event(&mut self, event: SwapChainPanelEvent) -> VideoUiSignal {
        match event {
            SwapChainPanelEvent::Metrics {
                binding,
                width,
                height,
                scale_x,
                scale_y,
            } => {
                if !width.is_finite() || !height.is_finite() || width < 2.0 || height < 2.0 {
                    return VideoUiSignal::None;
                }
                let sx = if scale_x.is_finite() {
                    scale_x.max(0.25)
                } else {
                    1.0
                };
                let sy = if scale_y.is_finite() {
                    scale_y.max(0.25)
                } else {
                    1.0
                };
                let phys_w = (width * f64::from(sx)).round().clamp(1.0, 4096.0) as u32;
                let phys_h = (height * f64::from(sy)).round().clamp(1.0, 4096.0) as u32;
                self.surface_metrics = Some((phys_w, phys_h, sx, sy));
                if self.player.is_none() && self.error.is_none() && !self.downloading_local {
                    self.panel_binding = Some(binding);
                    if self.init_player(phys_w, phys_h, sx, sy) {
                        return VideoUiSignal::Changed;
                    }
                    return VideoUiSignal::None;
                }
                if self.panel_binding != Some(binding) {
                    if let Some(player) = self.player.as_ref() {
                        if let Ok(unknown) = swap_chain_to_reactor_unknown(&player.swap_chain) {
                            let _ = self.panel.request_set_swap_chain(unknown, |_| {});
                        }
                    }
                    self.panel_binding = Some(binding);
                }
                if let Some(player) = self.player.as_mut() {
                    player.resize(phys_w, phys_h, sx, sy);
                }
                VideoUiSignal::None
            }
            SwapChainPanelEvent::Rendering => {
                let mut ui_changed = false;
                let (flags, err_code, err_hr, tick_ok, should_redraw, next_dur, next_time, next_paused, next_ended) = {
                    let Some(player) = self.player.as_mut() else {
                        return VideoUiSignal::None;
                    };
                    let flags = player.events.swap(0, Ordering::AcqRel);
                    let err_code = player.error_code.load(Ordering::Acquire);
                    let err_hr = player.error_hr.load(Ordering::Acquire);
                    let tick_ok = unsafe { player.engine.OnVideoStreamTick() }.is_ok();
                    let should_redraw = if tick_ok {
                        player.transfer_and_present(1)
                    } else if player.needs_redraw && player.has_frame {
                        player.transfer_and_present(0)
                    } else {
                        false
                    };
                    let raw_dur = unsafe { player.engine.GetDuration() };
                    let next_dur = if raw_dur.is_finite() && raw_dur > 0.0 {
                        raw_dur
                    } else {
                        0.0
                    };
                    let raw_time = unsafe { player.engine.GetCurrentTime() };
                    let next_time = if raw_time.is_finite() && raw_time >= 0.0 {
                        raw_time
                    } else {
                        0.0
                    };
                    let next_paused = unsafe { player.engine.IsPaused() }.as_bool();
                    let next_ended = unsafe { player.engine.IsEnded() }.as_bool();
                    (
                        flags,
                        err_code,
                        err_hr,
                        tick_ok,
                        should_redraw,
                        next_dur,
                        next_time,
                        next_paused,
                        next_ended,
                    )
                };
                if flags & EVT_ERROR != 0 {
                    if !self.tried_local_fallback && self.frame.cached_path.is_none() {
                        if let (Some(url), Some(target)) = (
                            self.frame.remote_url.clone(),
                            self.frame.cache_target.clone(),
                        ) {
                            self.player = None;
                            self.tried_local_fallback = true;
                            self.downloading_local = true;
                            self.loading = true;
                            self.buffering = false;
                            return VideoUiSignal::NeedLocalFallback {
                                msg_id: self.frame.msg_id.clone(),
                                url,
                                target,
                            };
                        }
                    }
                    self.player = None;
                    self.loading = false;
                    self.buffering = false;
                    self.error = Some(format!(
                        "Lỗi giải mã video (mã {err_code}, HRESULT 0x{:08x}).",
                        err_hr as u32
                    ));
                    return VideoUiSignal::Changed;
                }
                if (flags & (EVT_READY | EVT_LOADED_META) != 0 || tick_ok || should_redraw)
                    && self.loading
                {
                    self.loading = false;
                    ui_changed = true;
                }
                if flags & EVT_WAITING != 0 && !self.buffering && !self.loading {
                    self.buffering = true;
                    ui_changed = true;
                }
                if (flags & (EVT_BUFFERED | EVT_PLAY | EVT_READY) != 0 || tick_ok) && self.buffering {
                    self.buffering = false;
                    ui_changed = true;
                }
                if next_paused != self.paused {
                    self.paused = next_paused;
                    ui_changed = true;
                }
                if next_ended != self.ended {
                    self.ended = next_ended;
                    ui_changed = true;
                }
                if (next_dur - self.duration).abs() >= 0.25 {
                    self.duration = next_dur;
                    ui_changed = true;
                }
                if (next_time - self.current_time).abs() >= 0.25
                    || (next_ended && (next_time - self.current_time).abs() > 0.01)
                {
                    self.current_time = next_time;
                    ui_changed = true;
                }
                if ui_changed {
                    VideoUiSignal::Changed
                } else {
                    VideoUiSignal::None
                }
            }
        }
    }

    fn shutdown(&mut self) {
        self.player = None;
        let _ = self.panel.request_clear_swap_chain(|_| {});
    }
}

pub(super) struct VideoViewer {
    frame: VideoFrame,
    panel: ElementRef<SwapChainPanel>,
    core: Rc<RefCell<VideoCore>>,
    _observation: ElementObservation,
}

impl Drop for VideoViewer {
    fn drop(&mut self) {
        if let Ok(mut core) = self.core.try_borrow_mut() {
            core.shutdown();
        }
    }
}

impl VideoViewer {
    pub(super) fn new(frame: VideoFrame, on_signal: impl Fn(VideoUiSignal) + 'static) -> Self {
        let panel = ElementRef::<SwapChainPanel>::new();
        let core = Rc::new(RefCell::new(VideoCore {
            frame: frame.clone(),
            panel: panel.clone(),
            player: None,
            panel_binding: None,
            surface_metrics: None,
            loading: true,
            buffering: false,
            paused: false,
            ended: false,
            muted: false,
            current_time: 0.0,
            duration: 0.0,
            tried_local_fallback: false,
            downloading_local: false,
            error: None,
        }));
        let obs_core = Rc::clone(&core);
        let observation = panel.observe_surface(move |event| {
            let signal = if let Ok(mut guard) = obs_core.try_borrow_mut() {
                guard.on_surface_event(event)
            } else {
                VideoUiSignal::None
            };
            if !matches!(signal, VideoUiSignal::None) {
                on_signal(signal);
            }
        });
        Self {
            frame,
            panel,
            core,
            _observation: observation,
        }
    }

    pub(super) fn frame(&self) -> &VideoFrame {
        &self.frame
    }

    pub(super) fn finish_local_fallback(&mut self, result: Result<PathBuf, String>) {
        let Ok(mut core) = self.core.try_borrow_mut() else {
            return;
        };
        core.downloading_local = false;
        match result {
            Ok(path) => {
                core.frame.cached_path = Some(path.clone());
                self.frame.cached_path = Some(path);
                if let Some((phys_w, phys_h, sx, sy)) = core.surface_metrics {
                    core.init_player(phys_w, phys_h, sx, sy);
                }
            }
            Err(err) => {
                core.error = Some(err);
                core.loading = false;
                core.buffering = false;
            }
        }
    }

    pub(super) fn toggle_play_pause(&self) {
        let Ok(mut core) = self.core.try_borrow_mut() else {
            return;
        };
        let was_ended = core.ended;
        let Some(player) = core.player.as_mut() else {
            return;
        };
        if was_ended {
            let _ = unsafe { player.engine.SetCurrentTime(0.0) };
            let _ = unsafe { player.engine.Play() };
            player.needs_redraw = true;
            core.ended = false;
            core.paused = false;
        } else if unsafe { player.engine.IsPaused() }.as_bool() {
            let _ = unsafe { player.engine.Play() };
            core.paused = false;
        } else {
            let _ = unsafe { player.engine.Pause() };
            core.paused = true;
        }
    }

    pub(super) fn seek(&self, seconds: f64) {
        let Ok(mut core) = self.core.try_borrow_mut() else {
            return;
        };
        if !seconds.is_finite() || (seconds - core.current_time).abs() < 0.35 {
            return;
        }
        let target = seconds.clamp(0.0, core.duration.max(0.0));
        if let Some(player) = core.player.as_mut() {
            let _ = unsafe { player.engine.SetCurrentTime(target) };
            player.needs_redraw = true;
            core.current_time = target;
            core.ended = false;
        }
    }

    pub(super) fn toggle_mute(&self) {
        let Ok(mut core) = self.core.try_borrow_mut() else {
            return;
        };
        core.muted = !core.muted;
        if let Some(player) = core.player.as_ref() {
            let _ = unsafe { player.engine.SetMuted(core.muted) };
        }
    }

    pub(super) fn open_external(&self) {
        let target = self
            .frame
            .cached_path
            .as_deref()
            .and_then(|path| path.to_str())
            .or(self.frame.remote_url.as_deref());
        if let Some(url) = target {
            let _ = crate::gui::messages::open_external_url(url);
        }
    }

    pub(super) fn view(
        &self,
        on_toggle_play: Callback<()>,
        on_seek: Callback<f64>,
        on_toggle_mute: Callback<()>,
        on_open_external: Callback<()>,
    ) -> View {
        let (loading, buffering, paused, muted, current_time, duration, error) = self
            .core
            .try_borrow()
            .map(|c| {
                (
                    c.loading,
                    c.buffering,
                    c.paused,
                    c.muted,
                    c.current_time,
                    c.duration,
                    c.error.clone(),
                )
            })
            .unwrap_or((true, false, false, false, 0.0, 0.0, None));
        let bg = Color::rgb(18, 18, 18);
        let white = Color::rgb(245, 247, 250);
        let muted_fg = Color::rgb(176, 184, 196);
        let ctrl_res = ResourceOverrides::new()
            .set("ButtonBackground", Color::transparent())
            .set("ButtonBackgroundPointerOver", Color::argb(38, 255, 255, 255))
            .set("ButtonBackgroundPressed", Color::argb(58, 255, 255, 255))
            .set("ButtonBorderBrush", Color::transparent())
            .set("ButtonBorderBrushPointerOver", Color::transparent())
            .set("ButtonBorderBrushPressed", Color::transparent())
            .set("SubtleFillColorSecondary", Color::argb(38, 255, 255, 255))
            .set("SubtleFillColorTertiary", Color::argb(58, 255, 255, 255))
            .set("ControlCornerRadius", CornerRadius::uniform(18.0));

        let mut layers: Vec<View> = Vec::new();
        if error.is_none() {
            layers.push(
                SwapChainPanel::new()
                    .element_ref(&self.panel)
                    .horizontal_alignment(HorizontalAlignment::Stretch)
                    .vertical_alignment(VerticalAlignment::Stretch)
                    .into(),
            );
            let toggle_surface = on_toggle_play.clone();
            layers.push(
                Border::new()
                    .background(Brush::Solid(Color::transparent()))
                    .horizontal_alignment(HorizontalAlignment::Stretch)
                    .vertical_alignment(VerticalAlignment::Stretch)
                    .pointer_cursor(if loading {
                        InputSystemCursorShape::Arrow
                    } else {
                        InputSystemCursorShape::Hand
                    })
                    .on_pointer_pressed(RoutedCallback::new(move |info: PointerEventInfo| {
                        if info.is_left_button_pressed {
                            toggle_surface.call(());
                            return true;
                        }
                        false
                    }))
                    .into(),
            );
        }

        if (loading || buffering) && error.is_none() {
            let spinner_bg = if loading { bg } else { Color::transparent() };
            layers.push(
                Border::new()
                    .background(Brush::Solid(spinner_bg))
                    .horizontal_alignment(HorizontalAlignment::Stretch)
                    .vertical_alignment(VerticalAlignment::Stretch)
                    .is_hit_test_visible(false)
                    .content(
                        StackPanel::new()
                            .spacing(12.0)
                            .horizontal_alignment(HorizontalAlignment::Center)
                            .vertical_alignment(VerticalAlignment::Center)
                            .children((
                                ProgressRing::new()
                                    .width(34.0)
                                    .height(34.0)
                                    .is_active(true),
                                TextBlock::new()
                                    .text("Đang tải video...")
                                    .font_size(13.0)
                                    .foreground(Brush::Solid(muted_fg))
                                    .horizontal_alignment(HorizontalAlignment::Center),
                            )),
                    )
                    .into(),
            );
        }

        if let Some(err) = error.as_deref() {
            let detail = if err.trim().is_empty() {
                "Không thể phát video trong ứng dụng."
            } else {
                err
            };
            layers.push(
                Border::new()
                    .background(Brush::Solid(bg))
                    .horizontal_alignment(HorizontalAlignment::Stretch)
                    .vertical_alignment(VerticalAlignment::Stretch)
                    .content(
                        StackPanel::new()
                            .spacing(12.0)
                            .horizontal_alignment(HorizontalAlignment::Center)
                            .vertical_alignment(VerticalAlignment::Center)
                            .max_width(440.0)
                            .children((
                                Border::new()
                                    .horizontal_alignment(HorizontalAlignment::Center)
                                    .content(assets::file_badge_icon("video", "MP4", 56.0)),
                                TextBlock::new()
                                    .text("Không thể phát video trong ứng dụng.")
                                    .font_size(14.5)
                                    .font_weight(FontWeight::SEMI_BOLD)
                                    .foreground(Brush::Solid(white))
                                    .horizontal_alignment(HorizontalAlignment::Center),
                                TextBlock::new()
                                    .text(detail)
                                    .font_size(12.0)
                                    .foreground(Brush::Solid(muted_fg))
                                    .text_wrapping(TextWrapping::Wrap)
                                    .text_alignment(TextAlignment::Center)
                                    .horizontal_alignment(HorizontalAlignment::Center),
                                Button::new()
                                    .style(ButtonStyle::Accent)
                                    .horizontal_alignment(HorizontalAlignment::Center)
                                    .padding(Thickness::new(16.0, 8.0, 16.0, 8.0))
                                    .automation_name("Mở bằng ứng dụng mặc định")
                                    .on_click(on_open_external)
                                    .content("Mở bằng ứng dụng mặc định"),
                            )),
                    )
                    .into(),
            );
        } else if !loading {
            let slider_max = duration.max(1.0);
            let slider_val = current_time.clamp(0.0, slider_max);
            let bar = Border::new()
                .max_width(560.0)
                .margin(Thickness::new(24.0, 0.0, 24.0, 12.0))
                .padding(Thickness::new(10.0, 6.0, 10.0, 6.0))
                .corner_radius(22.0)
                .background(Brush::Solid(Color::argb(220, 24, 26, 30)))
                .border_brush(Brush::Solid(Color::argb(38, 255, 255, 255)))
                .border_thickness(1.0)
                .horizontal_alignment(HorizontalAlignment::Stretch)
                .vertical_alignment(VerticalAlignment::Bottom)
                .content(
                    Grid::new()
                        .columns([
                            GridLength::Auto,
                            GridLength::Auto,
                            GridLength::STAR,
                            GridLength::Auto,
                            GridLength::Auto,
                        ])
                        .column_spacing(10.0)
                        .min_width(240.0)
                        .children((
                            Button::new()
                                .grid_column(0)
                                .style(ButtonStyle::Subtle)
                                .resource_overrides(ctrl_res.clone())
                                .width(34.0)
                                .height(34.0)
                                .min_width(0.0)
                                .min_height(0.0)
                                .padding(Thickness::uniform(0.0))
                                .automation_name(if paused { "Phát" } else { "Tạm dừng" })
                                .on_click(on_toggle_play)
                                .content(assets::zalo_icon(
                                    if paused {
                                        ZaloIcon::PlayCircle
                                    } else {
                                        ZaloIcon::PauseCircle
                                    },
                                    white,
                                    22.0,
                                ))
                                .tooltip(if paused {
                                    "Phát (Space)"
                                } else {
                                    "Tạm dừng (Space)"
                                }),
                            TextBlock::new()
                                .grid_column(1)
                                .text(crate::winui::format_media_duration(current_time))
                                .font_size(12.0)
                                .foreground(Brush::Solid(white))
                                .vertical_alignment(VerticalAlignment::Center),
                            Slider::new()
                                .grid_column(2)
                                .minimum(0.0)
                                .maximum(slider_max)
                                .value(slider_val)
                                .step_frequency(0.25)
                                .is_enabled(duration > 0.0)
                                .vertical_alignment(VerticalAlignment::Center)
                                .automation_name("Vị trí phát video")
                                .on_value_changed(on_seek),
                            TextBlock::new()
                                .grid_column(3)
                                .text(crate::winui::format_media_duration(duration))
                                .font_size(12.0)
                                .foreground(Brush::Solid(muted_fg))
                                .vertical_alignment(VerticalAlignment::Center),
                            Button::new()
                                .grid_column(4)
                                .style(ButtonStyle::Subtle)
                                .resource_overrides(ctrl_res)
                                .width(34.0)
                                .height(34.0)
                                .min_width(0.0)
                                .min_height(0.0)
                                .padding(Thickness::uniform(0.0))
                                .automation_name(if muted { "Bật tiếng" } else { "Tắt tiếng" })
                                .on_click(on_toggle_mute)
                                .content(assets::zalo_icon(
                                    if muted {
                                        ZaloIcon::VolumeOff
                                    } else {
                                        ZaloIcon::VolumeOn
                                    },
                                    white,
                                    20.0,
                                ))
                                .tooltip(if muted {
                                    "Bật tiếng (M)"
                                } else {
                                    "Tắt tiếng (M)"
                                }),
                        )),
                );
            layers.push(bar.into());
        }

        Grid::new()
            .background(Brush::Solid(bg))
            .horizontal_alignment(HorizontalAlignment::Stretch)
            .vertical_alignment(VerticalAlignment::Stretch)
            .children(layers)
            .into()
    }
}

pub(super) fn download_video_to_cache(url: &str, target: &Path) -> Result<PathBuf, String> {
    if let Some(parent) = target.parent() {
        std::fs::create_dir_all(parent).map_err(|err| err.to_string())?;
    }
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|err| err.to_string())?;
    let bytes = rt.block_on(async {
        let client = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(60))
            .build()
            .map_err(|err| err.to_string())?;
        let resp = client.get(url).send().await.map_err(|err| err.to_string())?;
        if !resp.status().is_success() {
            return Err(format!("HTTP {}", resp.status()));
        }
        let body = resp.bytes().await.map_err(|err| err.to_string())?;
        if body.is_empty() {
            return Err("Dữ liệu video rỗng.".to_owned());
        }
        Ok::<_, String>(body)
    })?;
    let part = target.with_extension("mp4.part");
    std::fs::write(&part, &bytes).map_err(|err| err.to_string())?;
    if target.exists() {
        let _ = std::fs::remove_file(target);
    }
    std::fs::rename(&part, target).map_err(|err| {
        let _ = std::fs::remove_file(&part);
        err.to_string()
    })?;
    Ok(target.to_path_buf())
}
