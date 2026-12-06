use crate::window::policy::WindowRect;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OverlayFocusAction {
    None,
    FocusOverlay,
    RestoreGame,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CapturedFrame {
    pub width: usize,
    pub height: usize,
    pub bgra: Vec<u8>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OverlayDisplayOptions {
    pub rect: Option<WindowRect>,
    pub click_through: bool,
    pub focusable: bool,
    pub style_changed: bool,
    pub focus: OverlayFocusAction,
}

#[cfg(windows)]
pub const WEBVIEW2_BROWSER_ARGS: &str = concat!(
    "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection,",
    "Translate,OptimizationHints,MediaRouter,",
    "InterestFeedContentSuggestions,AutofillServerCommunication ",
    "--disable-crash-reporter ",
    "--disable-background-networking ",
    "--disable-component-update ",
    "--disable-domain-reliability ",
    "--disable-sync ",
    "--disable-default-apps ",
    "--disable-extensions ",
    "--no-first-run ",
    "--renderer-process-limit=1 ",
    "--js-flags=--max-old-space-size=96"
);

#[cfg(windows)]
mod imp {
    use std::mem::size_of;
    use std::ptr;
    use std::sync::atomic::{AtomicU16, AtomicU64, AtomicUsize, Ordering};
    use std::sync::{Arc, Mutex, OnceLock};

    use tauri::{AppHandle, WebviewWindow};
    use tokio::sync::Notify;
    use tracing::warn;
    use webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2_3;
    use webview2_com::TrySuspendCompletedHandler;
    use windows::Win32::Foundation::{CloseHandle, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
    use windows::Win32::Graphics::Gdi::{
        BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BitBlt, ClientToScreen, CreateCompatibleBitmap,
        CreateCompatibleDC, DIB_RGB_COLORS, DeleteDC, DeleteObject, GetDC, GetDIBits,
        GetMonitorInfoW, HBITMAP, HDC, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow,
        ReleaseDC, SRCCOPY, ScreenToClient, SelectObject,
    };
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::System::Threading::{
        AttachThreadInput, GetCurrentProcess, GetCurrentThread, GetCurrentThreadId, OpenProcess,
        PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
        SetProcessWorkingSetSize, SetThreadPriority, THREAD_PRIORITY_HIGHEST,
    };
    use windows::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent};
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        GetAsyncKeyState, VIRTUAL_KEY, VK_CONTROL, VK_LBUTTON, VK_LWIN, VK_MBUTTON, VK_MENU,
        VK_RBUTTON, VK_RWIN, VK_SHIFT, VK_XBUTTON1, VK_XBUTTON2,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        CallNextHookEx, DispatchMessageW, EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_MINIMIZEEND,
        EVENT_SYSTEM_MINIMIZESTART, EnumWindows, FindWindowW, GA_ROOT, GA_ROOTOWNER, GWL_EXSTYLE,
        GetAncestor, GetClassNameW, GetClientRect, GetCursorPos, GetForegroundWindow, GetMessageW,
        GetWindowLongPtrW, GetWindowRect, GetWindowThreadProcessId, HWND_TOPMOST, IsChild,
        IsIconic, IsWindowVisible, KBDLLHOOKSTRUCT, MSG, SWP_FRAMECHANGED, SWP_NOACTIVATE,
        SWP_NOMOVE, SWP_NOOWNERZORDER, SWP_NOSIZE, SWP_NOZORDER, SetForegroundWindow,
        SetWindowLongPtrW, SetWindowPos, SetWindowsHookExW, TranslateMessage, UnhookWindowsHookEx,
        WH_KEYBOARD_LL, WINDOW_EX_STYLE, WINEVENT_OUTOFCONTEXT, WM_KEYDOWN, WM_KEYUP,
        WM_SYSKEYDOWN, WM_SYSKEYUP, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
        WS_EX_TRANSPARENT,
    };
    use windows::core::{BOOL, Interface, PCWSTR, PWSTR, w};

    use super::{CapturedFrame, OverlayDisplayOptions, OverlayFocusAction};
    use crate::window::hotkeys::{
        CHORD_ALT, CHORD_CTRL, CHORD_SHIFT, CHORD_SUPER, HotkeyAction, KeyChord, run_hotkey_action,
    };
    use crate::window::hover::MouseState;
    use crate::window::policy::{GameWindowState, WindowRect, is_league_game_executable};

    static FOCUS_NOTIFY: OnceLock<Arc<Notify>> = OnceLock::new();
    static HOOK_APP: OnceLock<AppHandle> = OnceLock::new();
    static HOOK_BINDINGS: Mutex<Vec<(KeyChord, HotkeyAction)>> = Mutex::new(Vec::new());
    static BOUND_VK_MASK: [AtomicU64; 4] = [
        AtomicU64::new(0),
        AtomicU64::new(0),
        AtomicU64::new(0),
        AtomicU64::new(0),
    ];
    static OVERLAY_HWND: AtomicUsize = AtomicUsize::new(0);
    static LEAGUE_HWND: AtomicUsize = AtomicUsize::new(0);
    static HELD_HOTKEY: AtomicU16 = AtomicU16::new(0);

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

    fn is_same_or_descendant(parent: HWND, candidate: HWND) -> bool {
        if candidate.is_invalid() {
            return false;
        }
        candidate == parent
            || unsafe { IsChild(parent, candidate) }.as_bool()
            || unsafe { GetAncestor(candidate, GA_ROOT) } == parent
            || unsafe { GetAncestor(candidate, GA_ROOTOWNER) } == parent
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
        let mut class_buf = [0_u16; 64];
        let len = unsafe { GetClassNameW(hwnd, &mut class_buf) };
        let class_name = usize::try_from(len)
            .ok()
            .and_then(|n| class_buf.get(..n))
            .map_or_default(String::from_utf16_lossy);
        if class_name != "RiotWindowClass"
            && !client_rect_in_screen(hwnd).is_some_and(WindowRect::is_usable)
        {
            return false;
        }
        let mut pid = 0_u32;
        let _ = unsafe { GetWindowThreadProcessId(hwnd, Some(&raw mut pid)) };
        process_image_path(pid).is_some_and(|path| is_league_game_executable(&path))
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
        let cached = LEAGUE_HWND.load(Ordering::Acquire);
        if cached != 0 {
            let hwnd = HWND(ptr::with_exposed_provenance_mut(cached));
            if is_league_window(hwnd) {
                return Some(hwnd);
            }
            LEAGUE_HWND.store(0, Ordering::Release);
        }
        if let Ok(hwnd) =
            unsafe { FindWindowW(w!("RiotWindowClass"), w!("League of Legends (TM) Client")) }
            && is_league_window(hwnd)
        {
            LEAGUE_HWND.store(hwnd.0.expose_provenance(), Ordering::Release);
            return Some(hwnd);
        }
        let mut search = EnumSearch::default();
        let addr = ptr::from_mut(&mut search).expose_provenance().cast_signed();
        let _ = unsafe { EnumWindows(Some(enum_league_window), LPARAM(addr)) };
        if let Some(hwnd) = search.found {
            LEAGUE_HWND.store(hwnd.0.expose_provenance(), Ordering::Release);
        }
        search.found
    }

    #[must_use]
    pub fn may_have_live_game() -> bool {
        unsafe { FindWindowW(w!("RiotWindowClass"), PCWSTR::null()) }.is_ok()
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
    pub fn is_window_focused(window: &WebviewWindow) -> bool {
        let foreground = unsafe { GetForegroundWindow() };
        tauri_hwnd(window).is_some_and(|hwnd| is_same_or_descendant(hwnd, foreground))
    }

    #[must_use]
    pub fn query_game_window(
        overlay: Option<&WebviewWindow>,
        main: Option<&WebviewWindow>,
    ) -> GameWindowState {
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
        let overlay_hwnd = overlay.and_then(tauri_hwnd);
        let main_hwnd = main.and_then(tauri_hwnd);
        GameWindowState::Visible {
            rect,
            focused: is_same_or_descendant(game_hwnd, foreground),
            overlay_focused: overlay_hwnd
                .is_some_and(|hwnd| is_same_or_descendant(hwnd, foreground)),
            main_focused: main_hwnd.is_some_and(|hwnd| is_same_or_descendant(hwnd, foreground)),
        }
    }

    fn is_focusable(hwnd: HWND) -> bool {
        let current = unsafe { GetWindowLongPtrW(hwnd, GWL_EXSTYLE) };
        current & style_bits(WS_EX_NOACTIVATE) == 0
    }

    fn apply_win32_ex_style(hwnd: HWND, click_through: bool, focusable: bool) {
        let current = unsafe { GetWindowLongPtrW(hwnd, GWL_EXSTYLE) };
        let tool_flag = style_bits(WS_EX_TOOLWINDOW);
        let no_activate = style_bits(WS_EX_NOACTIVATE);
        let click_through_flags = style_bits(WS_EX_LAYERED) | style_bits(WS_EX_TRANSPARENT);
        let base = (current | tool_flag) & !(no_activate | click_through_flags);
        let activation = if focusable { 0 } else { no_activate };
        let pass_through = if click_through {
            click_through_flags
        } else {
            0
        };
        let updated = base | activation | pass_through;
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
    }

    fn apply_win32_position(hwnd: HWND, rect: Option<WindowRect>, force_topmost: bool) {
        if let Some(target) = rect
            && (force_topmost || !window_rect_matches(hwnd, target))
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
        } else if force_topmost {
            let _ = unsafe {
                SetWindowPos(
                    hwnd,
                    Some(HWND_TOPMOST),
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER,
                )
            };
        }
    }

    fn take_foreground(hwnd: HWND) {
        if unsafe { SetForegroundWindow(hwnd) }.as_bool() {
            return;
        }
        let foreground = unsafe { GetForegroundWindow() };
        let foreground_thread = unsafe { GetWindowThreadProcessId(foreground, None) };
        let current_thread = unsafe { GetCurrentThreadId() };
        let attached = foreground_thread != 0
            && foreground_thread != current_thread
            && unsafe { AttachThreadInput(current_thread, foreground_thread, true) }.as_bool();
        let _ = unsafe { SetForegroundWindow(hwnd) };
        if attached {
            let _ = unsafe { AttachThreadInput(current_thread, foreground_thread, false) };
        }
    }

    pub fn suspend_webview(window: &WebviewWindow) {
        let _ = window.with_webview(|platform| {
            let controller = platform.controller();
            let mut visible = BOOL(1);
            if unsafe { controller.IsVisible(&raw mut visible) }.is_ok() && visible.as_bool() {
                let _ = unsafe { controller.SetIsVisible(false) };
            }
            let Ok(webview) = (unsafe { controller.CoreWebView2() }) else {
                return;
            };
            if let Ok(wv3) = webview.cast::<ICoreWebView2_3>() {
                let handler = TrySuspendCompletedHandler::create(Box::new(|_, _| Ok(())));
                let _ = unsafe { wv3.TrySuspend(&handler) };
            }
        });
    }

    pub fn resume_webview(window: &WebviewWindow) {
        let _ = window.with_webview(|platform| {
            let controller = platform.controller();
            let mut visible = BOOL(0);
            if unsafe { controller.IsVisible(&raw mut visible) }.is_err() || !visible.as_bool() {
                let _ = unsafe { controller.SetIsVisible(true) };
            }
            let Ok(webview) = (unsafe { controller.CoreWebView2() }) else {
                return;
            };
            if let Ok(wv3) = webview.cast::<ICoreWebView2_3>() {
                let mut suspended = BOOL(0);
                if unsafe { wv3.IsSuspended(&raw mut suspended) }.is_ok() && suspended.as_bool() {
                    let _ = unsafe { wv3.Resume() };
                }
            }
        });
    }

    pub fn trim_process_working_set() {
        let _ = unsafe { SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX) };
    }

    pub fn clear_overlay_hwnd() {
        OVERLAY_HWND.store(0, Ordering::Release);
    }

    fn apply_overlay_on_main_thread(win: &WebviewWindow, opts: OverlayDisplayOptions) {
        let was_visible = win.is_visible().unwrap_or(false);
        let focus_overlay = opts.focus == OverlayFocusAction::FocusOverlay && opts.focusable;
        let focusable_changed =
            tauri_hwnd(win).is_none_or(|hwnd| is_focusable(hwnd) != opts.focusable);
        if focusable_changed || !was_visible || focus_overlay {
            let _ = win.set_focusable(opts.focusable);
            let _ = win.set_ignore_cursor_events(opts.click_through);
        }
        if let Some(hwnd) = tauri_hwnd(win) {
            OVERLAY_HWND.store(hwnd.0.expose_provenance(), Ordering::Release);
            apply_win32_ex_style(hwnd, opts.click_through, opts.focusable);
        }
        if !was_visible {
            resume_webview(win);
            let _ = win.show();
        }
        if let Some(hwnd) = tauri_hwnd(win) {
            apply_win32_position(hwnd, opts.rect, !was_visible || opts.style_changed);
            if focus_overlay {
                take_foreground(hwnd);
                let _ = win.set_focus();
            }
        } else if focus_overlay {
            let _ = win.set_focus();
        }
        if opts.focus == OverlayFocusAction::RestoreGame {
            focus_game_window();
        }
    }

    pub fn anchor_and_show(window: &WebviewWindow, opts: OverlayDisplayOptions) {
        let outer_visible = window.is_visible().unwrap_or(false);
        let outer_reposition = opts.rect.is_some_and(|target| {
            tauri_hwnd(window).is_none_or(|hwnd| !window_rect_matches(hwnd, target))
        });
        if !opts.style_changed
            && outer_visible
            && !outer_reposition
            && opts.focus == OverlayFocusAction::None
        {
            return;
        }
        let win_clone = window.clone();
        let _ = window.run_on_main_thread(move || {
            apply_overlay_on_main_thread(&win_clone, opts);
        });
    }

    pub fn hide_native(window: &WebviewWindow) {
        let win_clone = window.clone();
        let _ = window.run_on_main_thread(move || {
            if win_clone.is_visible().unwrap_or(false) {
                let _ = win_clone.hide();
            }
            suspend_webview(&win_clone);
        });
    }

    fn read_bitmap(dc: HDC, bitmap: HBITMAP, width: i32, height: i32) -> Option<CapturedFrame> {
        let mut info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: u32::try_from(size_of::<BITMAPINFOHEADER>()).ok()?,
                biWidth: width,
                biHeight: -height,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..BITMAPINFOHEADER::default()
            },
            ..BITMAPINFO::default()
        };
        let frame_width = usize::try_from(width).ok()?;
        let frame_height = usize::try_from(height).ok()?;
        let mut bgra = vec![0_u8; frame_width * frame_height * 4];
        let lines = unsafe {
            GetDIBits(
                dc,
                bitmap,
                0,
                u32::try_from(height).ok()?,
                Some(bgra.as_mut_ptr().cast()),
                &raw mut info,
                DIB_RGB_COLORS,
            )
        };
        (lines == height).then_some(CapturedFrame {
            width: frame_width,
            height: frame_height,
            bgra,
        })
    }

    #[must_use]
    pub fn game_client_size() -> Option<(u32, u32)> {
        let hwnd = find_league_window()?;
        if unsafe { IsIconic(hwnd) }.as_bool() {
            return None;
        }
        client_rect_in_screen(hwnd)
            .filter(|rect| rect.is_usable())
            .map(|rect| (rect.width, rect.height))
    }

    fn game_or_overlay_foreground(game: HWND) -> bool {
        let foreground = unsafe { GetForegroundWindow() };
        let addr = OVERLAY_HWND.load(Ordering::Acquire);
        is_same_or_descendant(game, foreground)
            || (addr != 0
                && is_same_or_descendant(HWND(ptr::with_exposed_provenance_mut(addr)), foreground))
    }

    #[must_use]
    pub fn capture_game_region(x: i32, y: i32, width: i32, height: i32) -> Option<CapturedFrame> {
        let hwnd = find_league_window()?;
        if width <= 0
            || height <= 0
            || unsafe { IsIconic(hwnd) }.as_bool()
            || !game_or_overlay_foreground(hwnd)
        {
            return None;
        }
        let origin = client_rect_in_screen(hwnd)?;
        let screen_dc = unsafe { GetDC(None) };
        if screen_dc.is_invalid() {
            return None;
        }
        let memory_dc = unsafe { CreateCompatibleDC(Some(screen_dc)) };
        let bitmap = unsafe { CreateCompatibleBitmap(screen_dc, width, height) };
        let previous = unsafe { SelectObject(memory_dc, bitmap.into()) };
        let copied = unsafe {
            BitBlt(
                memory_dc,
                0,
                0,
                width,
                height,
                Some(screen_dc),
                origin.x + x,
                origin.y + y,
                SRCCOPY,
            )
        }
        .is_ok();
        let _ = unsafe { SelectObject(memory_dc, previous) };
        let frame = if copied {
            read_bitmap(memory_dc, bitmap, width, height)
        } else {
            None
        };
        let _ = unsafe { DeleteObject(bitmap.into()) };
        let _ = unsafe { DeleteDC(memory_dc) };
        let _ = unsafe { ReleaseDC(None, screen_dc) };
        frame
    }

    #[must_use]
    pub fn game_cursor() -> Option<(i32, i32)> {
        let origin = client_rect_in_screen(find_league_window()?)?;
        let mut cursor = POINT::default();
        unsafe { GetCursorPos(&raw mut cursor) }.ok()?;
        Some((cursor.x - origin.x, cursor.y - origin.y))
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
                pump_messages();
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

    pub fn set_keyboard_hook_bindings(bindings: Vec<(KeyChord, HotkeyAction)>) {
        let mut mask = [0_u64; 4];
        for (chord, _) in &bindings {
            if let Some(slot) = mask.get_mut(usize::from(chord.virtual_key >> 6)) {
                *slot |= 1_u64 << u32::from(chord.virtual_key & 63);
            }
        }
        if let Ok(mut current) = HOOK_BINDINGS.lock() {
            *current = bindings;
        }
        for (slot, bits) in BOUND_VK_MASK.iter().zip(mask) {
            slot.store(bits, Ordering::Release);
        }
    }

    fn is_vk_bound(virtual_key: u16) -> bool {
        BOUND_VK_MASK
            .get(usize::from(virtual_key >> 6))
            .is_some_and(|slot| {
                slot.load(Ordering::Relaxed) & (1_u64 << u32::from(virtual_key & 63)) != 0
            })
    }

    fn is_key_down(key: VIRTUAL_KEY) -> bool {
        let state = unsafe { GetAsyncKeyState(i32::from(key.0)) };
        state < 0
    }

    #[must_use]
    pub fn mouse_state() -> MouseState {
        let left = unsafe { GetAsyncKeyState(i32::from(VK_LBUTTON.0)) };
        let left_down = left < 0;
        let other_down = [VK_RBUTTON, VK_MBUTTON, VK_XBUTTON1, VK_XBUTTON2]
            .into_iter()
            .any(is_key_down);
        MouseState {
            left_pressed: left_down || left & 1 != 0,
            any_down: left_down || other_down,
        }
    }

    fn cached_overlay_hwnd(overlay: &WebviewWindow) -> Option<HWND> {
        let addr = OVERLAY_HWND.load(Ordering::Acquire);
        if addr != 0 {
            return Some(HWND(ptr::with_exposed_provenance_mut(addr)));
        }
        let hwnd = tauri_hwnd(overlay)?;
        OVERLAY_HWND.store(hwnd.0.expose_provenance(), Ordering::Release);
        Some(hwnd)
    }

    #[must_use]
    pub fn cursor_in_overlay(overlay: &WebviewWindow) -> Option<(f64, f64)> {
        let hwnd = cached_overlay_hwnd(overlay)?;
        let mut cursor = POINT::default();
        unsafe { GetCursorPos(&raw mut cursor) }.ok()?;
        if !unsafe { ScreenToClient(hwnd, &raw mut cursor) }.as_bool() {
            return None;
        }
        let mut client = RECT::default();
        unsafe { GetClientRect(hwnd, &raw mut client) }.ok()?;
        (client.right > 0 && client.bottom > 0).then(|| {
            (
                f64::from(cursor.x) / f64::from(client.right),
                f64::from(cursor.y) / f64::from(client.bottom),
            )
        })
    }

    fn pressed_modifiers() -> u8 {
        let mut modifiers = 0;
        if is_key_down(VK_CONTROL) {
            modifiers |= CHORD_CTRL;
        }
        if is_key_down(VK_MENU) {
            modifiers |= CHORD_ALT;
        }
        if is_key_down(VK_SHIFT) {
            modifiers |= CHORD_SHIFT;
        }
        if is_key_down(VK_LWIN) || is_key_down(VK_RWIN) {
            modifiers |= CHORD_SUPER;
        }
        modifiers
    }

    fn bound_action(virtual_key: u16) -> Option<HotkeyAction> {
        let pressed = KeyChord {
            modifiers: pressed_modifiers(),
            virtual_key,
        };
        HOOK_BINDINGS
            .lock()
            .ok()?
            .iter()
            .find(|(chord, _)| *chord == pressed)
            .map(|(_, action)| *action)
    }

    fn intercept_key(message: u32, virtual_key: u16) -> bool {
        if message == WM_KEYUP || message == WM_SYSKEYUP {
            if HELD_HOTKEY.load(Ordering::Relaxed) != virtual_key {
                return false;
            }
            return HELD_HOTKEY
                .compare_exchange(virtual_key, 0, Ordering::AcqRel, Ordering::Acquire)
                .is_ok();
        }
        if message != WM_KEYDOWN && message != WM_SYSKEYDOWN {
            return false;
        }
        if HELD_HOTKEY.load(Ordering::Acquire) == virtual_key {
            return true;
        }
        if !is_vk_bound(virtual_key) {
            return false;
        }
        let Some(action) = bound_action(virtual_key) else {
            return false;
        };
        HELD_HOTKEY.store(virtual_key, Ordering::Release);
        if let Some(app) = HOOK_APP.get() {
            let handle = app.clone();
            drop(tauri::async_runtime::spawn(async move {
                run_hotkey_action(&handle, action);
            }));
        }
        true
    }

    unsafe extern "system" fn on_keyboard_event(
        code: i32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        let event = ptr::with_exposed_provenance::<KBDLLHOOKSTRUCT>(lparam.0.cast_unsigned());
        let intercepted = code >= 0
            && unsafe { event.as_ref() }.is_some_and(|key| {
                let message = u32::try_from(wparam.0).unwrap_or(0);
                let virtual_key = u16::try_from(key.vkCode).unwrap_or(0);
                virtual_key != 0 && intercept_key(message, virtual_key)
            });
        if intercepted {
            return LRESULT(1);
        }
        unsafe { CallNextHookEx(None, code, wparam, lparam) }
    }

    fn pump_messages() {
        let mut msg = MSG::default();
        while unsafe { GetMessageW(&raw mut msg, None, 0, 0) }.0 > 0 {
            let _ = unsafe { TranslateMessage(&raw const msg) };
            let _ = unsafe { DispatchMessageW(&raw const msg) };
        }
    }

    pub fn spawn_keyboard_hook(app: AppHandle) {
        let _ = HOOK_APP.set(app);
        let spawned = std::thread::Builder::new()
            .name(String::from("scio-win32-keyboard"))
            .spawn(|| {
                let _ = unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_HIGHEST) };
                let module = unsafe { GetModuleHandleW(PCWSTR::null()) }
                    .ok()
                    .map(Into::into);
                let hook = match unsafe {
                    SetWindowsHookExW(WH_KEYBOARD_LL, Some(on_keyboard_event), module, 0)
                } {
                    Ok(hook) => hook,
                    Err(err) => {
                        warn!(%err, "hook clavier Win32 indisponible, repli sur RegisterHotKey");
                        return;
                    }
                };
                pump_messages();
                let _ = unsafe { UnhookWindowsHookEx(hook) };
            });
        if let Err(err) = spawned {
            warn!(%err, "impossible de démarrer le hook clavier Win32");
        }
    }
}

