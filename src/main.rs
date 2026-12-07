#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod auth;
mod autostart;
mod icons;
mod installer;
mod laliga;
mod local_llm;
mod news;
mod providers;
mod render;
mod sync;
mod theme;
mod updater;

use chrono::{DateTime, Utc};
use laliga::LaLigaStatus;
use local_llm::{LocalLlmPhase, LocalLlmStatus, LocalLlmTracker};
use news::NewsItem;
use providers::{AppConfig, DataSource, DockPosition, ThemeMode};
use render::{BarHoverZone, D2dRenderer, DCompBarSurface, HitAction, HitBox};
use std::cell::RefCell;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{
    CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE, HINSTANCE, HWND, LPARAM, LRESULT,
    POINT, RECT, WPARAM,
};
use windows::Win32::Graphics::Dwm::{
    DWMWA_USE_IMMERSIVE_DARK_MODE, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND,
    DwmExtendFrameIntoClientArea, DwmSetWindowAttribute,
};
use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTOPRIMARY, MONITORINFO, MonitorFromWindow};
use windows::Win32::UI::Controls::MARGINS;
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize};
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
use windows::Win32::System::Threading::{CreateMutexW, GetCurrentProcess};
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForWindow, SetProcessDpiAwarenessContext,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent,
};
use windows::Win32::UI::Shell::{
    NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW, Shell_NotifyIconW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyIcon, DestroyMenu,
    DestroyWindow, DispatchMessageW, FindWindowW, GetClientRect, GetCursorPos, GetMessageW,
    GetParent, GetWindowRect, HICON, HWND_TOP, HWND_TOPMOST, IDC_ARROW, IDC_HAND, IsWindowVisible,
    KillTimer, LoadCursorW, MF_SEPARATOR, MF_STRING, MSG, PostMessageW, PostQuitMessage,
    RegisterClassW, SW_HIDE, SW_SHOWNOACTIVATE, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
    SWP_SHOWWINDOW, SetCursor, SetForegroundWindow, SetParent, SetTimer, SetWindowPos, ShowWindow,
    TPM_BOTTOMALIGN, TPM_LEFTALIGN, TrackPopupMenu, TranslateMessage, WM_APP, WM_COMMAND,
    WM_DESTROY, WM_LBUTTONUP, WM_MBUTTONUP, WM_MOUSEMOVE, WM_RBUTTONUP, WM_SETCURSOR, WM_TIMER,
    WNDCLASSW, WS_CHILD, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_NOREDIRECTIONBITMAP,
    WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};
use windows::core::{PCWSTR, s, w};

const FLYOUT_W: f32 = 332.0;
const TASKBAR_INSET: f32 = 10.0;

const WM_TRAY: u32 = WM_APP + 1;
const WM_SYNC_DONE: u32 = WM_APP + 2;
const WM_NEWS_DONE: u32 = WM_APP + 3;
const WM_UPDATE_READY: u32 = WM_APP + 4;
const WM_LALIGA_DONE: u32 = WM_APP + 5;
const WM_WARP_DONE: u32 = WM_APP + 6;
const WM_LOCAL_LLM_DONE: u32 = WM_APP + 7;
const WM_LOCAL_LLM_ACTION_DONE: u32 = WM_APP + 8;

const CMD_SETTINGS: usize = 1001;
const CMD_SYNC: usize = 1002;
const CMD_QUIT: usize = 1003;
const CMD_TOGGLE_LLM: usize = 1004;

const TIMER_ZORDER: usize = 1;
const TIMER_HOVER_CLOSE: usize = 2;
const TIMER_THEME: usize = 3;
const TIMER_TICK: usize = 4;
const TIMER_UPDATE_INIT: usize = 5;
const TIMER_UPDATE_PERIODIC: usize = 6;
const TIMER_WARP: usize = 7;
const TIMER_LOCAL_LLM: usize = 8;
const TIMER_ANIM: usize = 9;

struct SyncResult {
    config: AppConfig,
    now: DateTime<Utc>,
}

struct App {
    renderer: D2dRenderer,
    dcomp_bar: Option<DCompBarSurface>,
    dcomp_flyout: Option<DCompBarSurface>,
    bar_hwnd: HWND,
    notch_hwnd: HWND,
    flyout_hwnd: HWND,
    tray_icon: Option<HICON>,
    config: AppConfig,
    config_path: PathBuf,
    now: DateTime<Utc>,
    sys_theme: theme::SystemTheme,
    autostart: bool,
    bar_hover_zone: BarHoverZone,
    flyout_hovered: bool,
    pinned: bool,
    settings_open: bool,
    syncing: bool,
    update_notice: Option<updater::UpdateNotice>,
    settings_error: Option<String>,
    hover_pt: Option<(f32, f32)>,
    hits: Vec<HitBox>,
    last_sync_start: Instant,
    last_news_fetch: Instant,
    last_laliga_fetch: Instant,
    laliga_status: LaLigaStatus,
    pending_laliga: Arc<Mutex<Option<LaLigaStatus>>>,
    pending_warp: Arc<Mutex<Option<(bool, bool)>>>,
    warp_polling: Arc<std::sync::atomic::AtomicBool>,
    local_llm_status: LocalLlmStatus,
    local_llm_tracker: Arc<Mutex<LocalLlmTracker>>,
    pending_local_llm: Arc<Mutex<Option<LocalLlmStatus>>>,
    local_llm_polling: Arc<std::sync::atomic::AtomicBool>,
    pending_llm_action: Arc<Mutex<Option<Result<bool, String>>>>,
    llm_transition_started: Option<Instant>,
    anim_phase: f32,
    anim_running: bool,
    news_queue: Vec<NewsItem>,
    pending_news: Arc<Mutex<Option<Vec<NewsItem>>>>,
    pending_sync: Arc<Mutex<Option<SyncResult>>>,
}

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
}

fn with_app<R>(f: impl FnOnce(&mut App) -> R) -> Option<R> {
    APP.with(|cell| cell.try_borrow_mut().ok()?.as_mut().map(f))
}

fn trim_working_set() {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn SetProcessWorkingSetSize(process: HANDLE, min: usize, max: usize) -> i32;
    }
    unsafe {
        let _ = SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX);
    }
}

