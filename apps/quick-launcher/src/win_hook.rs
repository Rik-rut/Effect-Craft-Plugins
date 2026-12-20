use crate::state::HotkeyPreset;
use serde_json::{Value, json};
use std::io::{BufRead, Write};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU8, Ordering};
use std::sync::mpsc::Sender;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug)]
pub struct WorkArea {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

#[derive(Clone, Debug)]
pub struct TriggerEvent {
    pub ec_hwnd: isize,
    pub cursor_x: i32,
    pub cursor_y: i32,
    pub work_area: WorkArea,
}

#[derive(Clone, Debug)]
pub enum AppSignal {
    ShowAtCursor(TriggerEvent),
    Quit,
}

/// Ensures only one Quick Launcher overlay instance runs per Windows user session.
/// When `take_over` is true (spawned by EffectCraft as `--effectcraft-helper`), closes any
/// earlier standalone instance cleanly and waits briefly for the mutex so the EffectCraft-owned
/// process always wins.
pub fn acquire_single_instance_lock(window_title: &str, take_over: bool) -> bool {
    use windows_sys::Win32::Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError};
    use windows_sys::Win32::System::Threading::CreateMutexW;

    let name: Vec<u16> = "Local\\EffectCraftQuickLauncherSingleInstance\0"
        .encode_utf16()
        .collect();

    let attempts = if take_over { 16 } else { 1 };
    for attempt in 0..attempts {
        unsafe {
            let handle = CreateMutexW(std::ptr::null(), 1, name.as_ptr());
            if handle.is_null() {
                return true;
            }
            if GetLastError() != ERROR_ALREADY_EXISTS {
                // Intentionally leak `handle` for the lifetime of the process so the OS releases it on exit.
                return true;
            }
            CloseHandle(handle);
        }
        if !take_over {
            return false;
        }
        if attempt == 0 {
            let existing = find_window_by_title(window_title);
            if existing != 0 {
                post_close_window(existing);
            }
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    false
}

/// Computes a top-left physical pixel position near `(cursor_x, cursor_y)` clamped inside `area`.
pub fn clamp_popup_pos(
    cursor_x: i32,
    cursor_y: i32,
    popup_w: i32,
    popup_h: i32,
    area: WorkArea,
) -> (i32, i32) {
    let margin = 8;
    let desired_x = cursor_x - (popup_w / 3);
    let desired_y = cursor_y - 20;

    let min_x = area.left + margin;
    let max_x = (area.right - popup_w - margin).max(min_x);
    let min_y = area.top + margin;
    let max_y = (area.bottom - popup_h - margin).max(min_y);

    (desired_x.clamp(min_x, max_x), desired_y.clamp(min_y, max_y))
}

pub fn preset_to_u8(p: &HotkeyPreset) -> u8 {
    match p {
        HotkeyPreset::CtrlSpace => 0,
        HotkeyPreset::CtrlAltSpace => 1,
        HotkeyPreset::AltSpace => 2,
    }
}

pub fn u8_to_mods(v: u8) -> u32 {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{MOD_ALT, MOD_CONTROL, MOD_NOREPEAT};
    match v {
        1 => MOD_CONTROL | MOD_ALT | MOD_NOREPEAT,
        2 => MOD_ALT | MOD_NOREPEAT,
        _ => MOD_CONTROL | MOD_NOREPEAT,
    }
}

pub fn query_cursor_and_work_area() -> (i32, i32, WorkArea) {
    use windows_sys::Win32::Foundation::POINT;
    use windows_sys::Win32::Graphics::Gdi::{
        GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromPoint,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::GetCursorPos;

    unsafe {
        let mut pt = POINT { x: 400, y: 300 };
        let _ = GetCursorPos(&mut pt);
        let mon = MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST);
        let mut info: MONITORINFO = std::mem::zeroed();
        info.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
        if !mon.is_null() && GetMonitorInfoW(mon, &mut info) != 0 {
            let r = info.rcWork;
            (
                pt.x,
                pt.y,
                WorkArea {
                    left: r.left,
                    top: r.top,
                    right: r.right,
                    bottom: r.bottom,
                },
            )
        } else {
            (
                pt.x,
                pt.y,
                WorkArea {
                    left: 0,
                    top: 0,
                    right: 1920,
                    bottom: 1040,
                },
            )
        }
    }
}

/// Fast native Win32 check (zero child processes) for whether `effectcraft.exe` is running.
pub fn is_effectcraft_process_running() -> bool {
    use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW,
        TH32CS_SNAPPROCESS,
    };

    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap.is_null() || snap == INVALID_HANDLE_VALUE {
            return true; // Fail open on transient OS error so we don't exit spuriously.
        }
        let mut entry: PROCESSENTRY32W = std::mem::zeroed();
        entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;

        let mut found = false;
        if Process32FirstW(snap, &mut entry) != 0 {
            loop {
                let len = entry
                    .szExeFile
                    .iter()
                    .position(|&c| c == 0)
                    .unwrap_or(entry.szExeFile.len());
                let name = String::from_utf16_lossy(&entry.szExeFile[..len]);
                if name.eq_ignore_ascii_case("effectcraft.exe") {
                    found = true;
                    break;
                }
                if Process32NextW(snap, &mut entry) == 0 {
                    break;
                }
            }
        }
        CloseHandle(snap);
        found
    }
}

