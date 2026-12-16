use serde::Serialize;
use std::ffi::c_void;
use std::path::PathBuf;
use windows::core::{w, PCWSTR, PWSTR};
use windows::Win32::Foundation::{CloseHandle, BOOL, FILETIME, HANDLE, HWND, LPARAM, RECT};
use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_EXTENDED_FRAME_BOUNDS};
use windows::Win32::Graphics::Gdi::{
    EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFO, MONITORINFOEXW,
};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::ProcessStatus::{
    K32EmptyWorkingSet, K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS,
};
use windows::Win32::System::Registry::{
    RegCloseKey, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_CURRENT_USER, KEY_READ,
};
use windows::Win32::System::SystemInformation::GetSystemTimeAsFileTime;
use windows::Win32::System::Threading::{
    GetProcessTimes, OpenProcess, QueryFullProcessImageNameW, TerminateProcess, PROCESS_NAME_WIN32,
    PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SET_QUOTA, PROCESS_TERMINATE,
};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetWindowRect, GetWindowTextW, GetWindowThreadProcessId, IsHungAppWindow,
    IsIconic, IsWindow, IsWindowVisible, SetForegroundWindow, SetWindowPos, SetWindowTextW,
    ShowWindow, SystemParametersInfoW, SPI_GETWORKAREA, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOZORDER,
    SW_MINIMIZE, SW_RESTORE, SW_SHOW, SW_SHOWNORMAL, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS,
};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RobloxInstanceInfo {
    pub pid: u32,
    pub hwnd: usize,
    pub title: String,
    pub memory_mb: f64,
    pub uptime_sec: u64,
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub is_minimized: bool,
    pub account_id: Option<String>,
    pub username: Option<String>,
    pub auto_rejoin: bool,
    pub relaunch_count: u32,
    pub status_note: Option<String>,
    pub waiting_for_network: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MonitorInfo {
    pub index: usize,
    pub name: String,
    pub is_primary: bool,
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RobloxInstallStatus {
    pub installed: bool,
    pub updating: bool,
    pub message: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MemoryTrimResult {
    pub trimmed_count: usize,
    pub freed_mb: f64,
}

/// Verifies that an open process handle belongs to `RobloxPlayerBeta.exe`.
fn is_handle_roblox_process(hproc: HANDLE) -> bool {
    let mut buf = [0u16; 1024];
    let mut len = buf.len() as u32;
    let ok = unsafe {
        QueryFullProcessImageNameW(
            hproc,
            PROCESS_NAME_WIN32,
            PWSTR(buf.as_mut_ptr()),
            &mut len,
        )
        .is_ok()
    };
    if !ok || len == 0 {
        return false;
    }
    let path = String::from_utf16_lossy(&buf[..len as usize]);
    path.to_ascii_lowercase().ends_with("\\robloxplayerbeta.exe")
}

/// Validates that `hwnd_val` is an existing window owned by a verified `RobloxPlayerBeta.exe` process.
fn verify_roblox_hwnd(hwnd_val: usize) -> Result<HWND, String> {
    if hwnd_val == 0 {
        return Err("Window handle not available yet".to_string());
    }
    let hwnd = HWND(hwnd_val as *mut c_void);
    unsafe {
        if !IsWindow(hwnd).as_bool() {
            return Err("Window handle is no longer valid".to_string());
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if pid == 0 {
            return Err("Unable to resolve owning process for window".to_string());
        }
        let hproc = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid)
            .map_err(|_| "Refused window operation: unable to verify owning process".to_string())?;
        let is_roblox = is_handle_roblox_process(hproc);
        let _ = CloseHandle(hproc);
        if !is_roblox {
            return Err("Refused window operation: target window is not Roblox".to_string());
        }
    }
    Ok(hwnd)
}

fn is_process_running(target_exe: &str) -> bool {
    unsafe {
        let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
            return false;
        };
        let mut entry = PROCESSENTRY32W {
            dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        let mut found = false;
        if Process32FirstW(snap, &mut entry).is_ok() {
            loop {
                let len = entry
                    .szExeFile
                    .iter()
                    .position(|&c| c == 0)
                    .unwrap_or(entry.szExeFile.len());
                let exe_name = String::from_utf16_lossy(&entry.szExeFile[..len]);
                if exe_name.eq_ignore_ascii_case(target_exe) {
                    found = true;
                    break;
                }
                if Process32NextW(snap, &mut entry).is_err() {
                    break;
                }
            }
        }
        let _ = CloseHandle(snap);
        found
    }
}

fn has_roblox_protocol_registry() -> bool {
    unsafe {
        let mut hkey = HKEY::default();
        let status = RegOpenKeyExW(
            HKEY_CURRENT_USER,
            w!(r"Software\Classes\roblox-player\shell\open\command"),
            0,
            KEY_READ,
            &mut hkey,
        );
        if status.is_err() {
            return false;
        }
        let mut data_len = 0u32;
        let query_ok = RegQueryValueExW(
            hkey,
            PCWSTR::null(),
            None,
            None,
            None,
            Some(&mut data_len),
        )
        .is_ok()
            && data_len > 2;
        let _ = RegCloseKey(hkey);
        query_ok
    }
}

fn has_roblox_local_executable() -> bool {
    let Some(local_app_data) = std::env::var_os("LOCALAPPDATA") else {
        return false;
    };
    let versions_dir = PathBuf::from(local_app_data).join("Roblox").join("Versions");
    let Ok(entries) = std::fs::read_dir(versions_dir) else {
        return false;
    };
    for entry in entries.flatten() {
        if entry.path().join("RobloxPlayerBeta.exe").is_file() {
            return true;
        }
    }
    false
}

pub fn check_roblox_install() -> RobloxInstallStatus {
    let updating = is_process_running("RobloxPlayerInstaller.exe");
    let has_protocol = has_roblox_protocol_registry();
    let has_exe = has_roblox_local_executable();
    let installed = has_protocol && has_exe;

    if updating {
        RobloxInstallStatus {
            installed: has_protocol || has_exe,
            updating: true,
            message: "Roblox is currently updating (RobloxPlayerInstaller.exe is running). Wait for the update to finish before launching.".to_string(),
        }
    } else if installed {
        RobloxInstallStatus {
            installed: true,
            updating: false,
            message: "Roblox Player is installed and ready.".to_string(),
        }
    } else if has_protocol || has_exe {
        RobloxInstallStatus {
            installed: true,
            updating: false,
            message: if has_protocol {
                "Roblox protocol handler detected (ready to launch).".to_string()
            } else {
                "Roblox executable detected, but protocol handler may need repair.".to_string()
            },
        }
    } else {
        RobloxInstallStatus {
            installed: false,
            updating: false,
            message: "Roblox Player is not installed or the roblox-player protocol is missing. Install Roblox from roblox.com first.".to_string(),
        }
    }
}

pub fn list_monitors() -> Vec<MonitorInfo> {
    const MONITORINFOF_PRIMARY: u32 = 1;

    struct MonCtx {
        list: Vec<MonitorInfo>,
    }

    unsafe extern "system" fn mon_cb(
        hmon: HMONITOR,
        _hdc: HDC,
        _rect: *mut RECT,
        lparam: LPARAM,
    ) -> BOOL {
        let res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let ctx = &mut *(lparam.0 as *mut MonCtx);
            let mut info = MONITORINFOEXW::default();
            info.monitorInfo.cbSize = std::mem::size_of::<MONITORINFOEXW>() as u32;
            if GetMonitorInfoW(hmon, &mut info as *mut MONITORINFOEXW as *mut MONITORINFO).as_bool()
            {
                let work = info.monitorInfo.rcWork;
                let is_primary = (info.monitorInfo.dwFlags & MONITORINFOF_PRIMARY) != 0;
                let idx = ctx.list.len();
                let w = work.right - work.left;
                let h = work.bottom - work.top;
                ctx.list.push(MonitorInfo {
                    index: idx,
                    name: String::new(),
                    is_primary,
                    x: work.left,
                    y: work.top,
                    width: w,
                    height: h,
                });
            }
        }));
        if res.is_err() {
            return BOOL(0);
        }
        BOOL(1)
    }

    let mut ctx = MonCtx { list: Vec::new() };
    unsafe {
        let _ = EnumDisplayMonitors(
            HDC::default(),
            None,
            Some(mon_cb),
            LPARAM(&mut ctx as *mut MonCtx as isize),
        );
    }

    // Sort primary monitor first so index 0 is always Primary
    ctx.list.sort_by(|a, b| b.is_primary.cmp(&a.is_primary));
    for (i, m) in ctx.list.iter_mut().enumerate() {
        m.index = i;
        m.name = if m.is_primary {
            format!("Monitor {} (Primary · {}×{})", i + 1, m.width, m.height)
        } else {
            format!("Monitor {} ({}×{})", i + 1, m.width, m.height)
        };
    }

    ctx.list
}