fn apply_dwm_glass(hwnd: HWND, dark: bool) {
    #[repr(C)]
    struct AccentPolicy {
        accent_state: u32,
        accent_flags: u32,
        gradient_color: u32,
        animation_id: u32,
    }
    #[repr(C)]
    struct WindowCompositionAttribData {
        attrib: u32,
        pv_data: *mut core::ffi::c_void,
        cb_data: usize,
    }
    type SetWcaFn = unsafe extern "system" fn(HWND, *mut WindowCompositionAttribData) -> i32;

    unsafe {
        let margins = MARGINS {
            cxLeftWidth: -1,
            cxRightWidth: -1,
            cyTopHeight: -1,
            cyBottomHeight: -1,
        };
        let _ = DwmExtendFrameIntoClientArea(hwnd, &margins);
        let dark_val: i32 = if dark { 1 } else { 0 };
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            (&dark_val as *const i32).cast(),
            std::mem::size_of::<i32>() as u32,
        );
        let corner = DWMWCP_ROUND;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            &corner as *const _ as *const core::ffi::c_void,
            std::mem::size_of_val(&corner) as u32,
        );

        // Resolve SetWindowCompositionAttribute dynamically from user32.dll
        if let Ok(hmod) = GetModuleHandleW(w!("user32.dll")) {
            if let Some(proc_fn) = GetProcAddress(hmod, s!("SetWindowCompositionAttribute")) {
                let set_wca: SetWcaFn = std::mem::transmute(proc_fn);
                let mut policy = AccentPolicy {
                    accent_state: 4, // ACCENT_ENABLE_ACRYLICBLURBEHIND
                    accent_flags: 2,
                    gradient_color: if dark { 0x66161414 } else { 0x88F6F4F4 },
                    animation_id: 0,
                };
                let mut data = WindowCompositionAttribData {
                    attrib: 19, // WCA_ACCENT_POLICY
                    pv_data: (&mut policy as *mut AccentPolicy).cast(),
                    cb_data: std::mem::size_of::<AccentPolicy>(),
                };
                set_wca(hwnd, &mut data);
            }
        }
    }
}

fn find_shell_tray() -> Option<HWND> {
    unsafe {
        let hwnd = FindWindowW(w!("Shell_TrayWnd"), PCWSTR::null()).ok()?;
        if hwnd.0.is_null() { None } else { Some(hwnd) }
    }
}

fn window_dpi(hwnd: HWND) -> f32 {
    unsafe {
        let d = GetDpiForWindow(hwnd);
        if d == 0 { 96.0 } else { d as f32 }
    }
}

fn primary_monitor_rects(hwnd: HWND) -> (RECT, RECT) {
    unsafe {
        let hmon = MonitorFromWindow(hwnd, MONITOR_DEFAULTTOPRIMARY);
        let mut mi = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if GetMonitorInfoW(hmon, &mut mi).as_bool() {
            return (mi.rcMonitor, mi.rcWork);
        }
    }
    let fallback = RECT { left: 0, top: 0, right: 1920, bottom: 1080 };
    (fallback, fallback)
}

fn tray_rect(fallback_hwnd: HWND) -> RECT {
    unsafe {
        if let Ok(tray) = FindWindowW(w!("Shell_TrayWnd"), PCWSTR::null()) {
            if !tray.0.is_null() {
                let mut rc = RECT::default();
                if GetWindowRect(tray, &mut rc).is_ok() && rc.right > rc.left && rc.bottom > rc.top {
                    return rc;
                }
            }
        }
    }
    let (mon, _) = primary_monitor_rects(fallback_hwnd);
    RECT { left: mon.left, top: mon.bottom - 48, right: mon.right, bottom: mon.bottom }
}

impl App {
    fn is_light_apps(&self) -> bool {
        match self.config.theme_mode {
            ThemeMode::Auto => self.sys_theme.apps_light,
            ThemeMode::Dark => false,
            ThemeMode::Light => true,
        }
    }

    fn is_light_bar(&self) -> bool {
        if self.config.dock_position == DockPosition::Taskbar {
            return self.sys_theme.taskbar_light;
        }
        match self.config.theme_mode {
            ThemeMode::Auto => self.sys_theme.taskbar_light,
            ThemeMode::Dark => false,
            ThemeMode::Light => true,
        }
    }

    fn current_news(&self) -> Option<&NewsItem> {
        if self.config.show_news {
            self.news_queue.first()
        } else {
            None
        }
    }

    fn is_showing_update_bubble(&self) -> bool {
        self.update_notice.is_some()
            && !self.settings_open
            && !self.pinned
            && !matches!(self.bar_hover_zone, BarHoverZone::Quotas | BarHoverZone::LocalLlm)
    }

    fn is_flyout_open(&self) -> bool {
        matches!(self.bar_hover_zone, BarHoverZone::Quotas | BarHoverZone::LocalLlm)
            || self.flyout_hovered
            || self.pinned
            || self.settings_open
            || self.update_notice.is_some()
    }

    fn paint_bar(&mut self) {
        if self.config.dock_position == DockPosition::Taskbar {
            let dpi = window_dpi(self.bar_hwnd);
            let scale = (dpi / 96.0).max(1.0);
            let layout = self.renderer.measure_bar_layout(
                &self.config,
                &self.laliga_status,
                &self.local_llm_status,
                self.current_news(),
            );
            let (lw, lh) = (layout.w, layout.h);
            let pw = (lw * scale).round().max(1.0) as i32;
            let ph = (lh * scale).round().max(1.0) as i32;

            if let Some(tray) = find_shell_tray() {
                unsafe {
                    if GetParent(self.bar_hwnd).unwrap_or_default() != tray {
                        let _ = SetParent(self.bar_hwnd, tray);
                    }
                    let mut crc = RECT::default();
                    let _ = GetClientRect(tray, &mut crc);
                    let tray_h = (crc.bottom - crc.top).max(ph);
                    let x = (TASKBAR_INSET * scale).round() as i32;
                    let y = ((tray_h - ph) / 2).max(0);
                    let _ = SetWindowPos(
                        self.bar_hwnd,
                        HWND_TOP,
                        x,
                        y,
                        pw,
                        ph,
                        SWP_NOACTIVATE | SWP_SHOWWINDOW,
                    );
                }
            }

            let light = self.is_light_bar();
            let zone = self.bar_hover_zone;
            let news = self.current_news().cloned();
            let laliga = self.laliga_status.clone();
            let local_llm = self.local_llm_status.clone();
            let anim_phase = self.anim_phase;
            if let Some(dcomp) = self.dcomp_bar.as_mut() {
                let renderer = &self.renderer;
                let config = &self.config;
                dcomp.present(pw as u32, ph as u32, dpi, |rt| {
                    renderer.draw_bar_pill_on(rt, config, &laliga, &local_llm, news.as_ref(), light, zone, anim_phase, lw, lh);
                });
            }
        } else {
            let dpi = window_dpi(self.notch_hwnd);
            let scale = (dpi / 96.0).max(1.0);
            let layout = self.renderer.measure_bar_layout(
                &self.config,
                &self.laliga_status,
                &self.local_llm_status,
                None,
            );
            let (lw, lh) = (layout.w, layout.h);
            let pw = (lw * scale).round() as i32;
            let (mon, _) = primary_monitor_rects(self.notch_hwnd);
            let x = mon.left + ((mon.right - mon.left - pw) / 2).max(0);
            let y = mon.top;
            let light = self.is_light_bar();
            let zone = self.bar_hover_zone;
            let laliga = self.laliga_status.clone();
            let local_llm = self.local_llm_status.clone();
            let anim_phase = self.anim_phase;
            self.renderer.present_layered(self.notch_hwnd, x, y, lw, lh, dpi, |r, w, h| {
                r.draw_bar_pill(&self.config, &laliga, &local_llm, None, light, zone, anim_phase, w, h);
            });
        }
    }

