use crate::window::policy::WindowRect;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OverlayDisplayOptions {
    pub rect: Option<WindowRect>,
    pub click_through: bool,
    pub style_changed: bool,
    pub focus_window: bool,
}

#[cfg(windows)]
mod imp {
    use std::mem::size_of;
    use std::ptr;
    use std::sync::{Arc, OnceLock};

    use tauri::WebviewWindow;
    use tokio::sync::Notify;
    use tracing::warn;
    use windows::Win32::Foundation::{CloseHandle, HWND, LPARAM, POINT, RECT};
    use windows::Win32::Graphics::Gdi::{
        ClientToScreen, GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow,
    };
    use windows::Win32::System::Threading::{
        OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
        QueryFullProcessImageNameW,
    };
    use windows::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent};
    use windows::Win32::UI::WindowsAndMessaging::{
        DispatchMessageW, EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_MINIMIZEEND,
        EVENT_SYSTEM_MINIMIZESTART, EnumWindows, FindWindowW, GWL_EXSTYLE, GetClassNameW,
        GetClientRect, GetForegroundWindow, GetMessageW, GetWindowLongPtrW, GetWindowRect,
        GetWindowThreadProcessId, HWND_TOPMOST, IsIconic, IsWindowVisible, MSG, SWP_FRAMECHANGED,
        SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOOWNERZORDER, SWP_NOSIZE, SWP_NOZORDER,
        SetForegroundWindow, SetWindowLongPtrW, SetWindowPos, TranslateMessage, WINDOW_EX_STYLE,
        WINEVENT_OUTOFCONTEXT, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
        WS_EX_TRANSPARENT,
    };
    use windows::core::{BOOL, PWSTR, w};

    use super::OverlayDisplayOptions;
    use crate::window::policy::{GameWindowState, WindowRect, is_league_game_executable};

    static FOCUS_NOTIFY: OnceLock<Arc<Notify>> = OnceLock::new();

    #[derive(Default)]
    struct EnumSearch {
        found: Option<HWND>,
    }

    fn tauri_hwnd(window: &WebviewWindow) -> Option<HWND> {
        window.hwnd().ok().map(|raw| HWND(raw.0))
    }

    fn style_bits(flag: WINDOW_EX_STYLE) -> isize {
        isize::try_from(flag.0).unwrap_or(0)
    }

    fn process_image_path(pid: u32) -> Option<String> {
        if pid == 0 {
            return None;
        }
        let handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }.ok()?;
        let mut buffer = [0_u16; 1024];
        let mut size = u32::try_from(buffer.len()).unwrap_or(1024);
        let queried = unsafe {
            QueryFullProcessImageNameW(
                handle,
                PROCESS_NAME_WIN32,
                PWSTR(buffer.as_mut_ptr()),
                &raw mut size,
            )
        };
        let _ = unsafe { CloseHandle(handle) };
        queried.ok()?;
        let len = usize::try_from(size).ok()?;
        String::from_utf16(buffer.get(..len)?).ok()
    }

    fn is_league_window(hwnd: HWND) -> bool {
        if !unsafe { IsWindowVisible(hwnd) }.as_bool() {
            return false;
        }
        let mut pid = 0_u32;
        let _ = unsafe { GetWindowThreadProcessId(hwnd, Some(&raw mut pid)) };
        let Some(path) = process_image_path(pid) else {
            return false;
        };
        if !is_league_game_executable(&path) {
            return false;
        }
        let mut class_buf = [0_u16; 64];
        let len = unsafe { GetClassNameW(hwnd, &mut class_buf) };
        let class_name = usize::try_from(len)
            .ok()
            .and_then(|n| class_buf.get(..n))
            .map_or_default(String::from_utf16_lossy);
        class_name == "RiotWindowClass"
            || client_rect_in_screen(hwnd).is_some_and(WindowRect::is_usable)
    }

    unsafe extern "system" fn enum_league_window(hwnd: HWND, lparam: LPARAM) -> BOOL {
        if !is_league_window(hwnd) {
            return BOOL(1);
        }
        let ptr = ptr::with_exposed_provenance_mut::<EnumSearch>(lparam.0.cast_unsigned());
        if let Some(search) = unsafe { ptr.as_mut() } {
            search.found = Some(hwnd);
        }
        BOOL(0)
    }

    fn find_league_window() -> Option<HWND> {
        if let Ok(hwnd) =
            unsafe { FindWindowW(w!("RiotWindowClass"), w!("League of Legends (TM) Client")) }
            && is_league_window(hwnd)
        {
            return Some(hwnd);
        }
        let mut search = EnumSearch::default();
        let addr = ptr::from_mut(&mut search).expose_provenance().cast_signed();
        let _ = unsafe { EnumWindows(Some(enum_league_window), LPARAM(addr)) };
        search.found
    }

    fn client_rect_in_screen(hwnd: HWND) -> Option<WindowRect> {
        let mut client = RECT::default();
        unsafe { GetClientRect(hwnd, &raw mut client) }.ok()?;
        let mut top_left = POINT {
            x: client.left,
            y: client.top,
        };
        let mut bottom_right = POINT {
            x: client.right,
            y: client.bottom,
        };
        if !unsafe { ClientToScreen(hwnd, &raw mut top_left) }.as_bool()
            || !unsafe { ClientToScreen(hwnd, &raw mut bottom_right) }.as_bool()
        {
            return None;
        }
        let width = u32::try_from(bottom_right.x.saturating_sub(top_left.x)).ok()?;
        let height = u32::try_from(bottom_right.y.saturating_sub(top_left.y)).ok()?;
        let rect = WindowRect {
            x: top_left.x,
            y: top_left.y,
            width,
            height,
        };
        let monitor = unsafe { MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST) };
        let mut info = MONITORINFO {
            cbSize: u32::try_from(size_of::<MONITORINFO>()).unwrap_or(0),
            ..MONITORINFO::default()
        };
        if !monitor.is_invalid() && unsafe { GetMonitorInfoW(monitor, &raw mut info) }.as_bool() {
            let mon_w =
                u32::try_from(info.rcMonitor.right.saturating_sub(info.rcMonitor.left)).ok()?;
            let mon_h =
                u32::try_from(info.rcMonitor.bottom.saturating_sub(info.rcMonitor.top)).ok()?;
            let near_borderless = rect.width.abs_diff(mon_w) <= 2
                && rect.height.abs_diff(mon_h) <= 2
                && rect.x.abs_diff(info.rcMonitor.left) <= 2
                && rect.y.abs_diff(info.rcMonitor.top) <= 2;
            if near_borderless {
                return Some(WindowRect {
                    x: info.rcMonitor.left,
                    y: info.rcMonitor.top,
                    width: mon_w,
                    height: mon_h,
                });
            }
        }
        Some(rect)
    }

    fn window_rect_matches(hwnd: HWND, target: WindowRect) -> bool {
        let mut actual = RECT::default();
        if unsafe { GetWindowRect(hwnd, &raw mut actual) }.is_err() {
            return false;
        }
        let width = u32::try_from(actual.right.saturating_sub(actual.left)).unwrap_or(0);
        let height = u32::try_from(actual.bottom.saturating_sub(actual.top)).unwrap_or(0);
        actual.left == target.x
            && actual.top == target.y
            && width == target.width
            && height == target.height
    }

    #[must_use]
    pub fn query_game_window(overlay: &WebviewWindow) -> GameWindowState {
        let Some(game_hwnd) = find_league_window() else {
            return GameWindowState::NotFound;
        };
        if unsafe { IsIconic(game_hwnd) }.as_bool() {
            return GameWindowState::Minimized;
        }
        let Some(rect) = client_rect_in_screen(game_hwnd) else {
            return GameWindowState::NotFound;
        };
        let foreground = unsafe { GetForegroundWindow() };
        let overlay_hwnd = tauri_hwnd(overlay);
        GameWindowState::Visible {
            rect,
            focused: foreground == game_hwnd,
            overlay_focused: overlay_hwnd.is_some_and(|hwnd| foreground == hwnd),
        }
    }

    fn apply_win32_overlay_frame(hwnd: HWND, rect: Option<WindowRect>, click_through: bool) {
        let current = unsafe { GetWindowLongPtrW(hwnd, GWL_EXSTYLE) };
        let tool_flag = style_bits(WS_EX_TOOLWINDOW);
        let locked_flags = style_bits(WS_EX_LAYERED)
            | style_bits(WS_EX_TRANSPARENT)
            | style_bits(WS_EX_NOACTIVATE);
        let interactive_clear = style_bits(WS_EX_TRANSPARENT) | style_bits(WS_EX_NOACTIVATE);
        let updated = if click_through {
            current | tool_flag | locked_flags
        } else {
            (current | tool_flag) & !interactive_clear
        };
        if updated != current {
            let _ = unsafe { SetWindowLongPtrW(hwnd, GWL_EXSTYLE, updated) };
            let _ = unsafe {
                SetWindowPos(
                    hwnd,
                    None,
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_FRAMECHANGED | SWP_NOACTIVATE,
                )
            };
        }
        if let Some(target) = rect
            && !window_rect_matches(hwnd, target)
        {
            let cx = i32::try_from(target.width).unwrap_or(i32::MAX);
            let cy = i32::try_from(target.height).unwrap_or(i32::MAX);
            let _ = unsafe {
                SetWindowPos(
                    hwnd,
                    Some(HWND_TOPMOST),
                    target.x,
                    target.y,
                    cx,
                    cy,
                    SWP_NOACTIVATE | SWP_NOOWNERZORDER,
                )
            };
        }
    }

    pub fn anchor_and_show(window: &WebviewWindow, opts: OverlayDisplayOptions) {
        let was_visible = window.is_visible().unwrap_or(false);
        let needs_reposition = opts.rect.is_some_and(|target| {
            tauri_hwnd(window).is_none_or(|hwnd| !window_rect_matches(hwnd, target))
        });
        if opts.style_changed || !was_visible {
            let _ = window.set_focusable(!opts.click_through);
            let _ = window.set_ignore_cursor_events(opts.click_through);
        }
        if !was_visible {
            let _ = window.show();
        }
        if opts.style_changed || !was_visible || needs_reposition {
            let win_clone = window.clone();
            let _ = window.run_on_main_thread(move || {
                if let Some(hwnd) = tauri_hwnd(&win_clone) {
                    apply_win32_overlay_frame(hwnd, opts.rect, opts.click_through);
                }
            });
        }
        if opts.focus_window {
            let _ = window.set_focus();
        }
    }

    pub fn hide_native(window: &WebviewWindow) {
        let _ = window.hide();
    }

    pub fn focus_game_window() {
        if let Some(game_hwnd) = find_league_window()
            && !unsafe { IsIconic(game_hwnd) }.as_bool()
        {
            let _ = unsafe { SetForegroundWindow(game_hwnd) };
        }
    }

    fn install_win_event_hook(min_event: u32, max_event: u32) -> HWINEVENTHOOK {
        let callback: unsafe extern "system" fn(HWINEVENTHOOK, u32, HWND, i32, i32, u32, u32) = {
            unsafe extern "system" fn on_event(
                _: HWINEVENTHOOK,
                _: u32,
                _: HWND,
                _: i32,
                _: i32,
                _: u32,
                _: u32,
            ) {
                if let Some(notify) = FOCUS_NOTIFY.get() {
                    notify.notify_one();
                }
            }
            on_event
        };
        unsafe {
            SetWinEventHook(
                min_event,
                max_event,
                None,
                Some(callback),
                0,
                0,
                WINEVENT_OUTOFCONTEXT,
            )
        }
    }

    pub fn spawn_focus_watcher(notify: Arc<Notify>) {
        let _ = FOCUS_NOTIFY.set(notify);
        let spawned = std::thread::Builder::new()
            .name(String::from("scio-win32-focus"))
            .spawn(|| {
                let fg_hook =
                    install_win_event_hook(EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND);
                let min_hook =
                    install_win_event_hook(EVENT_SYSTEM_MINIMIZESTART, EVENT_SYSTEM_MINIMIZEEND);
                if fg_hook.is_invalid() && min_hook.is_invalid() {
                    warn!("hooks focus Win32 indisponibles");
                    return;
                }
                let mut msg = MSG::default();
                while unsafe { GetMessageW(&raw mut msg, None, 0, 0) }.0 > 0 {
                    let _ = unsafe { TranslateMessage(&raw const msg) };
                    let _ = unsafe { DispatchMessageW(&raw const msg) };
                }
                if !fg_hook.is_invalid() {
                    let _ = unsafe { UnhookWinEvent(fg_hook) };
                }
                if !min_hook.is_invalid() {
                    let _ = unsafe { UnhookWinEvent(min_hook) };
                }
            });
        if let Err(err) = spawned {
            warn!(%err, "impossible de démarrer le hook focus Win32");
        }
    }
}

#[cfg(not(windows))]
#[deny(unsafe_code)]
mod imp {
    use std::sync::Arc;

    use tauri::WebviewWindow;
    use tokio::sync::Notify;

    use super::OverlayDisplayOptions;
    use crate::window::policy::GameWindowState;

    #[must_use]
    pub const fn query_game_window(_overlay: &WebviewWindow) -> GameWindowState {
        GameWindowState::UnsupportedPlatform
    }

    pub fn anchor_and_show(window: &WebviewWindow, opts: OverlayDisplayOptions) {
        let was_visible = window.is_visible().unwrap_or(false);
        if opts.style_changed || !was_visible {
            let _ = window.set_ignore_cursor_events(opts.click_through);
        }
        if !was_visible {
            let _ = window.show();
        }
        if opts.focus_window {
            let _ = window.set_focus();
        }
    }

    pub fn hide_native(window: &WebviewWindow) {
        let _ = window.hide();
    }

    pub const fn focus_game_window() {}

    pub fn spawn_focus_watcher(_notify: Arc<Notify>) {}
}

pub use imp::{
    anchor_and_show, focus_game_window, hide_native, query_game_window, spawn_focus_watcher,
};
