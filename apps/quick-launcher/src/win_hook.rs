use crate::state::HotkeyPreset;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::mpsc::Sender;
use std::time::Duration;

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
    // Offset slightly up-left so cursor sits right beside the search input cleanly.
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

/// Returns the foreground window's lowercase executable filename (e.g. `"effectcraft.exe"`).
fn foreground_process_info() -> Option<(isize, String)> {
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
        Some((hwnd as isize, exe))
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

/// Finds our own overlay window by its exact title and forces Win32 `SW_HIDE` or foreground focus.
pub fn find_window_by_title(title: &str) -> isize {
    use windows_sys::Win32::UI::WindowsAndMessaging::FindWindowW;
    let wide: Vec<u16> = format!("{title}\0").encode_utf16().collect();
    unsafe { FindWindowW(std::ptr::null(), wide.as_ptr()) as isize }
}

pub fn force_hide_window(hwnd: isize) {
    use windows_sys::Win32::Foundation::HWND;
    use windows_sys::Win32::UI::WindowsAndMessaging::{IsWindow, SW_HIDE, ShowWindow};
    if hwnd == 0 {
        return;
    }
    unsafe {
        let h = hwnd as HWND;
        if IsWindow(h) != 0 {
            ShowWindow(h, SW_HIDE);
        }
    }
}

pub fn force_focus_overlay(overlay_hwnd: isize, prev_fg_hwnd: isize) {
    use windows_sys::Win32::Foundation::HWND;
    use windows_sys::Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        BringWindowToTop, GetWindowThreadProcessId, IsWindow, SW_SHOW, SetForegroundWindow,
        ShowWindow,
    };

    if overlay_hwnd == 0 {
        return;
    }
    unsafe {
        let h = overlay_hwnd as HWND;
        if IsWindow(h) == 0 {
            return;
        }
        ShowWindow(h, SW_SHOW);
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

/// Spawns the background Win32 hotkey thread.
/// Dynamically registers the hotkey ONLY while `effectcraft.exe` (or our overlay) is foreground
/// so `Ctrl+Space` never steals shortcuts from other Windows applications.
pub fn spawn_hotkey_thread(
    tx: Sender<AppSignal>,
    hotkey_slot: Arc<AtomicU8>,
    overlay_visible: Arc<AtomicBool>,
    shutdown: Arc<AtomicBool>,
    repaint_cb: Arc<dyn Fn() + Send + Sync>,
) {
    std::thread::spawn(move || {
        use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
            RegisterHotKey, UnregisterHotKey, VK_SPACE,
        };
        use windows_sys::Win32::UI::WindowsAndMessaging::{MSG, PM_REMOVE, PeekMessageW, WM_HOTKEY};

        const HOTKEY_ID: i32 = 0x4543; // "EC"
        let mut registered = false;
        let mut active_preset = hotkey_slot.load(Ordering::Relaxed);
        let mut last_ec_hwnd: isize = 0;

        while !shutdown.load(Ordering::Relaxed) {
            let want_preset = hotkey_slot.load(Ordering::Relaxed);
            let fg = foreground_process_info();
            let is_ec = fg.as_ref().is_some_and(|(_, exe)| exe == "effectcraft.exe");
            let is_self = fg.as_ref().is_some_and(|(_, exe)| exe == "quick-launcher.exe");
            if let Some((hwnd, _)) = fg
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

/// Generates a crisp 32x32 RGBA system tray icon (dark tile + cyan-blue triangle).
pub fn make_tray_icon_rgba() -> (Vec<u8>, u32, u32) {
    let size = 32usize;
    let mut rgba = vec![0u8; size * size * 4];
    for y in 0..size {
        for x in 0..size {
            let idx = (y * size + x) * 4;
            let border = x <= 1 || y <= 1 || x >= size - 2 || y >= size - 2;
            // Signed triangle test for sleek right-pointing accent mark.
            let fx = x as f32 + 0.5;
            let fy = y as f32 + 0.5;
            let in_tri = fx >= 10.0
                && fx <= 25.0
                && fy >= 16.0 - (25.0 - fx) * 0.55
                && fy <= 16.0 + (25.0 - fx) * 0.55;
            let (r, g, b, a) = if in_tri {
                (52, 166, 245, 255)
            } else if border {
                (95, 98, 108, 255)
            } else {
                (20, 22, 26, 255)
            };
            rgba[idx] = r;
            rgba[idx + 1] = g;
            rgba[idx + 2] = b;
            rgba[idx + 3] = a;
        }
    }
    (rgba, size as u32, size as u32)
}

/// Checks or updates `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` for Quick Launcher.
pub fn is_run_at_startup_enabled() -> bool {
    use windows_sys::Win32::System::Registry::{HKEY_CURRENT_USER, KEY_READ, RegCloseKey, RegOpenKeyExW, RegQueryValueExW};
    let subkey: Vec<u16> = "Software\\Microsoft\\Windows\\CurrentVersion\\Run\0".encode_utf16().collect();
    let valname: Vec<u16> = "EffectCraftQuickLauncher\0".encode_utf16().collect();
    unsafe {
        let mut hkey = std::ptr::null_mut();
        if RegOpenKeyExW(HKEY_CURRENT_USER, subkey.as_ptr(), 0, KEY_READ, &mut hkey) != 0 {
            return false;
        }
        let exists = RegQueryValueExW(
            hkey,
            valname.as_ptr(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        ) == 0;
        RegCloseKey(hkey);
        exists
    }
}

pub fn set_run_at_startup(enable: bool, exe_path: &str) -> Result<(), String> {
    use windows_sys::Win32::System::Registry::{
        HKEY_CURRENT_USER, KEY_SET_VALUE, REG_SZ, RegCloseKey, RegDeleteValueW, RegOpenKeyExW,
        RegSetValueExW,
    };
    let subkey: Vec<u16> = "Software\\Microsoft\\Windows\\CurrentVersion\\Run\0".encode_utf16().collect();
    let valname: Vec<u16> = "EffectCraftQuickLauncher\0".encode_utf16().collect();
    unsafe {
        let mut hkey = std::ptr::null_mut();
        let rc = RegOpenKeyExW(HKEY_CURRENT_USER, subkey.as_ptr(), 0, KEY_SET_VALUE, &mut hkey);
        if rc != 0 {
            return Err(format!("Could not open Windows Run registry key (code {rc})"));
        }
        let res = if enable {
            let quoted = format!("\"{exe_path}\"\0");
            let wide: Vec<u16> = quoted.encode_utf16().collect();
            let bytes_len = (wide.len() * 2) as u32;
            let s = RegSetValueExW(
                hkey,
                valname.as_ptr(),
                0,
                REG_SZ,
                wide.as_ptr() as *const u8,
                bytes_len,
            );
            if s == 0 { Ok(()) } else { Err(format!("RegSetValueExW failed ({s})")) }
        } else {
            let _ = RegDeleteValueW(hkey, valname.as_ptr());
            Ok(())
        };
        RegCloseKey(hkey);
        res
    }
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
}