#[cfg(not(windows))]
#[deny(unsafe_code)]
mod imp {
    use std::sync::Arc;

    use tauri::WebviewWindow;
    use tokio::sync::Notify;

    use super::{CapturedFrame, OverlayDisplayOptions, OverlayFocusAction};
    use crate::window::hover::MouseState;
    use crate::window::policy::GameWindowState;

    #[must_use]
    pub const fn game_client_size() -> Option<(u32, u32)> {
        None
    }

    #[must_use]
    pub const fn capture_game_region(
        _x: i32,
        _y: i32,
        _width: i32,
        _height: i32,
    ) -> Option<CapturedFrame> {
        None
    }

    #[must_use]
    pub const fn game_cursor() -> Option<(i32, i32)> {
        None
    }

    #[must_use]
    pub fn is_window_focused(window: &WebviewWindow) -> bool {
        window.is_focused().unwrap_or(false)
    }

    #[must_use]
    pub const fn query_game_window(
        _overlay: Option<&WebviewWindow>,
        _main: Option<&WebviewWindow>,
    ) -> GameWindowState {
        GameWindowState::UnsupportedPlatform
    }

    #[must_use]
    pub const fn may_have_live_game() -> bool {
        true
    }

    pub const fn suspend_webview(_window: &WebviewWindow) {}