pub fn list_roblox_pids() -> Vec<u32> {
    let mut pids = Vec::new();
    unsafe {
        if let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) {
            let mut entry = PROCESSENTRY32W {
                dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
                ..Default::default()
            };
            if Process32FirstW(snap, &mut entry).is_ok() {
                loop {
                    let len = entry
                        .szExeFile
                        .iter()
                        .position(|&c| c == 0)
                        .unwrap_or(entry.szExeFile.len());
                    let exe_name = String::from_utf16_lossy(&entry.szExeFile[..len]);
                    if exe_name.eq_ignore_ascii_case("RobloxPlayerBeta.exe") {
                        pids.push(entry.th32ProcessID);
                    }
                    if Process32NextW(snap, &mut entry).is_err() {
                        break;
                    }
                }
            }
            let _ = CloseHandle(snap);
        }
    }
    pids
}

pub fn list_roblox_instances() -> Vec<RobloxInstanceInfo> {
    use std::collections::HashMap;

    struct ProcMeta {
        memory_mb: f64,
        uptime_sec: u64,
    }

    let mut procs: HashMap<u32, ProcMeta> = HashMap::new();

    unsafe {
        if let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) {
            let mut entry = PROCESSENTRY32W {
                dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
                ..Default::default()
            };
            let now_ft = GetSystemTimeAsFileTime();
            let now_100ns = ((now_ft.dwHighDateTime as u64) << 32) | (now_ft.dwLowDateTime as u64);

            if Process32FirstW(snap, &mut entry).is_ok() {
                loop {
                    let len = entry
                        .szExeFile
                        .iter()
                        .position(|&c| c == 0)
                        .unwrap_or(entry.szExeFile.len());
                    let exe_name = String::from_utf16_lossy(&entry.szExeFile[..len]);
                    if exe_name.eq_ignore_ascii_case("RobloxPlayerBeta.exe") {
                        let pid = entry.th32ProcessID;
                        let mut memory_mb = 0.0;
                        let mut uptime_sec = 0;

                        if let Ok(hproc) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid)
                        {
                            let mut pmc = PROCESS_MEMORY_COUNTERS {
                                cb: std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32,
                                ..Default::default()
                            };
                            if K32GetProcessMemoryInfo(
                                hproc,
                                &mut pmc,
                                std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32,
                            )
                            .as_bool()
                            {
                                memory_mb =
                                    ((pmc.WorkingSetSize as f64) / (1024.0 * 1024.0) * 10.0).round()
                                        / 10.0;
                            }

                            let mut creation = FILETIME::default();
                            let mut exit = FILETIME::default();
                            let mut kernel = FILETIME::default();
                            let mut user = FILETIME::default();
                            if GetProcessTimes(
                                hproc,
                                &mut creation,
                                &mut exit,
                                &mut kernel,
                                &mut user,
                            )
                            .is_ok()
                            {
                                let c_100ns = ((creation.dwHighDateTime as u64) << 32)
                                    | (creation.dwLowDateTime as u64);
                                if now_100ns > c_100ns {
                                    uptime_sec = (now_100ns - c_100ns) / 10_000_000;
                                }
                            }
                            let _ = CloseHandle(hproc);
                        }

                        procs.insert(
                            pid,
                            ProcMeta {
                                memory_mb,
                                uptime_sec,
                            },
                        );
                    }
                    if Process32NextW(snap, &mut entry).is_err() {
                        break;
                    }
                }
            }
            let _ = CloseHandle(snap);
        }
    }

    if procs.is_empty() {
        return Vec::new();
    }

    struct EnumCtx {
        procs: HashMap<u32, ProcMeta>,
        found: HashMap<u32, RobloxInstanceInfo>,
    }

    unsafe extern "system" fn enum_cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let ctx = &mut *(lparam.0 as *mut EnumCtx);
            if !IsWindowVisible(hwnd).as_bool() {
                return;
            }
            let mut pid = 0u32;
            GetWindowThreadProcessId(hwnd, Some(&mut pid));
            if let Some(meta) = ctx.procs.get(&pid) {
                let mut title_buf = [0u16; 256];
                let len = GetWindowTextW(hwnd, &mut title_buf);
                let title = if len > 0 {
                    String::from_utf16_lossy(&title_buf[..len as usize])
                } else {
                    "Roblox".to_string()
                };

                let mut rect = RECT::default();
                let _ = GetWindowRect(hwnd, &mut rect);
                let w = rect.right - rect.left;
                let h = rect.bottom - rect.top;

                let is_min = IsIconic(hwnd).as_bool();
                if !is_min && (w < 100 || h < 80) {
                    return;
                }

                let replace = match ctx.found.get(&pid) {
                    None => true,
                    Some(prev) => {
                        (w as i64).saturating_mul(h as i64)
                            > (prev.width as i64).saturating_mul(prev.height as i64)
                    }
                };
                if replace {
                    ctx.found.insert(
                        pid,
                        RobloxInstanceInfo {
                            pid,
                            hwnd: hwnd.0 as usize,
                            title,
                            memory_mb: meta.memory_mb,
                            uptime_sec: meta.uptime_sec,
                            x: rect.left,
                            y: rect.top,
                            width: w,
                            height: h,
                            is_minimized: is_min,
                            account_id: None,
                            username: None,
                            auto_rejoin: false,
                            relaunch_count: 0,
                            status_note: None,
                            waiting_for_network: false,
                        },
                    );
                }
            }
        }));
        if res.is_err() {
            return BOOL(0);
        }
        BOOL(1)
    }

    let mut ctx = EnumCtx {
        procs,
        found: HashMap::new(),
    };

    unsafe {
        let _ = EnumWindows(Some(enum_cb), LPARAM(&mut ctx as *mut EnumCtx as isize));
    }

    let mut result: Vec<RobloxInstanceInfo> = Vec::new();
    for (pid, meta) in &ctx.procs {
        if let Some(inst) = ctx.found.remove(pid) {
            result.push(inst);
        } else {
            result.push(RobloxInstanceInfo {
                pid: *pid,
                hwnd: 0,
                title: "Roblox (Starting...)".to_string(),
                memory_mb: meta.memory_mb,
                uptime_sec: meta.uptime_sec,
                x: 0,
                y: 0,
                width: 0,
                height: 0,
                is_minimized: false,
                account_id: None,
                username: None,
                auto_rejoin: false,
                relaunch_count: 0,
                status_note: None,
                waiting_for_network: false,
            });
        }
    }

    result.sort_by(|a, b| b.uptime_sec.cmp(&a.uptime_sec).then(a.pid.cmp(&b.pid)));
    result
}