/// Returns the foreground window's `(hwnd, pid, lowercase_exe_filename)`.
fn foreground_process_info() -> Option<(isize, u32, String)> {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{
        OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};

    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.is_null() {
            return None;
        }
        let mut pid: u32 = 0;
        GetWindowThreadProcessId(hwnd, &mut pid);
        if pid == 0 {
            return None;
        }
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if handle.is_null() {
            return None;
        }
        let mut buf = [0u16; 512];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(handle, 0, buf.as_mut_ptr(), &mut len);
        CloseHandle(handle);
        if ok == 0 || len == 0 {
            return None;
        }
        let full = String::from_utf16_lossy(&buf[..len as usize]);
        let exe = full
            .rsplit(|c| c == '\\' || c == '/')
            .next()
            .unwrap_or("")
            .to_ascii_lowercase();
        Some((hwnd as isize, pid, exe))
    }
}

pub fn restore_foreground_window(hwnd: isize) {
    use windows_sys::Win32::Foundation::HWND;
    use windows_sys::Win32::UI::WindowsAndMessaging::{IsWindow, SetForegroundWindow};

    if hwnd == 0 {
        return;
    }
    unsafe {
        let h = hwnd as HWND;
        if IsWindow(h) != 0 {
            let _ = SetForegroundWindow(h);
        }
    }
}

/// Finds our own overlay window by its exact title.
pub fn find_window_by_title(title: &str) -> isize {
    use windows_sys::Win32::UI::WindowsAndMessaging::FindWindowW;
    let wide: Vec<u16> = format!("{title}\0").encode_utf16().collect();
    unsafe { FindWindowW(std::ptr::null(), wide.as_ptr()) as isize }
}

/// Parks the window off-screen and hides it so `eframe` never flashes a black bar.
pub fn force_hide_window(hwnd: isize) {
    use windows_sys::Win32::Foundation::HWND;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        IsWindow, SWP_HIDEWINDOW, SWP_NOACTIVATE, SWP_NOSIZE, SWP_NOZORDER, SetWindowPos,
    };
    if hwnd == 0 {
        return;
    }
    unsafe {
        let h = hwnd as HWND;
        if IsWindow(h) != 0 {
            let _ = SetWindowPos(
                h,
                std::ptr::null_mut(),
                -32000,
                -32000,
                0,
                0,
                SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_HIDEWINDOW,
            );
        }
    }
}

/// Wakes and activates a hidden `winit`/`eframe` window right inside `WM_HOTKEY`
/// so Windows honors `SetForegroundWindow` immediately. Because the window is parked at
/// `(-32000, -32000)` until `update()` snaps it to the cursor, this causes zero visible flash.
pub fn wake_hidden_window(hwnd: isize) {
    use windows_sys::Win32::Foundation::HWND;
    use windows_sys::Win32::Graphics::Gdi::InvalidateRect;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        ASFW_ANY, AllowSetForegroundWindow, BringWindowToTop, IsWindow, SW_SHOW,
        SetForegroundWindow, ShowWindow,
    };
    if hwnd == 0 {
        return;
    }
    unsafe {
        let h = hwnd as HWND;
        if IsWindow(h) != 0 {
            let _ = AllowSetForegroundWindow(ASFW_ANY);
            ShowWindow(h, SW_SHOW);
            let _ = BringWindowToTop(h);
            let _ = SetForegroundWindow(h);
            InvalidateRect(h, std::ptr::null(), 0);
        }
    }
}

/// Returns true if the overlay window is currently the OS foreground window.
pub fn is_window_foreground(hwnd: isize) -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::GetForegroundWindow;
    if hwnd == 0 {
        return false;
    }
    unsafe { (GetForegroundWindow() as isize) == hwnd }
}

