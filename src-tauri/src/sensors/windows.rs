use crate::planner::Reading;
use std::ffi::c_void;
use std::mem::{size_of, zeroed};
use std::ptr::{null, null_mut};
use windows_sys::Win32::Foundation::{CloseHandle, HWND, INVALID_HANDLE_VALUE, RECT};
use windows_sys::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST,
};
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
};
use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
use windows_sys::Win32::System::Power::{CallNtPowerInformation, SystemExecutionState};
use windows_sys::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_DWORD};
use windows_sys::Win32::System::RemoteDesktop::{
    WTSFreeMemory, WTSQuerySessionInformationW, WTSSessionInfoEx, WTSINFOEXW,
    WTS_CURRENT_SERVER_HANDLE, WTS_CURRENT_SESSION,
};
use windows_sys::Win32::System::SystemInformation::GetTickCount;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
use windows_sys::Win32::UI::Shell::{SHQueryUserNotificationState, QUNS_RUNNING_D3D_FULL_SCREEN};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetClassNameW, GetForegroundWindow, GetShellWindow, GetWindowLongPtrW, GetWindowRect, GWL_STYLE, WS_CAPTION,
};
use windows_sys::core::PCWSTR;
use windows_sys::w;

const ES_DISPLAY_REQUIRED: u32 = 0x2;
/// WNF_SHEL_QUIETHOURS_ACTIVE_PROFILE_CHANGED: 1 is priority only, 2 is alarms only.
const QUIET_HOURS_PROFILE: u64 = 0x0D83_063E_A3BF_1C75;

#[derive(Default)]
pub struct System;

impl System {
    pub fn read(&mut self) -> Reading {
        Reading { idle: idle(), display_in_use: is_display_in_use(), locked: is_locked() }
    }

    pub fn do_not_disturb(&mut self) -> bool {
        type Query = unsafe extern "system" fn(
            *const u64, *const c_void, *const c_void, *mut u32, *mut c_void, *mut u32,
        ) -> i32;
        // SAFETY: the function has had this signature since Windows 8, and the buffer holds 4 bytes.
        unsafe {
            let module = GetModuleHandleW(w!("ntdll.dll"));
            let Some(query) = GetProcAddress(module, c"NtQueryWnfStateData".as_ptr().cast()) else {
                return false;
            };
            let query: Query = std::mem::transmute(query);
            let (mut stamp, mut profile, mut size) = (0u32, 0u32, 4u32);
            let status = query(
                &QUIET_HOURS_PROFILE, null(), null(), &mut stamp, (&raw mut profile).cast(), &mut size);
            status == 0 && (profile == 1 || profile == 2)
        }
    }
}

/// A game, or any other app that covers its whole monitor. While Do Not Disturb is on, Windows itself
/// only tells about games that draw in exclusive full screen.
pub fn is_full_screen() -> bool {
    // SAFETY: plain calls with structures of the right size. They fail when the window is gone.
    unsafe {
        let mut state = 0;
        if SHQueryUserNotificationState(&mut state) == 0 && state == QUNS_RUNNING_D3D_FULL_SCREEN {
            return true;
        }
        let window = GetForegroundWindow();
        // The desktop covers everything too.
        if window.is_null() || window == GetShellWindow() || is_desktop(window) {
            return false;
        }
        let mut frame: RECT = zeroed();
        let mut monitor: MONITORINFO = zeroed();
        monitor.cbSize = size_of::<MONITORINFO>() as u32;
        if GetWindowRect(window, &mut frame) == 0
            || GetMonitorInfoW(MonitorFromWindow(window, MONITOR_DEFAULTTONEAREST), &mut monitor) == 0
        {
            return false;
        }
        let whole = monitor.rcMonitor;
        let has_title_bar = GetWindowLongPtrW(window, GWL_STYLE) as u32 & WS_CAPTION == WS_CAPTION;
        !has_title_bar
            && frame.left <= whole.left
            && frame.top <= whole.top
            && frame.right >= whole.right
            && frame.bottom >= whole.bottom
    }
}

/// With some wallpapers another window than the shell's own holds the desktop.
unsafe fn is_desktop(window: HWND) -> bool {
    let mut name = [0u16; 16];
    let length = GetClassNameW(window, name.as_mut_ptr(), name.len() as i32).max(0) as usize;
    String::from_utf16_lossy(&name[..length]) == "WorkerW"
}

fn idle() -> i64 {
    // SAFETY: plain calls with a correctly sized structure.
    unsafe {
        let mut input = LASTINPUTINFO { cbSize: size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
        if GetLastInputInfo(&mut input) == 0 {
            return 0;
        }
        GetTickCount().wrapping_sub(input.dwTime) as i64
    }
}

/// Video players and calls ask Windows to keep the display on while they play.
fn is_display_in_use() -> bool {
    let mut state = 0u32;
    // SAFETY: this level writes one ULONG.
    let status =
        unsafe { CallNtPowerInformation(SystemExecutionState, null(), 0, (&raw mut state).cast(), 4) };
    status == 0 && state & ES_DISPLAY_REQUIRED != 0
}

pub fn is_locked() -> bool {
    // SAFETY: on success the buffer holds a WTSINFOEXW until it is freed.
    unsafe {
        let (mut buffer, mut size) = (null_mut(), 0);
        if WTSQuerySessionInformationW(
            WTS_CURRENT_SERVER_HANDLE, WTS_CURRENT_SESSION, WTSSessionInfoEx, &mut buffer, &mut size) == 0
        {
            return false;
        }
        let info = &*buffer.cast::<WTSINFOEXW>();
        let locked = info.Level == 1 && info.Data.WTSInfoExLevel1.SessionFlags == 0;
        WTSFreeMemory(buffer.cast());
        locked
    }
}

pub fn running_apps() -> Vec<String> {
    let mut apps = vec![];
    // SAFETY: the snapshot is closed after the loop, and the entry has its size set.
    unsafe {
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snapshot == INVALID_HANDLE_VALUE {
            return apps;
        }
        let mut entry: PROCESSENTRY32W = zeroed();
        entry.dwSize = size_of::<PROCESSENTRY32W>() as u32;
        let mut more = Process32FirstW(snapshot, &mut entry);
        while more != 0 {
            let name = &entry.szExeFile;
            let end = name.iter().position(|unit| *unit == 0).unwrap_or(name.len());
            apps.push(String::from_utf16_lossy(&name[..end]));
            more = Process32NextW(snapshot, &mut entry);
        }
        CloseHandle(snapshot);
    }
    apps
}

fn is_light(name: PCWSTR) -> Option<bool> {
    let (mut light, mut size) = (0u32, 4u32);
    // SAFETY: only a DWORD is accepted into the 4 byte buffer.
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"),
            name, RRF_RT_REG_DWORD, null_mut(), (&raw mut light).cast(), &mut size)
    };
    (status == 0).then_some(light != 0)
}

pub fn are_apps_dark() -> bool {
    is_light(w!("AppsUseLightTheme")) == Some(false)
}

/// The taskbar has its own light or dark setting, apart from the one for apps.
pub fn is_taskbar_dark(_apps_are_dark: bool) -> bool {
    is_light(w!("SystemUsesLightTheme")) != Some(true)
}