pub fn is_window_hung(hwnd_val: usize) -> bool {
    if hwnd_val == 0 {
        return false;
    }
    let hwnd = HWND(hwnd_val as *mut c_void);
    unsafe {
        if !IsWindow(hwnd).as_bool() {
            return false;
        }
        IsHungAppWindow(hwnd).as_bool()
    }
}

pub fn focus_window(hwnd_val: usize) -> Result<(), String> {
    let hwnd = verify_roblox_hwnd(hwnd_val)?;
    unsafe {
        if IsIconic(hwnd).as_bool() {
            let _ = ShowWindow(hwnd, SW_RESTORE);
        } else {
            let _ = ShowWindow(hwnd, SW_SHOW);
        }
        let _ = SetForegroundWindow(hwnd);
    }
    Ok(())
}

pub fn minimize_window(hwnd_val: usize) -> Result<(), String> {
    if hwnd_val == 0 {
        return Ok(());
    }
    let hwnd = verify_roblox_hwnd(hwnd_val)?;
    unsafe {
        let _ = ShowWindow(hwnd, SW_MINIMIZE);
    }
    Ok(())
}

pub fn set_window_title(hwnd_val: usize, title: &str) -> Result<(), String> {
    let hwnd = verify_roblox_hwnd(hwnd_val)?;
    let wide: Vec<u16> = title.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        SetWindowTextW(hwnd, PCWSTR(wide.as_ptr()))
            .map_err(|e| format!("Failed to set window title: {}", e))?;
    }
    Ok(())
}