    fn zone_at_bar_x(&self, lx: f32) -> BarHoverZone {
        let layout = self.renderer.measure_bar_layout(
            &self.config,
            &self.laliga_status,
            &self.local_llm_status,
            self.current_news(),
        );
        if let Some((bx, bw)) = layout.laliga_box {
            if lx >= bx && lx <= bx + bw {
                return BarHoverZone::LaLiga;
            }
        }
        if let Some((mx, mw)) = layout.local_llm_box {
            if lx >= mx && lx <= mx + mw {
                return BarHoverZone::LocalLlm;
            }
        }
        if let Some((nx, nw)) = layout.news_box {
            if lx >= nx && lx <= nx + nw {
                return BarHoverZone::News;
            }
        }
        if lx <= layout.quota_w {
            BarHoverZone::Quotas
        } else {
            BarHoverZone::None
        }
    }

    fn trigger_laliga_fetch(&mut self) {
        if !self.config.show_laliga {
            return;
        }
        self.last_laliga_fetch = Instant::now();
        let slot = self.pending_laliga.clone();
        let target_hwnd = self.notch_hwnd.0 as isize;
        std::thread::spawn(move || {
            let st = laliga::fetch_status();
            if let Ok(mut guard) = slot.lock() {
                *guard = Some(st);
            }
            unsafe {
                let _ = PostMessageW(HWND(target_hwnd as *mut _), WM_LALIGA_DONE, WPARAM(0), LPARAM(0));
            }
        });
    }

    fn trigger_warp_poll(&mut self) {
        if !self.config.show_laliga {
            return;
        }
        use std::sync::atomic::Ordering;
        if self.warp_polling.swap(true, Ordering::AcqRel) {
            return;
        }
        let polling = self.warp_polling.clone();
        let slot = self.pending_warp.clone();
        let target_hwnd = self.notch_hwnd.0 as isize;
        std::thread::spawn(move || {
            let res = laliga::check_warp_status();
            if let Ok(mut guard) = slot.lock() {
                *guard = Some(res);
            }
            polling.store(false, Ordering::Release);
            unsafe {
                let _ = PostMessageW(HWND(target_hwnd as *mut _), WM_WARP_DONE, WPARAM(0), LPARAM(0));
            }
        });
    }

    fn trigger_warp_action(&mut self, connect: bool) {
        let slot = self.pending_warp.clone();
        let target_hwnd = self.notch_hwnd.0 as isize;
        std::thread::spawn(move || {
            if connect {
                laliga::warp_connect();
            } else {
                laliga::warp_disconnect();
            }
            for delay_ms in [600u64, 1000, 1500] {
                std::thread::sleep(Duration::from_millis(delay_ms));
                let res = laliga::check_warp_status();
                if let Ok(mut guard) = slot.lock() {
                    *guard = Some(res);
                }
                unsafe {
                    let _ = PostMessageW(HWND(target_hwnd as *mut _), WM_WARP_DONE, WPARAM(0), LPARAM(0));
                }
                if res.1 == connect {
                    break;
                }
            }
        });
    }

    fn trigger_local_llm_poll(&mut self) {
        if !self.config.show_local_llm {
            return;
        }
        use std::sync::atomic::Ordering;
        if self.local_llm_polling.swap(true, Ordering::AcqRel) {
            return;
        }
        let polling = self.local_llm_polling.clone();
        let tracker = self.local_llm_tracker.clone();
        let slot = self.pending_local_llm.clone();
        let target_hwnd = self.notch_hwnd.0 as isize;
        std::thread::spawn(move || {
            let st = if let Ok(mut tr) = tracker.lock() {
                tr.poll()
            } else {
                LocalLlmStatus::default()
            };
            if let Ok(mut guard) = slot.lock() {
                *guard = Some(st);
            }
            polling.store(false, Ordering::Release);
            unsafe {
                let _ = PostMessageW(HWND(target_hwnd as *mut _), WM_LOCAL_LLM_DONE, WPARAM(0), LPARAM(0));
            }
        });
    }

    fn sync_anim_timer(&mut self) {
        let want = self.config.show_local_llm && self.local_llm_status.needs_animation();
        if want && !self.anim_running {
            self.anim_running = true;
            unsafe {
                let _ = SetTimer(self.notch_hwnd, TIMER_ANIM, 60, None);
            }
        } else if !want && self.anim_running {
            self.anim_running = false;
            unsafe {
                let _ = KillTimer(self.notch_hwnd, TIMER_ANIM);
            }
        }
    }

    fn trigger_local_llm_power(&mut self, start: bool) {
        if self.local_llm_status.is_busy_transition() {
            return;
        }
        let script = local_llm::resolve_start_script(self.config.local_llm_start_script.as_deref());
        if start && script.is_none() {
            self.local_llm_status.status_note = Some("Error: falta start-qwen4-polystrata.ps1".into());
            self.paint_bar();
            if self.is_flyout_open() {
                self.paint_flyout();
            }
            return;
        }

        self.llm_transition_started = Some(Instant::now());
        self.local_llm_status.active = false;
        self.local_llm_status.can_control = script.is_some();
        if start {
            self.local_llm_status.phase = LocalLlmPhase::Starting;
            self.local_llm_status.status_note = Some("Iniciando PolyStrata (400K + visión)…".into());
        } else {
            self.local_llm_status.phase = LocalLlmPhase::Stopping;
            self.local_llm_status.status_note = Some("Deteniendo PolyStrata y liberando VRAM…".into());
        }

        self.sync_anim_timer();
        self.paint_bar();
        if self.is_flyout_open() && !self.settings_open {
            self.paint_flyout();
        }

        let slot = self.pending_llm_action.clone();
        let target_hwnd = self.notch_hwnd.0 as isize;
        std::thread::spawn(move || {
            let res = if start {
                local_llm::start_local_server(&script.unwrap_or_default()).map(|()| true)
            } else {
                local_llm::stop_local_server().map(|()| false)
            };
            if let Ok(mut guard) = slot.lock() {
                *guard = Some(res);
            }
            unsafe {
                let _ = PostMessageW(
                    HWND(target_hwnd as *mut _),
                    WM_LOCAL_LLM_ACTION_DONE,
                    WPARAM(0),
                    LPARAM(0),
                );
            }
        });
    }

    fn trigger_news_fetch(&mut self) {
        if !self.config.show_news {
            return;
        }
        self.last_news_fetch = Instant::now();
        let slot = self.pending_news.clone();
        let target_hwnd = self.notch_hwnd.0 as isize;
        std::thread::spawn(move || {
            let items = news::fetch_unread_news();
            if let Ok(mut guard) = slot.lock() {
                *guard = Some(items);
            }
            unsafe {
                let _ = PostMessageW(HWND(target_hwnd as *mut _), WM_NEWS_DONE, WPARAM(0), LPARAM(0));
            }
        });
    }