/// Returns true if the left or right mouse button is currently down while the cursor
/// is outside the visible card area `(card_phys_w x card_phys_h)` anchored at `hwnd`'s top-left.
pub fn is_mouse_clicked_outside(hwnd: isize, card_phys_w: i32, card_phys_h: i32) -> bool {
    use windows_sys::Win32::Foundation::{HWND, POINT, RECT};
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON, VK_RBUTTON};
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetCursorPos, GetWindowRect, IsWindow};

    if hwnd == 0 {
        return false;
    }
    unsafe {
        let ldown = (GetAsyncKeyState(VK_LBUTTON as i32) as u16 & 0x8000) != 0;
        let rdown = (GetAsyncKeyState(VK_RBUTTON as i32) as u16 & 0x8000) != 0;
        if !ldown && !rdown {
            return false;
        }
        let h = hwnd as HWND;
        if IsWindow(h) == 0 {
            return false;
        }
        let mut r: RECT = std::mem::zeroed();
        let mut pt = POINT { x: 0, y: 0 };
        if GetWindowRect(h, &mut r) == 0 || GetCursorPos(&mut pt) == 0 {
            return false;
        }
        let right = r.left + card_phys_w.max(100);
        let bottom = r.top + card_phys_h.max(36);
        pt.x < r.left || pt.x > right || pt.y < r.top || pt.y > bottom
    }
}

pub fn post_close_window(hwnd: isize) {
    use windows_sys::Win32::Foundation::HWND;
    use windows_sys::Win32::UI::WindowsAndMessaging::{IsWindow, PostMessageW, WM_CLOSE};
    if hwnd == 0 {
        return;
    }
    unsafe {
        let h = hwnd as HWND;
        if IsWindow(h) != 0 {
            let _ = PostMessageW(h, WM_CLOSE, 0, 0);
        }
    }
}

/// Hardware-clips the native Win32 window to exact physical dimensions `(w, h)` starting at `(0, 0)`.
/// Because the underlying OpenGL swapchain stays fixed-size, this eliminates BOTH resize flicker
/// while typing AND any black unused background area below the card.
pub fn set_window_clip_rect(hwnd: isize, phys_w: i32, phys_h: i32) {
    use windows_sys::Win32::Foundation::HWND;
    use windows_sys::Win32::Graphics::Gdi::{CreateRectRgn, DeleteObject, SetWindowRgn};
    use windows_sys::Win32::UI::WindowsAndMessaging::IsWindow;

    if hwnd == 0 || phys_w <= 0 || phys_h <= 0 {
        return;
    }
    unsafe {
        let h = hwnd as HWND;
        if IsWindow(h) == 0 {
            return;
        }
        let rgn = CreateRectRgn(0, 0, phys_w, phys_h);
        if rgn.is_null() {
            return;
        }
        // Per MSDN: on success the OS owns `rgn`; only delete it on failure.
        if SetWindowRgn(h, rgn, 1) == 0 {
            let _ = DeleteObject(rgn as _);
        }
    }
}

/// Positions our topmost overlay window cleanly at `(phys_x, phys_y)` and transfers keyboard focus.
pub fn position_and_focus_overlay(
    overlay_hwnd: isize,
    prev_fg_hwnd: isize,
    phys_x: i32,
    phys_y: i32,
    phys_w: i32,
    phys_h: i32,
) {
    use windows_sys::Win32::Foundation::HWND;
    use windows_sys::Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        BringWindowToTop, GetWindowThreadProcessId, HWND_TOPMOST, IsWindow, SWP_SHOWWINDOW,
        SetForegroundWindow, SetWindowPos,
    };

    if overlay_hwnd == 0 {
        return;
    }
    unsafe {
        let h = overlay_hwnd as HWND;
        if IsWindow(h) == 0 {
            return;
        }
        let _ = SetWindowPos(
            h,
            HWND_TOPMOST,
            phys_x,
            phys_y,
            phys_w.max(100),
            phys_h.max(36),
            SWP_SHOWWINDOW,
        );
        let cur_tid = GetCurrentThreadId();
        let fg_tid = if prev_fg_hwnd != 0 {
            GetWindowThreadProcessId(prev_fg_hwnd as HWND, std::ptr::null_mut())
        } else {
            0
        };
        let attached = fg_tid != 0 && fg_tid != cur_tid && AttachThreadInput(fg_tid, cur_tid, 1) != 0;
        let _ = BringWindowToTop(h);
        let _ = SetForegroundWindow(h);
        if attached {
            let _ = AttachThreadInput(fg_tid, cur_tid, 0);
        }
    }
}