pub fn close_process(pid: u32) -> Result<(), String> {
    unsafe {
        let hproc = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_TERMINATE, false, pid)
            .map_err(|e| format!("Failed to open PID {}: {}", pid, e))?;
        if !is_handle_roblox_process(hproc) {
            let _ = CloseHandle(hproc);
            return Err(format!(
                "Refused to terminate PID {}: process is not RobloxPlayerBeta.exe",
                pid
            ));
        }
        let res = TerminateProcess(hproc, 0);
        let _ = CloseHandle(hproc);
        res.map_err(|e| format!("Failed to terminate PID {}: {}", pid, e))
    }
}

pub fn close_all_roblox() -> Result<usize, String> {
    let instances = list_roblox_instances();
    let mut closed = 0;
    for inst in instances {
        if close_process(inst.pid).is_ok() {
            closed += 1;
        }
    }
    Ok(closed)
}

pub fn minimize_all_roblox() -> Result<usize, String> {
    let instances = list_roblox_instances();
    let mut count = 0;
    for inst in instances {
        if inst.hwnd != 0 && minimize_window(inst.hwnd).is_ok() {
            count += 1;
        }
    }
    Ok(count)
}

fn query_working_set_bytes(hproc: HANDLE) -> usize {
    let mut pmc = PROCESS_MEMORY_COUNTERS {
        cb: std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32,
        ..Default::default()
    };
    let ok = unsafe {
        K32GetProcessMemoryInfo(
            hproc,
            &mut pmc,
            std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32,
        )
        .as_bool()
    };
    if ok {
        pmc.WorkingSetSize
    } else {
        0
    }
}

