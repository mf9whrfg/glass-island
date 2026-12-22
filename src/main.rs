#![windows_subsystem = "windows"]

mod alerts;
mod audio;
mod calc;
mod clipboard;
mod config;
mod glass;
mod i18n;
mod indexer;
mod media;
mod physics;
mod sysmon;
mod theme;
mod timer;
mod tray;
mod ui;
mod updater;

use std::time::{Duration, Instant};
use windows::core::w;
use windows::Win32::Foundation::{
    GetLastError, ERROR_ALREADY_EXISTS, HWND, LPARAM, LRESULT, POINT, WPARAM,
};
use windows::Win32::Graphics::Dwm::DwmFlush;
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MonitorFromPoint, MONITORINFO, MONITOR_DEFAULTTOPRIMARY,
};
use windows::Win32::System::DataExchange::AddClipboardFormatListener;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::System::WinRT::{
    CreateDispatcherQueueController, DispatcherQueueOptions, RoInitialize, RoUninitialize,
    DQTAT_COM_NONE, DQTYPE_THREAD_CURRENT, RO_INIT_SINGLETHREADED,
};
use windows::Win32::UI::HiDpi::{
    GetDpiForWindow, SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows::Win32::UI::Input::{
    GetRawInputData, RegisterRawInputDevices, HRAWINPUT, RAWINPUT, RAWINPUTDEVICE, RAWINPUTHEADER,
    RIDEV_INPUTSINK, RID_INPUT, RIM_TYPEMOUSE,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, RegisterHotKey, ReleaseCapture, SetCapture, TrackMouseEvent, UnregisterHotKey,
    HOT_KEY_MODIFIERS, MOD_ALT, MOD_NOREPEAT, TME_LEAVE, TRACKMOUSEEVENT, VK_BACK, VK_CONTROL,
    VK_DOWN, VK_ESCAPE, VK_RETURN, VK_SHIFT, VK_SPACE, VK_TAB, VK_UP,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, GetCursorPos, GetForegroundWindow,
    GetWindowLongPtrW, LoadCursorW, MsgWaitForMultipleObjects, PeekMessageW, PostQuitMessage,
    RegisterClassExW, SendMessageW, SetForegroundWindow, SetWindowLongPtrW, SetWindowPos,
    ShowWindow, TranslateMessage, CREATESTRUCTW, CS_DBLCLKS, CS_HREDRAW, CS_VREDRAW, GWL_EXSTYLE,
    GWLP_USERDATA, HTCLIENT, HTNOWHERE, HWND_TOPMOST, ICON_BIG, ICON_SMALL, IDC_ARROW, MSG,
    PM_REMOVE, QS_ALLINPUT, RI_MOUSE_BUTTON_4_DOWN, RI_MOUSE_BUTTON_5_DOWN, SWP_FRAMECHANGED,
    SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SWP_SHOWWINDOW, SW_HIDE,
    SW_SHOWNOACTIVATE, WM_ACTIVATE, WM_APP, WM_CHAR, WM_CLIPBOARDUPDATE, WM_CREATE, WM_DESTROY,
    WM_DISPLAYCHANGE, WM_HOTKEY, WM_INPUT, WM_KEYDOWN, WM_LBUTTONDBLCLK, WM_LBUTTONDOWN,
    WM_LBUTTONUP, WM_MBUTTONDOWN, WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_NCCREATE, WM_NCHITTEST, WM_QUIT,
    WM_RBUTTONUP,
    WM_SETICON, WNDCLASSEXW, WS_EX_NOACTIVATE, WS_EX_NOREDIRECTIONBITMAP, WS_EX_TOOLWINDOW,
    WS_EX_TOPMOST, WS_POPUP,
};

use crate::glass::GlassEngine;
use crate::i18n::tr;
use crate::media::MediaCmd;
use crate::tray::{
    TrayIcon, MENU_AUTOSTART, MENU_CENTER, MENU_EXIT, MENU_REINDEX, MENU_SEARCH, MENU_TOGGLE_SHOW,
    WM_TRAYICON,
};
use crate::ui::{
    zone_preset, ActionTarget, ActiveTab, AppState, IslandMode, CANVAS_H_DIP, CANVAS_W_DIP,
};

const WM_MOUSELEAVE: u32 = 0x02A3;
const WM_APP_JELLY_DODGE: u32 = WM_APP + 25;
const HOTKEY_ALT_SPACE: i32 = 1;

struct AppRuntime {
    state: AppState,
    glass: GlassEngine,
    tray: TrayIcon,
    dirty: bool,
    tracking_mouse: bool,
    prev_foreground: HWND,

    mon_x: i32,
    mon_y: i32,
    mon_w: i32,
    mon_h: i32,
    base_x: i32,
    base_y: i32,
    applied_pos: (i32, i32),

    mouse_down_candidate: bool,
    dragging_window: bool,
    drag_start_screen: POINT,
    drag_origin_pos: (f32, f32),
    last_drag_x: i32,
    last_dodge: Instant,
}

fn main() {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        updater::cleanup_old_binary();

        let _mutex = CreateMutexW(None, true, w!("Global\\GlassIsland_SingleInstance"));
        if GetLastError() == ERROR_ALREADY_EXISTS {
            return;
        }
        let _ = RoInitialize(RO_INIT_SINGLETHREADED);

        // Windows.UI.Composition animations and DispatcherQueue rely on a thread dispatcher.
        let dq_opts = DispatcherQueueOptions {
            dwSize: std::mem::size_of::<DispatcherQueueOptions>() as u32,
            threadType: DQTYPE_THREAD_CURRENT,
            apartmentType: DQTAT_COM_NONE,
        };
        let _dq = CreateDispatcherQueueController(dq_opts);

        let cfg = config::load_or_init();
        if cfg.autostart && !config::is_autostart_registered() {
            let _ = config::set_autostart(true);
        }

        let hinstance = GetModuleHandleW(None).unwrap_or_default();
        let class_name = w!("GlassIslandWindow");
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: CS_HREDRAW | CS_VREDRAW | CS_DBLCLKS,
            lpfnWndProc: Some(wnd_proc),
            hInstance: hinstance.into(),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            lpszClassName: class_name,
            ..Default::default()
        };
        RegisterClassExW(&wc);

        let (mon_x, mon_y, mon_w, mon_h) = primary_monitor_rect();
        let hwnd = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_NOREDIRECTIONBITMAP,
            class_name,
            w!("GlassIsland"),
            WS_POPUP,
            mon_x + (mon_w - CANVAS_W_DIP as i32) / 2,
            mon_y,
            CANVAS_W_DIP as i32,
            CANVAS_H_DIP as i32,
            None,
            None,
            hinstance,
            None,
        )
        .expect("Failed to create overlay window");

        let dpi = (GetDpiForWindow(hwnd) as f32 / 96.0).max(1.0);
        let glass = GlassEngine::new(hwnd, CANVAS_W_DIP, CANVAS_H_DIP, dpi)
            .expect("Failed to initialize Liquid Glass engine");
        let wr = glass.window_rect(mon_x, mon_y, mon_w);
        let _ = SetWindowPos(
            hwnd,
            HWND_TOPMOST,
            wr.left,
            wr.top,
            wr.right - wr.left,
            wr.bottom - wr.top,
            SWP_NOACTIVATE | SWP_SHOWWINDOW,
        );

        let state = AppState::new(hwnd, cfg);
        let tray = TrayIcon::new(hwnd);
        let win_icon = tray::create_glass_icon();
        if !win_icon.is_invalid() {
            let _ = SendMessageW(hwnd, WM_SETICON, WPARAM(ICON_BIG as usize), LPARAM(win_icon.0 as isize));
            let _ = SendMessageW(hwnd, WM_SETICON, WPARAM(ICON_SMALL as usize), LPARAM(win_icon.0 as isize));
        }
        let _ = AddClipboardFormatListener(hwnd);
        let _ = RegisterHotKey(
            hwnd,
            HOTKEY_ALT_SPACE,
            HOT_KEY_MODIFIERS(MOD_ALT.0 | MOD_NOREPEAT.0),
            VK_SPACE.0 as u32,
        );

        // Non-blocking Raw Input sink observes side mouse buttons without hooking the OS cursor.
        let rid = RAWINPUTDEVICE {
            usUsagePage: 0x01,
            usUsage: 0x02,
            dwFlags: RIDEV_INPUTSINK,
            hwndTarget: hwnd,
        };
        let _ = RegisterRawInputDevices(&[rid], std::mem::size_of::<RAWINPUTDEVICE>() as u32);

        let mut runtime = Box::new(AppRuntime {
            state,
            glass,
            tray,
            dirty: true,
            tracking_mouse: false,
            prev_foreground: HWND::default(),
            mon_x,
            mon_y,
            mon_w,
            mon_h,
            base_x: wr.left,
            base_y: wr.top,
            applied_pos: (0, 0),
            mouse_down_candidate: false,
            dragging_window: false,
            drag_start_screen: POINT::default(),
            drag_origin_pos: (0.0, 0.0),
            last_drag_x: 0,
            last_dodge: Instant::now() - Duration::from_secs(1),
        });
        SetWindowLongPtrW(
            hwnd,
            GWLP_USERDATA,
            (&mut *runtime as *mut AppRuntime) as isize,
        );
        let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);

        let mut msg = MSG::default();
        let mut last_frame = Instant::now();
        let mut idle_ticks = 0u32;

        loop {
            let mut pumped = 0u32;
            while pumped < 64 && PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                pumped += 1;
                if msg.message == WM_QUIT {
                    break;
                }
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            if msg.message == WM_QUIT || runtime.state.should_quit {
                break;
            }

            let now = Instant::now();
            let dt = now.duration_since(last_frame).as_secs_f32();
            last_frame = now;

            if runtime.state.update_periodic(dt) {
                runtime.dirty = true;
            }
            sync_window_offset(&mut runtime);

            if runtime.dirty && runtime.state.visible {
                let _ = runtime.state.render(&mut runtime.glass);
                runtime.dirty = false;
                idle_ticks = 0;
            } else {
                idle_ticks = idle_ticks.saturating_add(1);
                if idle_ticks < 6 {
                    let _ = DwmFlush();
                } else {
                    let _ = MsgWaitForMultipleObjects(None, false, 32, QS_ALLINPUT);
                }
            }
        }

        let _ = UnregisterHotKey(hwnd, HOTKEY_ALT_SPACE);
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
        drop(runtime);
        RoUninitialize();
    }
}