/// Handles one JSON line from EffectCraft's External Helper Protocol v1.
/// Returns `(optional_reply_line, should_exit)`.
pub fn handle_helper_protocol_line(line: &str) -> (Option<String>, bool) {
    let Ok(val) = serde_json::from_str::<Value>(line.trim()) else {
        return (None, false);
    };
    let op = val.get("op").and_then(Value::as_str).unwrap_or("");
    let reply = match op {
        "hello" => Some(json!({
            "op": "hello",
            "version": 1,
            "name": "Quick Launcher",
            "helper_version": env!("CARGO_PKG_VERSION"),
            "loads": []
        })),
        "describe" | "load" => Some(json!({
            "op": "effects",
            "effects": [],
            "errors": []
        })),
        "ping" => Some(json!({ "op": "pong" })),
        "shutdown" => return (None, true),
        _ => None,
    };
    (reply.map(|v| format!("@ec-helper {v}\n")), false)
}

fn trigger_clean_exit(
    tx: &Sender<AppSignal>,
    overlay_hwnd: &Arc<AtomicIsize>,
    shutdown: &Arc<AtomicBool>,
) {
    shutdown.store(true, Ordering::Relaxed);
    let _ = tx.send(AppSignal::Quit);
    let hwnd = overlay_hwnd.load(Ordering::Acquire);
    if hwnd != 0 {
        post_close_window(hwnd);
    }
    std::thread::sleep(Duration::from_millis(250));
    std::process::exit(0);
}

/// Speaks EffectCraft's External Helper Protocol v1 over stdin/stdout so EffectCraft natively
/// auto-launches Quick Launcher at startup and cleanly shuts it down when EffectCraft exits.
pub fn spawn_helper_protocol_thread(
    tx: Sender<AppSignal>,
    overlay_hwnd: Arc<AtomicIsize>,
    shutdown: Arc<AtomicBool>,
) {
    std::thread::spawn(move || {
        let stdin = std::io::stdin();
        let mut stdout = std::io::stdout();
        let mut reader = stdin.lock();
        let mut line = String::new();

        loop {
            line.clear();
            match reader.read_line(&mut line) {
                Ok(0) | Err(_) => {
                    // Stdin closed: EffectCraft exited (or crashed). Exit cleanly right away.
                    trigger_clean_exit(&tx, &overlay_hwnd, &shutdown);
                    return;
                }
                Ok(_) => {
                    let (reply, should_exit) = handle_helper_protocol_line(&line);
                    if let Some(msg) = reply {
                        if stdout.write_all(msg.as_bytes()).is_err() || stdout.flush().is_err() {
                            trigger_clean_exit(&tx, &overlay_hwnd, &shutdown);
                            return;
                        }
                    }
                    if should_exit {
                        trigger_clean_exit(&tx, &overlay_hwnd, &shutdown);
                        return;
                    }
                }
            }
        }
    });
}