/// Safely trims unused physical RAM working set pages from running `RobloxPlayerBeta.exe` processes
/// using the standard Win32 `K32EmptyWorkingSet` API (no memory injection or FastFlag changes).
pub fn trim_roblox_memory() -> Result<MemoryTrimResult, String> {
    let pids = list_roblox_pids();
    let mut trimmed_count = 0usize;
    let mut freed_bytes: u64 = 0;

    for pid in pids {
        unsafe {
            let Ok(hproc) =
                OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SET_QUOTA, false, pid)
            else {
                continue;
            };
            if is_handle_roblox_process(hproc) {
                let before = query_working_set_bytes(hproc);
                if K32EmptyWorkingSet(hproc).as_bool() {
                    trimmed_count += 1;
                    let after = query_working_set_bytes(hproc);
                    let delta = before.saturating_sub(after) as u64;
                    freed_bytes = freed_bytes.saturating_add(delta);
                }
            }
            let _ = CloseHandle(hproc);
        }
    }

    let freed_mb = ((freed_bytes as f64) / (1024.0 * 1024.0) * 10.0).round() / 10.0;
    Ok(MemoryTrimResult {
        trimmed_count,
        freed_mb,
    })
}

pub fn resize_window(hwnd_val: usize, width: i32, height: i32) -> Result<(), String> {
    let w = width.clamp(320, 3840);
    let h = height.clamp(240, 2160);
    let hwnd = verify_roblox_hwnd(hwnd_val)?;
    unsafe {
        if IsIconic(hwnd).as_bool() {
            let _ = ShowWindow(hwnd, SW_RESTORE);
        }
        SetWindowPos(
            hwnd,
            HWND::default(),
            0,
            0,
            w,
            h,
            SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE,
        )
        .map_err(|e| format!("Failed to resize window: {}", e))?;
    }
    Ok(())
}