fn sync_window_offset(rt: &mut AppRuntime) {
    let dx = (rt.state.motion.pos_x.value * rt.glass.dpi_scale).round() as i32;
    let dy = (rt.state.motion.pos_y.value * rt.glass.dpi_scale).round() as i32;
    if (dx, dy) != rt.applied_pos {
        rt.applied_pos = (dx, dy);
        unsafe {
            let _ = SetWindowPos(
                rt.state.hwnd,
                HWND_TOPMOST,
                rt.base_x + dx,
                rt.base_y + dy,
                0,
                0,
                SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOZORDER,
            );
        }
    }
}

fn primary_monitor_rect() -> (i32, i32, i32, i32) {
    unsafe {
        let hmon = MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY);
        let mut info = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if GetMonitorInfoW(hmon, &mut info).as_bool() {
            let r = info.rcMonitor;
            (r.left, r.top, r.right - r.left, r.bottom - r.top)
        } else {
            (0, 0, 1920, 1080)
        }
    }
}

unsafe extern "system" fn wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if msg == WM_NCCREATE {
        let cs = &*(lparam.0 as *const CREATESTRUCTW);
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, cs.lpCreateParams as isize);
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }

    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut AppRuntime;
    if ptr.is_null() {
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }
    let rt = &mut *ptr;

    match msg {
        WM_CREATE => LRESULT(0),
        WM_DISPLAYCHANGE => {
            let (mx, my, mw, mh) = primary_monitor_rect();
            rt.mon_x = mx;
            rt.mon_y = my;
            rt.mon_w = mw;
            rt.mon_h = mh;
            let wr = rt.glass.window_rect(mx, my, mw);
            rt.base_x = wr.left;
            rt.base_y = wr.top;
            rt.applied_pos = (0, 0);
            rt.state.motion.pos_x.snap(0.0);
            rt.state.motion.pos_y.snap(0.0);
            let _ = SetWindowPos(
                hwnd,
                HWND_TOPMOST,
                wr.left,
                wr.top,
                wr.right - wr.left,
                wr.bottom - wr.top,
                SWP_NOACTIVATE,
            );
            rt.dirty = true;
            LRESULT(0)
        }
        WM_NCHITTEST => {
            let sx = (lparam.0 & 0xFFFF) as i16 as f32;
            let sy = ((lparam.0 >> 16) & 0xFFFF) as i16 as f32;
            let mut wr = windows::Win32::Foundation::RECT::default();
            let _ = windows::Win32::UI::WindowsAndMessaging::GetWindowRect(hwnd, &mut wr);
            let dip_x = (sx - wr.left as f32) / rt.glass.dpi_scale;
            let dip_y = (sy - wr.top as f32) / rt.glass.dpi_scale;
            if rt.state.visible && rt.state.current_pill_rect().contains(dip_x, dip_y) {
                LRESULT(HTCLIENT as isize)
            } else {
                LRESULT(HTNOWHERE as isize)
            }
        }
        WM_MOUSEMOVE => {
            let dip_x = (lparam.0 & 0xFFFF) as i16 as f32 / rt.glass.dpi_scale;
            let dip_y = ((lparam.0 >> 16) & 0xFFFF) as i16 as f32 / rt.glass.dpi_scale;
            rt.state.cursor_x = dip_x;
            rt.state.cursor_y = dip_y;

            if rt.state.dragging_volume {
                rt.state.set_volume_at_x(dip_x);
                rt.dirty = true;
                return LRESULT(0);
            }

            if rt.mouse_down_candidate {
                let mut cur_pt = POINT::default();
                let _ = GetCursorPos(&mut cur_pt);
                let dx_px = cur_pt.x - rt.drag_start_screen.x;
                let dy_px = cur_pt.y - rt.drag_start_screen.y;
                if !rt.dragging_window && (dx_px.abs() > 5 || dy_px.abs() > 5) {
                    rt.dragging_window = true;
                    rt.last_drag_x = cur_pt.x;
                    let _ = SetCapture(hwnd);
                }
                if rt.dragging_window {
                    let s = rt.glass.dpi_scale;
                    let (min_x, max_x, max_y) = drag_bounds_dip(rt);
                    let nx = (rt.drag_origin_pos.0 + dx_px as f32 / s).clamp(min_x, max_x);
                    let ny = (rt.drag_origin_pos.1 + dy_px as f32 / s).clamp(0.0, max_y);
                    rt.state.motion.pos_x.set_target(nx);
                    rt.state.motion.pos_y.set_target(ny);

                    let vx = (cur_pt.x - rt.last_drag_x) as f32;
                    rt.last_drag_x = cur_pt.x;
                    if vx.abs() > 1.5 {
                        rt.state.motion.jelly_w.velocity += vx.abs().min(18.0) * 6.0;
                        rt.state.motion.jelly_h.velocity -= vx.abs().min(18.0) * 2.5;
                    }
                    rt.dirty = true;
                    return LRESULT(0);
                }
            }

            if !rt.tracking_mouse {
                let mut tme = TRACKMOUSEEVENT {
                    cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE,
                    hwndTrack: hwnd,
                    dwHoverTime: 0,
                };
                if TrackMouseEvent(&mut tme).is_ok() {
                    rt.tracking_mouse = true;
                }
            }

            let over = rt.state.current_pill_rect().contains(dip_x, dip_y);
            if over != rt.state.hovered {
                rt.state.hovered = over;
                rt.state.motion.hover.set_target(if over { 1.0 } else { 0.0 });
                rt.state.sync_targets();
            }
            rt.dirty = true;
            LRESULT(0)
        }
        WM_MOUSELEAVE => {
            rt.tracking_mouse = false;
            if rt.state.hovered {
                rt.state.hovered = false;
                rt.state.motion.hover.set_target(0.0);
                rt.state.sync_targets();
                rt.dirty = true;
            }
            LRESULT(0)
        }
        WM_MOUSEWHEEL => {
            let delta = ((wparam.0 >> 16) & 0xFFFF) as i16;
            if rt.state.mode == IslandMode::Expanded && rt.state.active_tab == ActiveTab::Search {
                let rows = if delta > 0 { -1 } else { 1 };
                rt.state.scroll_search(rows);
            } else if rt.state.mode == IslandMode::Expanded
                && rt.state.active_tab == ActiveTab::Clipboard
            {
                let rows = if delta > 0 { -1 } else { 1 };
                rt.state.scroll_clipboard(rows);
            } else {
                let step = if delta > 0 { 0.05 } else { -0.05 };
                rt.state.adjust_volume(step);
            }
            rt.dirty = true;
            LRESULT(0)
        }
        WM_MBUTTONDOWN => {
            if rt.state.mode == IslandMode::Collapsed {
                let dip_x = (lparam.0 & 0xFFFF) as i16 as f32 / rt.glass.dpi_scale;
                let dip_y = ((lparam.0 >> 16) & 0xFFFF) as i16 as f32 / rt.glass.dpi_scale;
                if rt.state.current_pill_rect().contains(dip_x, dip_y) {
                    rt.state.volume = rt.state.audio.toggle_mute();
                    rt.state.motion.vol_fill.set_target(rt.state.volume.level);
                    rt.state.volume_hud_until =
                        Some(Instant::now() + Duration::from_millis(1450));
                    rt.state.sync_targets();
                    rt.dirty = true;
                }
            }
            LRESULT(0)
        }
        WM_LBUTTONDOWN => {
            let dip_x = (lparam.0 & 0xFFFF) as i16 as f32 / rt.glass.dpi_scale;
            let dip_y = ((lparam.0 >> 16) & 0xFFFF) as i16 as f32 / rt.glass.dpi_scale;
            let target = rt.state.hit_test(dip_x, dip_y);
            rt.state.pressed_target = if matches!(target, ActionTarget::None) {
                None
            } else {
                Some(target)
            };

            let draggable = matches!(target, ActionTarget::Pill);
            if draggable {
                let mut pt = POINT::default();
                let _ = GetCursorPos(&mut pt);
                rt.mouse_down_candidate = true;
                rt.dragging_window = false;
                rt.drag_start_screen = pt;
                rt.drag_origin_pos = (rt.state.motion.pos_x.target, rt.state.motion.pos_y.target);
            } else {
                handle_click(rt, target, dip_x);
                rt.dirty = true;
            }
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            rt.state.pressed_target = None;
            if rt.state.dragging_volume {
                rt.state.dragging_volume = false;
                let _ = ReleaseCapture();
            }
            if rt.mouse_down_candidate {
                rt.mouse_down_candidate = false;
                if rt.dragging_window {
                    rt.dragging_window = false;
                    let _ = ReleaseCapture();
                } else {
                    let dip_x = (lparam.0 & 0xFFFF) as i16 as f32 / rt.glass.dpi_scale;
                    let dip_y = ((lparam.0 >> 16) & 0xFFFF) as i16 as f32 / rt.glass.dpi_scale;
                    let target = rt.state.hit_test(dip_x, dip_y);
                    handle_click(rt, target, dip_x);
                    rt.dirty = true;
                }
            }
            LRESULT(0)
        }
        WM_LBUTTONDBLCLK => {
            let dip_x = (lparam.0 & 0xFFFF) as i16 as f32 / rt.glass.dpi_scale;
            let dip_y = ((lparam.0 >> 16) & 0xFFFF) as i16 as f32 / rt.glass.dpi_scale;
            if rt.state.hit_test(dip_x, dip_y) == ActionTarget::Pill {
                rt.state.center_island();
                rt.dirty = true;
            }
            LRESULT(0)
        }
        WM_RBUTTONUP => {
            let cmd = rt.tray.show_context_menu(
                rt.state.config.lang,
                rt.state.config.autostart,
                rt.state.visible,
            );
            if let Some(c) = cmd {
                handle_menu_cmd(rt, c);
            }
            LRESULT(0)
        }
        WM_INPUT => {
            if rt.state.config.side_button_dodge && rt.state.visible {
                let mut raw = RAWINPUT::default();
                let mut size = std::mem::size_of::<RAWINPUT>() as u32;
                let read = GetRawInputData(
                    HRAWINPUT(lparam.0 as *mut _),
                    RID_INPUT,
                    Some(&mut raw as *mut _ as *mut _),
                    &mut size,
                    std::mem::size_of::<RAWINPUTHEADER>() as u32,
                );
                if read != u32::MAX && raw.header.dwType == RIM_TYPEMOUSE.0 {
                    let flags = raw.data.mouse.Anonymous.Anonymous.usButtonFlags as u32;
                    if (flags & (RI_MOUSE_BUTTON_4_DOWN | RI_MOUSE_BUTTON_5_DOWN)) != 0
                        && rt.last_dodge.elapsed() >= Duration::from_millis(140)
                    {
                        rt.last_dodge = Instant::now();
                        let mut pt = POINT::default();
                        let _ = GetCursorPos(&mut pt);
                        perform_jelly_dodge(rt, pt.x as f32);
                        rt.dirty = true;
                    }
                }
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_APP_JELLY_DODGE => {
            if rt.state.config.side_button_dodge && rt.state.visible {
                let cx = (lparam.0 & 0xFFFF) as i16 as f32;
                perform_jelly_dodge(rt, cx);
                rt.dirty = true;
            }
            LRESULT(0)
        }
        WM_HOTKEY if wparam.0 as i32 == HOTKEY_ALT_SPACE => {
            toggle_search(rt);
            LRESULT(0)
        }
        WM_ACTIVATE => {
            // Collapse automatically when user clicks away to another window.
            let active = (wparam.0 & 0xFFFF) as u32;
            if active == 0 && rt.state.mode != IslandMode::Collapsed {
                rt.state.set_mode(IslandMode::Collapsed);
                set_activatable(hwnd, false);
                rt.dirty = true;
            }
            LRESULT(0)
        }
        WM_KEYDOWN => {
            handle_keydown(rt, wparam.0 as u16);
            rt.dirty = true;
            LRESULT(0)
        }
        WM_CHAR => {
            if rt.state.mode == IslandMode::Expanded {
                let code = wparam.0 as u32;
                if let Some(ch) = char::from_u32(code) {
                    if !ch.is_control() {
                        if rt.state.active_tab == ActiveTab::Search {
                            rt.state.query.push(ch);
                            rt.state.selected_idx = 0;
                            rt.state.search_scroll = 0;
                            rt.state.caret_epoch = Instant::now();
                            rt.state.refresh_search();
                            rt.dirty = true;
                        } else if rt.state.active_tab == ActiveTab::Clipboard
                            && rt.state.clip_search_focused
                        {
                            rt.state.clip_query.push(ch);
                            rt.state.clip_scroll = 0;
                            rt.state.caret_epoch = Instant::now();
                            rt.dirty = true;
                        } else if rt.state.active_tab == ActiveTab::Settings
                            && rt.state.config.lang == crate::i18n::Lang::Uk
                        {
                            if !rt.state.alert_search_focused {
                                rt.state.open_alert_search();
                            }
                            rt.state.alert_query.push(ch);
                            rt.state.alert_selected_idx = 0;
                            rt.state.caret_epoch = Instant::now();
                            rt.state.refresh_alert_search();
                            rt.dirty = true;
                        }
                    }
                }
            }
            LRESULT(0)
        }
        WM_CLIPBOARDUPDATE => {
            rt.state.clipboard.capture_current(hwnd);
            if rt.state.mode == IslandMode::Expanded && rt.state.active_tab == ActiveTab::Clipboard
            {
                rt.dirty = true;
            }
            LRESULT(0)
        }
        WM_TRAYICON => {
            let ev = (lparam.0 & 0xFFFF) as u32;
            if ev == WM_RBUTTONUP {
                if let Some(c) = rt.tray.show_context_menu(
                    rt.state.config.lang,
                    rt.state.config.autostart,
                    rt.state.visible,
                ) {
                    handle_menu_cmd(rt, c);
                }
            } else if ev == WM_LBUTTONUP {
                toggle_search(rt);
            }
            LRESULT(0)
        }
        WM_DESTROY => {
            PostQuitMessage(0);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

fn drag_bounds_dip(rt: &AppRuntime) -> (f32, f32, f32) {
    let s = rt.glass.dpi_scale;
    let mon_w_dip = rt.mon_w as f32 / s;
    let mon_h_dip = rt.mon_h as f32 / s;
    let pill = rt.state.current_pill_rect();
    let half_span = (mon_w_dip - pill.w) * 0.5 - 8.0;
    let bound_x = half_span.max(0.0);
    let max_y = (mon_h_dip - pill.h - 24.0).max(0.0);
    (-bound_x, bound_x, max_y)
}

fn perform_jelly_dodge(rt: &mut AppRuntime, cursor_screen_x: f32) {
    let s = rt.glass.dpi_scale;
    let pill = rt.state.current_pill_rect();
    let pill_center_screen_x =
        (rt.base_x as f32 + rt.state.motion.pos_x.target * s) + (CANVAS_W_DIP * 0.5) * s;

    let step = pill.w + 20.0;
    let mut dir = if cursor_screen_x <= pill_center_screen_x {
        1.0
    } else {
        -1.0
    };

    let (min_x, max_x, _) = drag_bounds_dip(rt);
    let cur_x = rt.state.motion.pos_x.target;
    let mut next_x = cur_x + dir * step;
    if next_x > max_x {
        dir = -1.0;
        next_x = (cur_x - step).max(min_x);
    } else if next_x < min_x {
        dir = 1.0;
        next_x = (cur_x + step).min(max_x);
    }

    rt.state.motion.pos_x.set_target(next_x);
    rt.state.motion.trigger_jelly_impulse(dir);
}

fn set_activatable(hwnd: HWND, activatable: bool) {
    unsafe {
        let mut ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        let flag = WS_EX_NOACTIVATE.0 as isize;
        if activatable {
            ex &= !flag;
        } else {
            ex |= flag;
        }
        SetWindowLongPtrW(hwnd, GWL_EXSTYLE, ex);
        let _ = SetWindowPos(
            hwnd,
            None,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
        );
    }
}

fn toggle_search(rt: &mut AppRuntime) {
    if !rt.state.visible {
        rt.state.visible = true;
        rt.glass.show_backdrop();
        unsafe {
            let _ = ShowWindow(rt.state.hwnd, SW_SHOWNOACTIVATE);
        }
    }
    if rt.state.mode == IslandMode::Expanded && rt.state.active_tab == ActiveTab::Search {
        rt.state.set_mode(IslandMode::Collapsed);
        set_activatable(rt.state.hwnd, false);
        unsafe {
            if !rt.prev_foreground.is_invalid() {
                let _ = SetForegroundWindow(rt.prev_foreground);
            }
        }
    } else {
        unsafe {
            rt.prev_foreground = GetForegroundWindow();
        }
        set_activatable(rt.state.hwnd, true);
        rt.state.open_tab(ActiveTab::Search);
        unsafe {
            let _ = SetForegroundWindow(rt.state.hwnd);
        }
    }
    rt.dirty = true;
}

fn handle_click(rt: &mut AppRuntime, target: ActionTarget, dip_x: f32) {
    match target {
        ActionTarget::Pill => {
            if rt.state.mode == IslandMode::Collapsed {
                unsafe {
                    rt.prev_foreground = GetForegroundWindow();
                }
                set_activatable(rt.state.hwnd, true);
                rt.state.open_tab(ActiveTab::Now);
                unsafe {
                    let _ = SetForegroundWindow(rt.state.hwnd);
                }
            }
        }
        ActionTarget::CloseBtn => {
            rt.state.set_mode(IslandMode::Collapsed);
            set_activatable(rt.state.hwnd, false);
        }
        ActionTarget::Tab(tab) => {
            set_activatable(rt.state.hwnd, true);
            rt.state.open_tab(tab);
            unsafe {
                let _ = SetForegroundWindow(rt.state.hwnd);
            }
        }
        ActionTarget::MediaPrev => rt.state.media.send(MediaCmd::Prev),
        ActionTarget::MediaPlayPause => rt.state.media.send(MediaCmd::PlayPause),
        ActionTarget::MediaNext => rt.state.media.send(MediaCmd::Next),
        ActionTarget::VolMute => {
            rt.state.volume = rt.state.audio.toggle_mute();
            rt.state.motion.vol_fill.set_target(rt.state.volume.level);
        }
        ActionTarget::VolSlider => {
            rt.state.dragging_volume = true;
            unsafe {
                let _ = SetCapture(rt.state.hwnd);
            }
            rt.state.set_volume_at_x(dip_x);
        }
        ActionTarget::TimerToggle => rt.state.timer.toggle_pause(),
        ActionTarget::TimerReset => rt.state.timer.reset(),
        ActionTarget::TimerPreset(mins) => rt.state.timer.start_minutes(mins),
        ActionTarget::TimeSub(sub) => {
            rt.state.time_sub = sub;
            rt.state.sync_targets();
        }
        ActionTarget::StopwatchToggle => rt.state.stopwatch.toggle(),
        ActionTarget::StopwatchLap => rt.state.stopwatch.lap(),
        ActionTarget::StopwatchReset => rt.state.stopwatch.reset(),
        ActionTarget::ZoneRemove(idx) => {
            if idx < rt.state.config.extra_timezones.len() {
                rt.state.config.extra_timezones.remove(idx);
                config::save(&rt.state.config);
            }
        }
        ActionTarget::ZoneAddPreset(idx) => {
            if let Some(z) = zone_preset(idx) {
                if !rt
                    .state
                    .config
                    .extra_timezones
                    .iter()
                    .any(|e| e.label == z.label)
                {
                    if rt.state.config.extra_timezones.len() >= 3 {
                        rt.state.config.extra_timezones.pop();
                    }
                    rt.state.config.extra_timezones.insert(0, z);
                    config::save(&rt.state.config);
                }
            }
        }
        ActionTarget::ZoneCustomDec => {
            rt.state.custom_tz_hours = (rt.state.custom_tz_hours - 1).clamp(-12, 14);
        }
        ActionTarget::ZoneCustomInc => {
            rt.state.custom_tz_hours = (rt.state.custom_tz_hours + 1).clamp(-12, 14);
        }
        ActionTarget::ZoneCustomAdd => {
            let h = rt.state.custom_tz_hours;
            let lbl = if h >= 0 {
                format!("UTC+{}", h)
            } else {
                format!("UTC{}", h)
            };
            if !rt
                .state
                .config
                .extra_timezones
                .iter()
                .any(|e| e.offset_minutes == h * 60)
            {
                if rt.state.config.extra_timezones.len() >= 3 {
                    rt.state.config.extra_timezones.pop();
                }
                rt.state.config.extra_timezones.insert(
                    0,
                    config::WorldZone {
                        label: lbl,
                        offset_minutes: h * 60,
                    },
                );
                config::save(&rt.state.config);
            }
        }
        ActionTarget::SearchCalcBanner => {
            if let Some(res) = rt.state.calc_result.clone() {
                if rt.state.clipboard.copy_to_clipboard(rt.state.hwnd, &res) {
                    let msg = format!("{}: {}", tr(rt.state.config.lang, "toast_copied"), res);
                    rt.state.show_toast(msg);
                    rt.state.set_mode(IslandMode::Collapsed);
                    set_activatable(rt.state.hwnd, false);
                }
            }
        }
        ActionTarget::SearchRow(i) => {
            rt.state.selected_idx = i;
            rt.state.execute_search_selection(false);
            if rt.state.mode == IslandMode::Collapsed {
                set_activatable(rt.state.hwnd, false);
            }
        }
        ActionTarget::ClipRow(i) => {
            if let Some(item) = rt.state.clipboard.items.get(i).cloned() {
                if rt.state.clipboard.copy_to_clipboard(rt.state.hwnd, &item.text) {
                    rt.state
                        .show_toast(tr(rt.state.config.lang, "toast_copied"));
                    rt.state.set_mode(IslandMode::Collapsed);
                    set_activatable(rt.state.hwnd, false);
                }
            }
        }
        ActionTarget::ClipPin(i) => {
            rt.state.clipboard.toggle_pin(i);
            rt.state.clip_scroll = 0;
        }
        ActionTarget::ClipDelete(i) => {
            rt.state.clipboard.remove(i);
        }
        ActionTarget::ClipClear => {
            rt.state.clipboard.clear_unpinned();
            rt.state.clip_scroll = 0;
            rt.state
                .show_toast(tr(rt.state.config.lang, "clip_cleared"));
        }
        ActionTarget::ClipSearchBox => {
            rt.state.clip_search_focused = true;
            rt.state.caret_epoch = Instant::now();
        }
        ActionTarget::ClipSearchClear => {
            rt.state.clip_query.clear();
            rt.state.clip_scroll = 0;
            rt.state.caret_epoch = Instant::now();
        }
        ActionTarget::SetLang(lang) => {
            rt.state.config.lang = lang;
            config::save(&rt.state.config);
            if lang != crate::i18n::Lang::Uk {
                rt.state.close_alert_search();
            }
            rt.state.alerts.set_enabled(lang == crate::i18n::Lang::Uk);
            rt.state.sync_targets();
        }
        ActionTarget::SetTheme(th) => {
            rt.state.config.theme = th;
            config::save(&rt.state.config);
        }
        ActionTarget::SetDesignStyle(st) => {
            rt.state.config.design_style = st;
            config::save(&rt.state.config);
            rt.state.sync_targets();
        }
        ActionTarget::ToggleAutostart => {
            rt.state.toggle_autostart();
        }
        ActionTarget::ToggleSideDodge => {
            rt.state.config.side_button_dodge = !rt.state.config.side_button_dodge;
            config::save(&rt.state.config);
        }
        ActionTarget::ToggleAutoUpdate => {
            rt.state.config.auto_update = !rt.state.config.auto_update;
            config::save(&rt.state.config);
        }
        ActionTarget::CheckUpdatesNow => {
            if rt.state.config.update_url.trim().is_empty() {
                rt.state.config.update_url = config::DEFAULT_UPDATE_URL.to_string();
                config::save(&rt.state.config);
            }
            rt.state
                .updater
                .check_now(rt.state.config.update_url.clone(), true);
        }
        ActionTarget::CenterIsland => {
            rt.state.center_island();
        }
        ActionTarget::OpenPatreon => {
            crate::indexer::open_path("https://www.patreon.com/c/grassisland");
        }
        ActionTarget::OpenMonobank => {
            crate::indexer::open_path("https://send.monobank.ua/jar/JyuX1kbDe");
        }
        ActionTarget::CopyMonoCard => {
            if rt
                .state
                .clipboard
                .copy_to_clipboard(rt.state.hwnd, "4874100033500144")
            {
                rt.state
                    .show_toast(tr(rt.state.config.lang, "toast_card_copied"));
            }
        }
        ActionTarget::AlertSearchBox => {
            rt.state.open_alert_search();
        }
        ActionTarget::AlertSearchClear => {
            if rt.state.alert_query.is_empty() {
                rt.state.close_alert_search();
            } else {
                rt.state.alert_query.clear();
                rt.state.alert_selected_idx = 0;
                rt.state.caret_epoch = Instant::now();
                rt.state.refresh_alert_search();
            }
        }
        ActionTarget::AlertPickRow(idx) => {
            rt.state.pick_alert_row(idx);
        }
        ActionTarget::AlertHistoryToggle => {
            rt.state.toggle_alert_history();
        }
        ActionTarget::None => {}
    }
}

fn handle_keydown(rt: &mut AppRuntime, vk: u16) {
    let ctrl = unsafe { (GetKeyState(VK_CONTROL.0 as i32) as u16 & 0x8000) != 0 };
    let shift = unsafe { (GetKeyState(VK_SHIFT.0 as i32) as u16 & 0x8000) != 0 };

    if vk == VK_ESCAPE.0 {
        if rt.state.mode == IslandMode::Expanded
            && rt.state.active_tab == ActiveTab::Settings
            && rt.state.alert_search_focused
        {
            rt.state.close_alert_search();
            return;
        }
        if rt.state.mode == IslandMode::Expanded
            && rt.state.active_tab == ActiveTab::Settings
            && rt.state.alert_history_open
        {
            rt.state.alert_history_open = false;
            return;
        }
        if rt.state.mode == IslandMode::Expanded
            && rt.state.active_tab == ActiveTab::Clipboard
            && rt.state.clip_search_focused
        {
            if !rt.state.clip_query.is_empty() {
                rt.state.clip_query.clear();
                rt.state.clip_scroll = 0;
            } else {
                rt.state.clip_search_focused = false;
            }
            return;
        }
        rt.state.set_mode(IslandMode::Collapsed);
        set_activatable(rt.state.hwnd, false);
        return;
    }

    if rt.state.mode != IslandMode::Expanded {
        return;
    }

    if vk == VK_TAB.0 {
        let all = [
            ActiveTab::Now,
            ActiveTab::Search,
            ActiveTab::System,
            ActiveTab::Time,
            ActiveTab::Clipboard,
            ActiveTab::Settings,
        ];
        let pos = all.iter().position(|t| *t == rt.state.active_tab).unwrap_or(0);
        let next_pos = if shift {
            (pos + all.len() - 1) % all.len()
        } else {
            (pos + 1) % all.len()
        };
        rt.state.open_tab(all[next_pos]);
        return;
    }

    if rt.state.active_tab == ActiveTab::Settings && rt.state.alert_search_focused {
        if vk == VK_BACK.0 {
            if ctrl {
                rt.state.alert_query.clear();
            } else {
                rt.state.alert_query.pop();
            }
            rt.state.alert_selected_idx = 0;
            rt.state.caret_epoch = Instant::now();
            rt.state.refresh_alert_search();
        } else if vk == VK_DOWN.0 {
            if !rt.state.alert_search_rows.is_empty() {
                rt.state.alert_selected_idx =
                    (rt.state.alert_selected_idx + 1) % rt.state.alert_search_rows.len();
            }
        } else if vk == VK_UP.0 {
            if !rt.state.alert_search_rows.is_empty() {
                let len = rt.state.alert_search_rows.len();
                rt.state.alert_selected_idx = (rt.state.alert_selected_idx + len - 1) % len;
            }
        } else if vk == VK_RETURN.0 {
            rt.state.pick_alert_row(rt.state.alert_selected_idx);
        } else if ctrl && vk == b'V' as u16 {
            if let Some(txt) = clipboard::read_clipboard_text(rt.state.hwnd) {
                let clean = txt.replace(['\r', '\n'], " ");
                rt.state.alert_query.push_str(&clean);
                rt.state.alert_selected_idx = 0;
                rt.state.caret_epoch = Instant::now();
                rt.state.refresh_alert_search();
            }
        }
        return;
    }

    if rt.state.active_tab == ActiveTab::Clipboard && rt.state.clip_search_focused {
        if vk == VK_BACK.0 {
            if ctrl {
                rt.state.clip_query.clear();
            } else {
                rt.state.clip_query.pop();
            }
            rt.state.clip_scroll = 0;
            rt.state.caret_epoch = Instant::now();
        } else if ctrl && vk == b'V' as u16 {
            if let Some(txt) = clipboard::read_clipboard_text(rt.state.hwnd) {
                let clean = txt.replace(['\r', '\n'], " ");
                rt.state.clip_query.push_str(&clean);
                rt.state.clip_scroll = 0;
                rt.state.caret_epoch = Instant::now();
            }
        }
        return;
    }

    if rt.state.active_tab != ActiveTab::Search {
        return;
    }

    if vk == VK_BACK.0 {
        if ctrl {
            rt.state.query.clear();
        } else {
            rt.state.query.pop();
        }
        rt.state.selected_idx = 0;
        rt.state.search_scroll = 0;
        rt.state.caret_epoch = Instant::now();
        rt.state.refresh_search();
    } else if vk == VK_DOWN.0 {
        if !rt.state.search_rows.is_empty() {
            rt.state.selected_idx = (rt.state.selected_idx + 1) % rt.state.search_rows.len();
            rt.state.ensure_search_scroll();
            rt.state.sync_targets();
        }
    } else if vk == VK_UP.0 {
        if !rt.state.search_rows.is_empty() {
            let len = rt.state.search_rows.len();
            rt.state.selected_idx = (rt.state.selected_idx + len - 1) % len;
            rt.state.ensure_search_scroll();
            rt.state.sync_targets();
        }
    } else if vk == VK_RETURN.0 {
        rt.state.execute_search_selection(ctrl);
        if rt.state.mode == IslandMode::Collapsed {
            set_activatable(rt.state.hwnd, false);
        }
    } else if ctrl && vk == b'C' as u16 {
        rt.state.copy_search_selection();
    } else if ctrl && vk == b'V' as u16 {
        if let Some(txt) = clipboard::read_clipboard_text(rt.state.hwnd) {
            let clean = txt.replace(['\r', '\n'], " ");
            rt.state.query.push_str(&clean);
            rt.state.selected_idx = 0;
            rt.state.search_scroll = 0;
            rt.state.caret_epoch = Instant::now();
            rt.state.refresh_search();
        }
    }
}

fn handle_menu_cmd(rt: &mut AppRuntime, cmd: usize) {
    match cmd {
        MENU_SEARCH => toggle_search(rt),
        MENU_CENTER => {
            rt.state.center_island();
            rt.dirty = true;
        }
        MENU_TOGGLE_SHOW => {
            rt.state.visible = !rt.state.visible;
            if rt.state.visible {
                rt.glass.show_backdrop();
                unsafe {
                    let _ = ShowWindow(rt.state.hwnd, SW_SHOWNOACTIVATE);
                }
                rt.dirty = true;
            } else {
                rt.state.set_mode(IslandMode::Collapsed);
                set_activatable(rt.state.hwnd, false);
                rt.glass.hide_region();
                unsafe {
                    let _ = ShowWindow(rt.state.hwnd, SW_HIDE);
                }
            }
        }
        MENU_AUTOSTART => {
            rt.state.toggle_autostart();
            rt.dirty = true;
        }
        MENU_REINDEX => {
            rt.state.indexer.reindex(rt.state.config.extra_dirs.clone());
            rt.state
                .show_toast(tr(rt.state.config.lang, "toast_reindex"));
            rt.dirty = true;
        }
        MENU_EXIT => {
            rt.state.should_quit = true;
        }
        _ => {}
    }
}