    fn dismiss_current_news(&mut self, open_url: bool) -> Option<String> {
        if self.news_queue.is_empty() {
            return None;
        }
        let item = self.news_queue.remove(0);
        news::mark_seen(&item.id);
        if self.news_queue.is_empty() {
            self.bar_hover_zone = BarHoverZone::None;
        }
        self.paint_bar();
        if open_url { Some(item.url) } else { None }
    }

    fn paint_flyout(&mut self) {
        let (x, y, lw, lh, dpi) = self.flyout_geometry();
        let scale = (dpi / 96.0).max(1.0);
        let pw = (lw * scale).round().max(1.0) as i32;
        let ph = (lh * scale).round().max(1.0) as i32;
        let light = self.is_light_apps();
        let show_bubble = self.is_showing_update_bubble();

        apply_dwm_glass(self.flyout_hwnd, !light);
        unsafe {
            let _ = SetWindowPos(
                self.flyout_hwnd,
                HWND_TOPMOST,
                x,
                y,
                pw,
                ph,
                SWP_NOACTIVATE,
            );
        }

        let mut new_hits = Vec::new();
        if let Some(dcomp) = self.dcomp_flyout.as_mut() {
            let renderer = &self.renderer;
            let config = &self.config;
            let local_llm = &self.local_llm_status;
            let now = self.now;
            let pinned = self.pinned;
            let syncing = self.syncing;
            let settings_open = self.settings_open;
            let autostart = self.autostart;
            let settings_error = self.settings_error.as_deref();
            let hover_pt = self.hover_pt;
            let anim_phase = self.anim_phase;
            let update_notice = self.update_notice.as_ref();
            dcomp.present(pw as u32, ph as u32, dpi, |rt| {
                if show_bubble {
                    if let Some(notice) = update_notice {
                        new_hits = renderer.draw_update_bubble_on(rt, config, notice, light, hover_pt, lw, lh);
                    }
                } else {
                    new_hits = renderer.draw_flyout_on(
                        rt,
                        config,
                        local_llm,
                        now,
                        light,
                        pinned,
                        syncing,
                        settings_open,
                        autostart,
                        settings_error,
                        hover_pt,
                        anim_phase,
                        lw,
                        lh,
                    );
                }
            });
        }
        self.hits = new_hits;
    }

    fn flyout_geometry(&self) -> (i32, i32, f32, f32, f32) {
        let dpi = window_dpi(self.flyout_hwnd);
        let scale = (dpi / 96.0).max(1.0);
        let lw = FLYOUT_W;
        let bubble = if self.is_showing_update_bubble() {
            self.update_notice.as_ref()
        } else {
            None
        };
        let lh = self.renderer.flyout_height(
            &self.config,
            &self.local_llm_status,
            self.settings_open,
            self.settings_error.is_some(),
            bubble,
        );
        let pw = (lw * scale).round() as i32;
        let ph = (lh * scale).round() as i32;

        if self.config.dock_position == DockPosition::Taskbar {
            let tr = tray_rect(self.notch_hwnd);
            let x = tr.left + (TASKBAR_INSET * scale).round() as i32;
            let gap = (10.0 * scale).round() as i32;
            let y = (tr.top - ph - gap).max(0);
            (x, y, lw, lh, dpi)
        } else {
            let (mon, _) = primary_monitor_rects(self.notch_hwnd);
            let x = mon.left + ((mon.right - mon.left - pw) / 2).max(0);
            let y = mon.top;
            (x, y, lw, lh, dpi)
        }
    }

    fn sync_visibility(&mut self) {
        let open = self.is_flyout_open();
        unsafe {
            if self.config.dock_position == DockPosition::Taskbar {
                let _ = ShowWindow(self.notch_hwnd, SW_HIDE);
                self.paint_bar();
                let _ = ShowWindow(self.bar_hwnd, SW_SHOWNOACTIVATE);
            } else {
                let _ = ShowWindow(self.bar_hwnd, SW_HIDE);
                if open {
                    let _ = ShowWindow(self.notch_hwnd, SW_HIDE);
                } else {
                    self.paint_bar();
                    let _ = ShowWindow(self.notch_hwnd, SW_SHOWNOACTIVATE);
                    let _ = SetWindowPos(
                        self.notch_hwnd,
                        HWND_TOPMOST,
                        0,
                        0,
                        0,
                        0,
                        SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
                    );
                }
            }

            if open {
                self.paint_flyout();
                let _ = ShowWindow(self.flyout_hwnd, SW_SHOWNOACTIVATE);
                let _ = SetWindowPos(
                    self.flyout_hwnd,
                    HWND_TOPMOST,
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
                );
            } else if IsWindowVisible(self.flyout_hwnd).as_bool() {
                let _ = ShowWindow(self.flyout_hwnd, SW_HIDE);
                self.hover_pt = None;
                trim_working_set();
            }
        }
    }

    fn schedule_hover_close(&self) {
        unsafe {
            SetTimer(self.notch_hwnd, TIMER_HOVER_CLOSE, 280, None);
        }
    }

    fn cancel_hover_close(&self) {
        unsafe {
            let _ = KillTimer(self.notch_hwnd, TIMER_HOVER_CLOSE);
        }
    }

    fn trigger_sync(&mut self) {
        if self.syncing {
            return;
        }
        self.syncing = true;
        self.last_sync_start = Instant::now();
        if self.is_flyout_open() {
            self.paint_flyout();
        }
        let mut cfg_copy = self.config.clone();
        let path = self.config_path.clone();
        let slot = self.pending_sync.clone();
        let target_hwnd = self.notch_hwnd.0 as isize;
        std::thread::spawn(move || {
            sync::sync_all(&mut cfg_copy);
            let _ = cfg_copy.save(&path);
            if let Ok(mut guard) = slot.lock() {
                *guard = Some(SyncResult { config: cfg_copy, now: Utc::now() });
            }
            unsafe {
                let _ = PostMessageW(HWND(target_hwnd as *mut _), WM_SYNC_DONE, WPARAM(0), LPARAM(0));
            }
        });
    }

    fn trigger_login(&mut self, sub_id: &str) {
        let Some(sub) = self.config.subscriptions.iter_mut().find(|s| s.id == sub_id) else {
            return;
        };
        let source = sub.source.clone();
        sub.sync_error = Some("Abriendo login en navegador…".into());
        self.paint_flyout();

        let target_hwnd = self.notch_hwnd.0 as isize;
        let slot = self.pending_sync.clone();
        let mut cfg_copy = self.config.clone();
        let path = self.config_path.clone();
        std::thread::spawn(move || {
            let res = match source {
                DataSource::ClaudeOAuth => auth::login_claude_browser(),
                DataSource::CodexOAuth => auth::login_codex_browser(),
                DataSource::GeminiOAuth | DataSource::AntigravityUsage => auth::login_agy_browser(),
                DataSource::LocalFile { .. } => Ok(()),
            };
            match res {
                Ok(()) => {
                    sync::sync_all(&mut cfg_copy);
                    let _ = cfg_copy.save(&path);
                }
                Err(err) => {
                    for s in &mut cfg_copy.subscriptions {
                        if s.source == source {
                            s.sync_error = Some(err.clone());
                        }
                    }
                }
            }
            if let Ok(mut guard) = slot.lock() {
                *guard = Some(SyncResult { config: cfg_copy, now: Utc::now() });
            }
            unsafe {
                let _ = PostMessageW(HWND(target_hwnd as *mut _), WM_SYNC_DONE, WPARAM(0), LPARAM(0));
            }
        });
    }