pub fn resize_roblox_windows(width: i32, height: i32) -> Result<usize, String> {
    let w = width.clamp(320, 3840);
    let h = height.clamp(240, 2160);
    let instances = list_roblox_instances();
    let mut count = 0usize;
    for inst in instances {
        if inst.hwnd != 0 && resize_window(inst.hwnd, w, h).is_ok() {
            count += 1;
        }
    }
    Ok(count)
}

/// Computes DPI-accurate invisible window frame borders using DWM extended frame bounds.
/// Falls back to `(0, 0, 0, 0)` if DWM attributes are unavailable.
fn query_dwm_border_insets(hwnd: HWND) -> (i32, i32, i32, i32) {
    let mut win_rect = RECT::default();
    let mut frame_rect = RECT::default();
    unsafe {
        if GetWindowRect(hwnd, &mut win_rect).is_err() {
            return (0, 0, 0, 0);
        }
        if DwmGetWindowAttribute(
            hwnd,
            DWMWA_EXTENDED_FRAME_BOUNDS,
            &mut frame_rect as *mut RECT as *mut c_void,
            std::mem::size_of::<RECT>() as u32,
        )
        .is_err()
        {
            return (0, 0, 0, 0);
        }
    }
    let left = (frame_rect.left - win_rect.left).clamp(0, 32);
    let top = (frame_rect.top - win_rect.top).clamp(0, 32);
    let right = (win_rect.right - frame_rect.right).clamp(0, 32);
    let bottom = (win_rect.bottom - frame_rect.bottom).clamp(0, 32);
    (left, top, right, bottom)
}