    pub const fn resume_webview(_window: &WebviewWindow) {}

    pub const fn trim_process_working_set() {}

    pub const fn clear_overlay_hwnd() {}

    pub fn anchor_and_show(window: &WebviewWindow, opts: OverlayDisplayOptions) {
        let was_visible = window.is_visible().unwrap_or(false);
        if !was_visible {
            let _ = window.show();
        }
        if opts.style_changed || !was_visible {
            let _ = window.set_ignore_cursor_events(opts.click_through);
        }
        if opts.focus == OverlayFocusAction::FocusOverlay && opts.focusable {
            let _ = window.set_focus();
        }
    }

    pub fn hide_native(window: &WebviewWindow) {
        let _ = window.hide();
    }

    pub const fn focus_game_window() {}

    #[must_use]
    pub fn cursor_in_overlay(overlay: &WebviewWindow) -> Option<(f64, f64)> {
        let cursor = overlay.cursor_position().ok()?;
        let origin = overlay.inner_position().ok()?.cast::<f64>();
        let size = overlay.inner_size().ok()?.cast::<f64>();
        (size.width > 0.0 && size.height > 0.0).then(|| {
            (
                (cursor.x - origin.x) / size.width,
                (cursor.y - origin.y) / size.height,
            )
        })
    }

    #[must_use]
    pub const fn mouse_state() -> MouseState {
        MouseState {
            left_pressed: false,
            any_down: false,
        }
    }

    pub fn spawn_focus_watcher(_notify: Arc<Notify>) {}

    pub fn spawn_keyboard_hook(_app: tauri::AppHandle) {}
}

#[cfg(windows)]
pub use imp::set_keyboard_hook_bindings;
pub use imp::{
    anchor_and_show, capture_game_region, clear_overlay_hwnd, cursor_in_overlay, focus_game_window,
    game_client_size, game_cursor, hide_native, is_window_focused, may_have_live_game, mouse_state,
    query_game_window, resume_webview, spawn_focus_watcher, spawn_keyboard_hook, suspend_webview,
    trim_process_working_set,
};