/// Spawns the background Win32 hotkey + EffectCraft lifecycle watcher thread.
/// - Dynamically registers the hotkey ONLY while `effectcraft.exe` (or our overlay) is foreground
///   so `Ctrl+Space` never steals shortcuts from other Windows applications.
/// - Monitors `effectcraft.exe` and automatically exits Quick Launcher when EffectCraft closes.
pub fn spawn_hotkey_thread(
    tx: Sender<AppSignal>,
    hotkey_slot: Arc<AtomicU8>,
    overlay_visible: Arc<AtomicBool>,
    overlay_hwnd: Arc<AtomicIsize>,
    shutdown: Arc<AtomicBool>,
    repaint_cb: Arc<dyn Fn() + Send + Sync>,
) {
    std::thread::spawn(move || {
        use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
            RegisterHotKey, UnregisterHotKey, VK_SPACE,
        };
        use windows_sys::Win32::UI::WindowsAndMessaging::{MSG, PM_REMOVE, PeekMessageW, WM_HOTKEY};

        const HOTKEY_ID: i32 = 0x4543; // "EC"
        let my_pid = std::process::id();
        let mut registered = false;
        let mut active_preset = hotkey_slot.load(Ordering::Relaxed);
        let mut last_ec_hwnd: isize = 0;

        let started_at = Instant::now();
        let mut last_ec_check = Instant::now() - Duration::from_secs(2);
        let mut seen_ec = false;

        while !shutdown.load(Ordering::Relaxed) {
            // Check every 1 second if EffectCraft is still running; exit automatically when it closes.
            if last_ec_check.elapsed() >= Duration::from_secs(1) {
                last_ec_check = Instant::now();
                let ec_alive = is_effectcraft_process_running();
                if ec_alive {
                    seen_ec = true;
                } else if seen_ec || started_at.elapsed() >= Duration::from_secs(3) {
                    if registered {
                        unsafe {
                            UnregisterHotKey(std::ptr::null_mut(), HOTKEY_ID);
                        }
                    }
                    repaint_cb();
                    trigger_clean_exit(&tx, &overlay_hwnd, &shutdown);
                    return;
                }
            }

            let want_preset = hotkey_slot.load(Ordering::Relaxed);
            let fg = foreground_process_info();
            let is_ec = fg.as_ref().is_some_and(|(_, _, exe)| exe == "effectcraft.exe");
            let is_self = fg.as_ref().is_some_and(|(_, pid, _)| *pid == my_pid);
            if let Some((hwnd, _, _)) = fg
                && is_ec
            {
                last_ec_hwnd = hwnd;
            }
            let should_register = is_ec || (is_self && overlay_visible.load(Ordering::Relaxed));

            unsafe {
                if registered && (!should_register || want_preset != active_preset) {
                    UnregisterHotKey(std::ptr::null_mut(), HOTKEY_ID);
                    registered = false;
                }
                if should_register && !registered {
                    let mods = u8_to_mods(want_preset);
                    if RegisterHotKey(std::ptr::null_mut(), HOTKEY_ID, mods, VK_SPACE as u32) != 0 {
                        registered = true;
                        active_preset = want_preset;
                    }
                }

                let mut msg: MSG = std::mem::zeroed();
                while PeekMessageW(&mut msg, std::ptr::null_mut(), 0, 0, PM_REMOVE) != 0 {
                    if msg.message == WM_HOTKEY && msg.wParam as i32 == HOTKEY_ID {
                        let (cx, cy, area) = query_cursor_and_work_area();
                        let _ = tx.send(AppSignal::ShowAtCursor(TriggerEvent {
                            ec_hwnd: last_ec_hwnd,
                            cursor_x: cx,
                            cursor_y: cy,
                            work_area: area,
                        }));
                        wake_hidden_window(overlay_hwnd.load(Ordering::Acquire));
                        repaint_cb();
                    }
                }
            }

            std::thread::sleep(Duration::from_millis(20));
        }

        if registered {
            unsafe {
                UnregisterHotKey(std::ptr::null_mut(), HOTKEY_ID);
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clamps_popup_inside_monitor_work_area() {
        let area = WorkArea { left: 0, top: 0, right: 1920, bottom: 1040 };
        let (x1, y1) = clamp_popup_pos(10, 5, 420, 260, area);
        assert!(x1 >= 8 && y1 >= 8);

        let (x2, y2) = clamp_popup_pos(1915, 1035, 420, 260, area);
        assert!(x2 + 420 <= 1912);
        assert!(y2 + 260 <= 1032);
    }

    #[test]
    fn helper_protocol_answers_hello_describe_ping_and_shutdown() {
        let (hello, exit1) = handle_helper_protocol_line(r#"{"op":"hello","version":1,"frames":"C:\\tmp\\f"}"#);
        assert!(!exit1);
        let hello = hello.expect("hello reply");
        assert!(hello.starts_with("@ec-helper "));
        let v: Value = serde_json::from_str(hello.trim_start_matches("@ec-helper ").trim()).unwrap();
        assert_eq!(v["op"], "hello");
        assert_eq!(v["version"], 1);

        let (desc, exit2) = handle_helper_protocol_line(r#"{"op":"describe"}"#);
        assert!(!exit2);
        let desc = desc.expect("describe reply");
        let v2: Value = serde_json::from_str(desc.trim_start_matches("@ec-helper ").trim()).unwrap();
        assert_eq!(v2["op"], "effects");
        assert_eq!(v2["effects"].as_array().unwrap().len(), 0);

        let (pong, exit3) = handle_helper_protocol_line(r#"{"op":"ping"}"#);
        assert!(!exit3);
        assert!(pong.unwrap().contains("\"pong\""));

        let (shut, exit4) = handle_helper_protocol_line(r#"{"op":"shutdown"}"#);
        assert!(shut.is_none());
        assert!(exit4);
    }
}