pub fn arrange_windows(mode: &str, custom_cols: u32, monitor_index: usize) -> Result<usize, String> {
    let instances: Vec<RobloxInstanceInfo> = list_roblox_instances()
        .into_iter()
        .filter(|i| i.hwnd != 0)
        .collect();

    let n = instances.len();
    if n == 0 {
        return Ok(0);
    }

    let monitors = list_monitors();
    let (screen_x, screen_y, screen_w, screen_h) = if let Some(mon) =
        monitors.get(monitor_index).or_else(|| monitors.first())
    {
        (mon.x, mon.y, mon.width, mon.height)
    } else {
        let mut work_area = RECT::default();
        unsafe {
            SystemParametersInfoW(
                SPI_GETWORKAREA,
                0,
                Some(&mut work_area as *mut RECT as *mut c_void),
                SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
            )
            .map_err(|e| format!("Failed to query screen work area: {}", e))?;
        }
        (
            work_area.left,
            work_area.top,
            work_area.right - work_area.left,
            work_area.bottom - work_area.top,
        )
    };

    if mode == "cascade" {
        let win_w = (screen_w as f64 * 0.55) as i32;
        let win_h = (screen_h as f64 * 0.60) as i32;
        let step = 38;
        for (i, inst) in instances.iter().enumerate() {
            let hwnd = HWND(inst.hwnd as *mut c_void);
            let x = screen_x + ((i as i32) * step) % (screen_w - win_w).max(1);
            let y = screen_y + ((i as i32) * step) % (screen_h - win_h).max(1);
            unsafe {
                let _ = ShowWindow(hwnd, SW_RESTORE);
                let _ = SetWindowPos(hwnd, HWND::default(), x, y, win_w, win_h, SWP_NOZORDER);
            }
        }
        return Ok(n);
    }

    let cols: usize = match mode {
        "side_by_side" => n.clamp(1, 16),
        "grid_2x2" => 2,
        "grid_3x2" => 3,
        "custom" if custom_cols > 0 => custom_cols.clamp(1, 16) as usize,
        _ => {
            if n == 1 {
                1
            } else if n <= 4 {
                2
            } else if n <= 9 {
                3
            } else {
                4
            }
        }
    };

    let rows = (n + cols - 1) / cols;
    let cell_w = screen_w / (cols as i32);
    let cell_h = screen_h / (rows as i32);

    for (i, inst) in instances.iter().enumerate() {
        let col = (i % cols) as i32;
        let row = (i / cols) as i32;

        let hwnd = HWND(inst.hwnd as *mut c_void);
        unsafe {
            let _ = ShowWindow(hwnd, SW_RESTORE);
        }

        let (pad_left, pad_top, pad_right, pad_bottom) = query_dwm_border_insets(hwnd);

        let x = screen_x + col * cell_w - pad_left;
        let y = screen_y + row * cell_h - pad_top;
        let w = cell_w + pad_left + pad_right;
        let h = cell_h + pad_top + pad_bottom;

        unsafe {
            let _ = SetWindowPos(
                hwnd,
                HWND::default(),
                x,
                y,
                w,
                h,
                SWP_NOZORDER | SWP_NOACTIVATE,
            );
        }
    }

    Ok(n)
}

fn shell_execute_open(target: &str, err_context: &str) -> Result<(), String> {
    let wide_target: Vec<u16> = target.encode_utf16().chain(std::iter::once(0)).collect();
    let res = unsafe {
        ShellExecuteW(
            None,
            w!("open"),
            PCWSTR(wide_target.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        )
    };
    if (res.0 as isize) <= 32 {
        return Err(format!("{} (code {})", err_context, res.0 as isize));
    }
    Ok(())
}

pub fn open_roblox_uri(uri: &str) -> Result<(), String> {
    if !uri.starts_with("roblox-player:") {
        return Err("Refused to launch URI: must begin with roblox-player:".to_string());
    }
    if uri.chars().any(|c| c == '\0' || c.is_control()) {
        return Err("Refused to launch URI: contains invalid control characters".to_string());
    }
    shell_execute_open(
        uri,
        "Failed to launch Roblox protocol. Is Roblox Player installed?",
    )
}

pub fn open_https_url(raw_url: &str) -> Result<(), String> {
    let trimmed = raw_url.trim();
    if trimmed.is_empty() || trimmed.chars().any(|c| c == '\0' || c.is_control()) {
        return Err("Invalid URL.".to_string());
    }
    let parsed = url::Url::parse(trimmed).map_err(|_| "Malformed URL.".to_string())?;
    if parsed.scheme() != "https" {
        return Err("Only https:// URLs are allowed.".to_string());
    }
    if !parsed.username().is_empty() || parsed.password().is_some() {
        return Err("URLs with embedded credentials are not allowed.".to_string());
    }
    let host = parsed
        .host_str()
        .map(|h| h.to_ascii_lowercase())
        .ok_or_else(|| "URL is missing a host.".to_string())?;

    const ALLOWED_HOSTS: &[&str] = &["github.com", "discord.com", "www.roblox.com", "roblox.com"];
    if !ALLOWED_HOSTS.contains(&host.as_str()) {
        return Err(format!("External host '{}' is not on the allowlist.", host));
    }

    shell_execute_open(parsed.as_str(), "Failed to open external URL")
}