    fn open_settings(&mut self) {
        self.autostart = autostart::is_enabled();
        self.settings_error = None;
        self.settings_open = true;
        self.pinned = true;
        self.cancel_hover_close();
        self.sync_visibility();
    }

    fn handle_action(&mut self, action: HitAction) {
        match action {
            HitAction::TogglePin => {
                self.pinned = !self.pinned;
                self.sync_visibility();
            }
            HitAction::SyncNow => self.trigger_sync(),
            HitAction::OpenSettings => self.open_settings(),
            HitAction::CloseSettings => {
                self.settings_open = false;
                self.settings_error = None;
                self.sync_visibility();
            }
            HitAction::SettingsDone => {
                self.settings_open = false;
                self.pinned = false;
                self.bar_hover_zone = BarHoverZone::None;
                self.flyout_hovered = false;
                self.settings_error = None;
                self.sync_visibility();
            }
            HitAction::ToggleAutostart => {
                let target = !self.autostart;
                match autostart::set_enabled(target) {
                    Ok(()) => {
                        self.autostart = target;
                        self.settings_error = None;
                    }
                    Err(e) => self.settings_error = Some(e),
                }
                self.paint_flyout();
            }
            HitAction::ToggleNews => {
                self.config.show_news = !self.config.show_news;
                let _ = self.config.save(&self.config_path);
                if self.config.show_news && self.news_queue.is_empty() {
                    self.trigger_news_fetch();
                }
                self.sync_visibility();
            }
            HitAction::ToggleLaLiga => {
                self.config.show_laliga = !self.config.show_laliga;
                let _ = self.config.save(&self.config_path);
                if self.config.show_laliga && !self.laliga_status.checked {
                    self.trigger_laliga_fetch();
                }
                self.sync_visibility();
            }
            HitAction::ToggleLocalLlm => {
                self.config.show_local_llm = !self.config.show_local_llm;
                let _ = self.config.save(&self.config_path);
                if self.config.show_local_llm {
                    self.trigger_local_llm_poll();
                }
                self.sync_anim_timer();
                self.sync_visibility();
            }
            HitAction::ToggleLocalLlmPower => {
                let start = !self.local_llm_status.active;
                self.trigger_local_llm_power(start);
            }
            HitAction::SetDock(pos) => {
                if self.config.dock_position != pos {
                    self.config.dock_position = pos;
                    let _ = self.config.save(&self.config_path);
                    self.sync_visibility();
                }
            }
            HitAction::SetTheme(mode) => {
                self.config.theme_mode = mode;
                let _ = self.config.save(&self.config_path);
                self.sync_visibility();
            }
            HitAction::SetSize(sz) => {
                self.config.notch_size = sz;
                let _ = self.config.save(&self.config_path);
                self.sync_visibility();
            }
            HitAction::SetInterval(secs) => {
                self.config.sync_interval_secs = secs.max(30);
                let _ = self.config.save(&self.config_path);
                self.paint_flyout();
            }
            HitAction::ToggleSub(id) => {
                let enabled_count = self.config.subscriptions.iter().filter(|s| s.enabled).count();
                if let Some(sub) = self.config.subscriptions.iter_mut().find(|s| s.id == id) {
                    if sub.enabled && enabled_count <= 1 {
                        self.settings_error = Some("Debe quedar al menos un proveedor activo".into());
                    } else {
                        sub.enabled = !sub.enabled;
                        self.settings_error = None;
                        let _ = self.config.save(&self.config_path);
                    }
                }
                self.sync_visibility();
            }
            HitAction::Login(id) => self.trigger_login(&id),
            HitAction::DismissUpdate => {
                self.update_notice = None;
                self.flyout_hovered = false;
                self.sync_visibility();
            }
        }
    }
}

fn show_tray_menu(hwnd: HWND) {
    let (can_ctrl, is_active) = with_app(|app| {
        (app.local_llm_status.can_control, app.local_llm_status.active)
    })
    .unwrap_or((false, false));
    unsafe {
        let Ok(menu) = CreatePopupMenu() else { return };
        if can_ctrl {
            let label = if is_active {
                w!("Apagar Qwen4 local")
            } else {
                w!("Encender Qwen4 local")
            };
            let _ = AppendMenuW(menu, MF_STRING, CMD_TOGGLE_LLM, label);
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
        }
        let _ = AppendMenuW(menu, MF_STRING, CMD_SETTINGS, w!("Ajustes"));
        let _ = AppendMenuW(menu, MF_STRING, CMD_SYNC, w!("Actualizar cuotas"));
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
        let _ = AppendMenuW(menu, MF_STRING, CMD_QUIT, w!("Cerrar"));

        let mut pt = POINT::default();
        let _ = GetCursorPos(&mut pt);
        let _ = SetForegroundWindow(hwnd);
        let _ = TrackPopupMenu(menu, TPM_LEFTALIGN | TPM_BOTTOMALIGN, pt.x, pt.y, 0, hwnd, None);
        let _ = DestroyMenu(menu);
    }
}

fn track_leave(hwnd: HWND) {
    let mut tme = TRACKMOUSEEVENT {
        cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
        dwFlags: TME_LEAVE,
        hwndTrack: hwnd,
        dwHoverTime: 0,
    };
    unsafe {
        let _ = TrackMouseEvent(&mut tme);
    }
}

fn lparam_to_logical(hwnd: HWND, lparam: LPARAM) -> (f32, f32) {
    let px = (lparam.0 & 0xFFFF) as i16 as f32;
    let py = ((lparam.0 >> 16) & 0xFFFF) as i16 as f32;
    let scale = (window_dpi(hwnd) / 96.0).max(1.0);
    (px / scale, py / scale)
}

unsafe extern "system" fn bar_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_MOUSEMOVE => {
            track_leave(hwnd);
            let (lx, _) = lparam_to_logical(hwnd, lparam);
            with_app(|app| {
                let zone = app.zone_at_bar_x(lx);
                if zone != app.bar_hover_zone {
                    app.bar_hover_zone = zone;
                    if matches!(zone, BarHoverZone::Quotas | BarHoverZone::LocalLlm) {
                        app.cancel_hover_close();
                        app.sync_visibility();
                    } else {
                        app.paint_bar();
                        app.schedule_hover_close();
                    }
                }
            });
            LRESULT(0)
        }
        WM_MOUSELEAVE => {
            with_app(|app| {
                app.bar_hover_zone = BarHoverZone::None;
                app.paint_bar();
                app.schedule_hover_close();
            });
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            let (lx, _) = lparam_to_logical(hwnd, lparam);
            let open_url = with_app(|app| {
                match app.zone_at_bar_x(lx) {
                    BarHoverZone::News => return app.dismiss_current_news(true),
                    BarHoverZone::LaLiga => {
                        if app.laliga_status.warp_installed {
                            let connect = !app.laliga_status.warp_connected;
                            app.trigger_warp_action(connect);
                        } else {
                            app.trigger_laliga_fetch();
                        }
                        return None;
                    }
                    BarHoverZone::LocalLlm => {
                        if !app.local_llm_status.active
                            && !app.local_llm_status.is_busy_transition()
                            && app.local_llm_status.can_control
                        {
                            app.trigger_local_llm_power(true);
                            return None;
                        }
                    }
                    _ => {}
                }
                if app.settings_open {
                    app.settings_open = false;
                    app.pinned = false;
                } else {
                    app.pinned = !app.pinned;
                }
                app.cancel_hover_close();
                app.sync_visibility();
                None
            })
            .flatten();
            if let Some(url) = open_url {
                auth::open_browser(&url);
            }
            LRESULT(0)
        }
        WM_MBUTTONUP => {
            let (lx, _) = lparam_to_logical(hwnd, lparam);
            with_app(|app| {
                match app.zone_at_bar_x(lx) {
                    BarHoverZone::News => {
                        let _ = app.dismiss_current_news(false);
                    }
                    BarHoverZone::LaLiga => {
                        app.trigger_laliga_fetch();
                    }
                    BarHoverZone::LocalLlm => {
                        if app.local_llm_status.can_control {
                            let start = !app.local_llm_status.active;
                            app.trigger_local_llm_power(start);
                        }
                    }
                    _ => app.trigger_sync(),
                }
            });
            LRESULT(0)
        }
        WM_RBUTTONUP => {
            show_tray_menu(hwnd);
            LRESULT(0)
        }
        WM_SETCURSOR => {
            unsafe {
                if let Ok(cur) = LoadCursorW(None, IDC_HAND) {
                    SetCursor(cur);
                }
            }
            LRESULT(1)
        }
        WM_TRAY => {
            let ev = (lparam.0 & 0xFFFF) as u32;
            if ev == WM_LBUTTONUP {
                with_app(|app| {
                    if app.settings_open {
                        app.settings_open = false;
                        app.pinned = false;
                    } else {
                        app.pinned = !app.pinned;
                    }
                    app.sync_visibility();
                });
            } else if ev == WM_RBUTTONUP {
                show_tray_menu(hwnd);
            }
            LRESULT(0)
        }
        WM_COMMAND => {
            let id = wparam.0 & 0xFFFF;
            match id {
                CMD_TOGGLE_LLM => {
                    with_app(|app| {
                        let start = !app.local_llm_status.active;
                        app.trigger_local_llm_power(start);
                    });
                }
                CMD_SETTINGS => {
                    with_app(|app| app.open_settings());
                }
                CMD_SYNC => {
                    with_app(|app| app.trigger_sync());
                }
                CMD_QUIT => unsafe {
                    PostQuitMessage(0);
                },
                _ => {}
            }
            LRESULT(0)
        }
        WM_SYNC_DONE => {
            with_app(|app| {
                let res = app.pending_sync.lock().ok().and_then(|mut g| g.take());
                if let Some(r) = res {
                    app.config = r.config;
                    app.now = r.now;
                }
                app.syncing = false;
                app.sync_visibility();
                trim_working_set();
            });
            LRESULT(0)
        }
        WM_NEWS_DONE => {
            with_app(|app| {
                let res = app.pending_news.lock().ok().and_then(|mut g| g.take());
                if let Some(items) = res {
                    app.news_queue = items;
                    app.paint_bar();
                }
                trim_working_set();
            });
            LRESULT(0)
        }
        WM_LALIGA_DONE => {
            with_app(|app| {
                let res = app.pending_laliga.lock().ok().and_then(|mut g| g.take());
                if let Some(st) = res {
                    if st.checked {
                        app.laliga_status = st;
                    } else {
                        app.laliga_status.warp_installed = st.warp_installed;
                        app.laliga_status.warp_connected = st.warp_connected;
                    }
                    app.paint_bar();
                }
                trim_working_set();
            });
            LRESULT(0)
        }
        WM_WARP_DONE => {
            with_app(|app| {
                let res = app.pending_warp.lock().ok().and_then(|mut g| g.take());
                if let Some((installed, connected)) = res {
                    if app.laliga_status.warp_installed != installed
                        || app.laliga_status.warp_connected != connected
                    {
                        app.laliga_status.warp_installed = installed;
                        app.laliga_status.warp_connected = connected;
                        app.paint_bar();
                    }
                }
            });
            LRESULT(0)
        }
        WM_LOCAL_LLM_ACTION_DONE => {
            with_app(|app| {
                let res = app.pending_llm_action.lock().ok().and_then(|mut g| g.take());
                if let Some(Err(err)) = res {
                    app.llm_transition_started = None;
                    app.local_llm_status.active = false;
                    app.local_llm_status.phase = LocalLlmPhase::Offline;
                    app.local_llm_status.status_note = Some(format!("Error: {err}"));
                    app.sync_anim_timer();
                    app.paint_bar();
                    if app.is_flyout_open() && !app.settings_open {
                        app.paint_flyout();
                    }
                } else if let Some(Ok(started)) = res {
                    if !started {
                        app.trigger_local_llm_poll();
                    }
                }
            });
            LRESULT(0)
        }
        WM_LOCAL_LLM_DONE => {
            with_app(|app| {
                let res = app.pending_local_llm.lock().ok().and_then(|mut g| g.take());
                if let Some(mut st) = res {
                    let can_ctrl = local_llm::resolve_start_script(
                        app.config.local_llm_start_script.as_deref(),
                    )
                    .is_some();
                    st.can_control = can_ctrl;

                    let prev_phase = app.local_llm_status.phase;
                    let was_active = app.local_llm_status.active;

                    if prev_phase == LocalLlmPhase::Starting {
                        if st.active {
                            app.llm_transition_started = None;
                        } else if app
                            .llm_transition_started
                            .is_some_and(|t| t.elapsed() < Duration::from_secs(90))
                        {
                            st.phase = LocalLlmPhase::Starting;
                            st.status_note = app.local_llm_status.status_note.clone();
                        } else {
                            app.llm_transition_started = None;
                            st.phase = LocalLlmPhase::Offline;
                            st.status_note = Some("Error: tiempo agotado al iniciar".into());
                        }
                    } else if prev_phase == LocalLlmPhase::Stopping {
                        if !st.active {
                            app.llm_transition_started = None;
                            st.phase = LocalLlmPhase::Offline;
                            st.status_note = None;
                        } else if app
                            .llm_transition_started
                            .is_some_and(|t| t.elapsed() < Duration::from_secs(20))
                        {
                            st.active = false;
                            st.phase = LocalLlmPhase::Stopping;
                            st.status_note = app.local_llm_status.status_note.clone();
                        } else {
                            app.llm_transition_started = None;
                        }
                    } else if !st.active {
                        st.phase = LocalLlmPhase::Offline;
                        st.status_note = app.local_llm_status.status_note.clone();
                    }

                    let changed = was_active != st.active
                        || app.local_llm_status.can_control != st.can_control
                        || app.local_llm_status.bar_label() != st.bar_label()
                        || app.local_llm_status.phase != st.phase
                        || app.local_llm_status.ctx_used != st.ctx_used
                        || app.local_llm_status.decoded_tokens != st.decoded_tokens;
                    app.local_llm_status = st;
                    app.sync_anim_timer();
                    if changed {
                        app.paint_bar();
                    }
                    if app.is_flyout_open()
                        && !app.settings_open
                        && (app.local_llm_status.is_visible() || was_active)
                    {
                        app.paint_flyout();
                    }
                }
            });
            LRESULT(0)
        }
        WM_UPDATE_READY => unsafe {
            PostQuitMessage(0);
            LRESULT(0)
        },
        WM_TIMER => {
            match wparam.0 {
                TIMER_HOVER_CLOSE => {
                    with_app(|app| {
                        app.cancel_hover_close();
                        if !app.is_flyout_open() {
                            app.sync_visibility();
                        }
                    });
                }
                TIMER_ZORDER => {
                    with_app(|app| {
                        if app.config.dock_position == DockPosition::Taskbar {
                            if let Some(tray) = find_shell_tray() {
                                let cur_parent = unsafe { GetParent(app.bar_hwnd).unwrap_or_default() };
                                if cur_parent != tray {
                                    app.paint_bar();
                                }
                            }
                        }
                    });
                }
                TIMER_THEME => {
                    with_app(|app| {
                        let cur = theme::detect();
                        if cur != app.sys_theme {
                            app.sys_theme = cur;
                            app.sync_visibility();
                        }
                    });
                }
                TIMER_TICK => {
                    with_app(|app| {
                        app.now = Utc::now();
                        let interval = Duration::from_secs(app.config.sync_interval_secs.max(30));
                        if app.last_sync_start.elapsed() >= interval {
                            app.trigger_sync();
                        } else if app.is_flyout_open() {
                            app.paint_flyout();
                        }
                        if app.config.show_news
                            && app.last_news_fetch.elapsed() >= Duration::from_secs(20 * 60)
                        {
                            app.trigger_news_fetch();
                        }
                        if app.config.show_laliga
                            && app.last_laliga_fetch.elapsed() >= Duration::from_secs(3 * 60)
                        {
                            app.trigger_laliga_fetch();
                        }
                    });
                }
                TIMER_WARP => {
                    with_app(|app| {
                        app.trigger_warp_poll();
                    });
                }
                TIMER_LOCAL_LLM => {
                    with_app(|app| {
                        app.trigger_local_llm_poll();
                    });
                }
                TIMER_ANIM => {
                    with_app(|app| {
                        app.anim_phase = (app.anim_phase + 0.14) % 1000.0;
                        app.paint_bar();
                        if app.is_flyout_open() && !app.settings_open && app.local_llm_status.is_visible() {
                            app.paint_flyout();
                        }
                    });
                }
                TIMER_UPDATE_INIT => {
                    unsafe {
                        let _ = KillTimer(hwnd, TIMER_UPDATE_INIT);
                    }
                    let target = hwnd.0 as isize;
                    std::thread::spawn(move || {
                        if updater::check_and_apply_update() {
                            unsafe {
                                let _ = PostMessageW(
                                    HWND(target as *mut _),
                                    WM_UPDATE_READY,
                                    WPARAM(0),
                                    LPARAM(0),
                                );
                            }
                        }
                    });
                }
                TIMER_UPDATE_PERIODIC => {
                    let target = hwnd.0 as isize;
                    std::thread::spawn(move || {
                        if updater::check_and_apply_update() {
                            unsafe {
                                let _ = PostMessageW(
                                    HWND(target as *mut _),
                                    WM_UPDATE_READY,
                                    WPARAM(0),
                                    LPARAM(0),
                                );
                            }
                        }
                    });
                }
                _ => {}
            }
            LRESULT(0)
        }
        WM_DESTROY => unsafe {
            PostQuitMessage(0);
            LRESULT(0)
        },
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

unsafe extern "system" fn flyout_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_MOUSEMOVE => {
            track_leave(hwnd);
            let pt = lparam_to_logical(hwnd, lparam);
            with_app(|app| {
                app.flyout_hovered = true;
                app.cancel_hover_close();
                let prev_hit = app
                    .hover_pt
                    .and_then(|(x, y)| app.hits.iter().position(|h| h.contains(x, y)));
                let next_hit = app.hits.iter().position(|h| h.contains(pt.0, pt.1));
                app.hover_pt = Some(pt);
                if prev_hit != next_hit {
                    app.paint_flyout();
                }
            });
            LRESULT(0)
        }
        WM_MOUSELEAVE => {
            with_app(|app| {
                app.flyout_hovered = false;
                app.hover_pt = None;
                if app.is_flyout_open() {
                    app.paint_flyout();
                }
                app.schedule_hover_close();
            });
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            let pt = lparam_to_logical(hwnd, lparam);
            with_app(|app| {
                let action = app
                    .hits
                    .iter()
                    .find(|h| h.contains(pt.0, pt.1))
                    .map(|h| h.action.clone());
                if let Some(act) = action {
                    app.handle_action(act);
                }
            });
            LRESULT(0)
        }
        WM_SETCURSOR => {
            let over_btn = with_app(|app| {
                app.hover_pt
                    .is_some_and(|(x, y)| app.hits.iter().any(|h| h.contains(x, y)))
            })
            .unwrap_or(false);
            unsafe {
                let id = if over_btn { IDC_HAND } else { IDC_ARROW };
                if let Ok(cur) = LoadCursorW(None, id) {
                    SetCursor(cur);
                }
            }
            LRESULT(1)
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

struct SingleInstanceGuard(HANDLE);

impl Drop for SingleInstanceGuard {
    fn drop(&mut self) {
        if !self.0.0.is_null() {
            unsafe {
                let _ = CloseHandle(self.0);
            }
        }
    }
}

fn acquire_single_instance() -> Option<SingleInstanceGuard> {
    unsafe {
        let handle = CreateMutexW(None, false, w!("Local\\QuotaBar_SingleInstance_Mutex")).ok()?;
        if GetLastError() == ERROR_ALREADY_EXISTS {
            let _ = CloseHandle(handle);
            return None;
        }
        Some(SingleInstanceGuard(handle))
    }
}

fn register_tray(hwnd: HWND, hicon: Option<HICON>) {
    let mut nid = NOTIFYICONDATAW {
        cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: 1,
        uFlags: NIF_MESSAGE | NIF_TIP | if hicon.is_some() { NIF_ICON } else { Default::default() },
        uCallbackMessage: WM_TRAY,
        hIcon: hicon.unwrap_or_default(),
        ..Default::default()
    };
    let tip = "QuotaBar";
    for (i, ch) in tip.encode_utf16().enumerate() {
        nid.szTip[i] = ch;
    }
    unsafe {
        let _ = Shell_NotifyIconW(NIM_ADD, &nid);
    }
}

fn unregister_tray(hwnd: HWND) {
    let nid = NOTIFYICONDATAW {
        cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: 1,
        ..Default::default()
    };
    unsafe {
        let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
    }
}

fn main() {
    if std::env::args().any(|a| a == "--install") {
        let _ = installer::install();
        return;
    }
    if std::env::args().any(|a| a == "--uninstall") {
        let _ = installer::uninstall();
        return;
    }

    if std::env::args().any(|a| a == "--sync-test") {
        let (mut cfg, path) = AppConfig::load_or_create();
        sync::sync_all(&mut cfg);
        let _ = cfg.save(&path);
        let now = Utc::now();
        for sub in &cfg.subscriptions {
            println!(
                "{} ({}) | {}% libre | reset: {} ({}) | err: {:?}",
                sub.name,
                sub.plan,
                sub.remaining_pct(),
                sub.reset_countdown_short(now),
                sub.reset_local_clock(),
                sub.sync_error
            );
        }
        return;
    }

    let Some(_guard) = acquire_single_instance() else {
        return;
    };

    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
    }

    let Ok(renderer) = D2dRenderer::new() else {
        return;
    };

    let hinstance: HINSTANCE = unsafe { GetModuleHandleW(None).unwrap_or_default().into() };

    let bar_class = WNDCLASSW {
        lpfnWndProc: Some(bar_wnd_proc),
        hInstance: hinstance,
        lpszClassName: w!("QuotaBarClass"),
        ..Default::default()
    };
    let flyout_class = WNDCLASSW {
        lpfnWndProc: Some(flyout_wnd_proc),
        hInstance: hinstance,
        lpszClassName: w!("QuotaBarFlyoutClass"),
        ..Default::default()
    };
    unsafe {
        RegisterClassW(&bar_class);
        RegisterClassW(&flyout_class);
    }

    let ex_style = WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE;
    let notch_hwnd = unsafe {
        CreateWindowExW(
            ex_style,
            w!("QuotaBarClass"),
            w!("QuotaBarPill"),
            WS_POPUP,
            0,
            0,
            200,
            36,
            None,
            None,
            hinstance,
            None,
        )
        .expect("CreateWindowExW notch")
    };

    let tray_parent = find_shell_tray();
    let bar_hwnd = unsafe {
        CreateWindowExW(
            WS_EX_NOREDIRECTIONBITMAP | WS_EX_NOACTIVATE,
            w!("QuotaBarClass"),
            w!("QuotaBar"),
            if tray_parent.is_some() { WS_CHILD } else { WS_POPUP },
            10,
            6,
            200,
            36,
            tray_parent.unwrap_or_default(),
            None,
            hinstance,
            None,
        )
        .expect("CreateWindowExW bar")
    };
    let dcomp_bar = renderer.create_dcomp_bar(bar_hwnd, 200, 36).ok();

    let flyout_ex = WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE;
    let flyout_hwnd = unsafe {
        CreateWindowExW(
            flyout_ex,
            w!("QuotaBarFlyoutClass"),
            w!("QuotaBarFlyout"),
            WS_POPUP,
            0,
            0,
            332,
            240,
            None,
            None,
            hinstance,
            None,
        )
        .expect("CreateWindowExW flyout")
    };
    let dcomp_flyout = renderer.create_dcomp_bar(flyout_hwnd, 332, 240).ok();

    let tray_icon = icons::create_tray_hicon();
    register_tray(notch_hwnd, tray_icon);

    let update_notice = updater::take_update_notice();

    let (config, config_path) = AppConfig::load_or_create();
    let can_control_llm = local_llm::resolve_start_script(config.local_llm_start_script.as_deref()).is_some();
    let app = App {
        renderer,
        dcomp_bar,
        dcomp_flyout,
        bar_hwnd,
        notch_hwnd,
        flyout_hwnd,
        tray_icon,
        config,
        config_path,
        now: Utc::now(),
        sys_theme: theme::detect(),
        autostart: autostart::is_enabled(),
        bar_hover_zone: BarHoverZone::None,
        flyout_hovered: false,
        pinned: false,
        settings_open: false,
        syncing: false,
        update_notice,
        settings_error: None,
        hover_pt: None,
        hits: Vec::new(),
        last_sync_start: Instant::now(),
        last_news_fetch: Instant::now(),
        last_laliga_fetch: Instant::now(),
        laliga_status: LaLigaStatus::default(),
        pending_laliga: Arc::new(Mutex::new(None)),
        pending_warp: Arc::new(Mutex::new(None)),
        warp_polling: Arc::new(std::sync::atomic::AtomicBool::new(false)),
        local_llm_status: LocalLlmStatus {
            can_control: can_control_llm,
            ..Default::default()
        },
        local_llm_tracker: Arc::new(Mutex::new(LocalLlmTracker::default())),
        pending_local_llm: Arc::new(Mutex::new(None)),
        local_llm_polling: Arc::new(std::sync::atomic::AtomicBool::new(false)),
        pending_llm_action: Arc::new(Mutex::new(None)),
        llm_transition_started: None,
        anim_phase: 0.0,
        anim_running: false,
        news_queue: Vec::new(),
        pending_news: Arc::new(Mutex::new(None)),
        pending_sync: Arc::new(Mutex::new(None)),
    };

    APP.with(|cell| *cell.borrow_mut() = Some(app));

    with_app(|app| {
        app.sync_visibility();
        app.trigger_sync();
        app.trigger_news_fetch();
        app.trigger_laliga_fetch();
        app.trigger_local_llm_poll();
    });
    trim_working_set();

    unsafe {
        SetTimer(notch_hwnd, TIMER_ZORDER, 2000, None);
        SetTimer(notch_hwnd, TIMER_THEME, 2000, None);
        SetTimer(notch_hwnd, TIMER_TICK, 30_000, None);
        SetTimer(notch_hwnd, TIMER_WARP, 4_000, None);
        SetTimer(notch_hwnd, TIMER_LOCAL_LLM, 1_500, None);
        SetTimer(notch_hwnd, TIMER_UPDATE_INIT, 15_000, None);
        SetTimer(notch_hwnd, TIMER_UPDATE_PERIODIC, 6 * 3600 * 1000, None);

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }

        unregister_tray(notch_hwnd);
        if let Some(icon) = with_app(|a| a.tray_icon.take()).flatten() {
            let _ = DestroyIcon(icon);
        }
        let _ = DestroyWindow(flyout_hwnd);
        let _ = DestroyWindow(bar_hwnd);
        let _ = DestroyWindow(notch_hwnd);
        APP.with(|cell| *cell.borrow_mut() = None);
        CoUninitialize();
    }
}
