use serde::Serialize;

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

#[cfg(windows)]
pub fn list_monitors() -> Vec<MonitorInfo> {
    use windows::Win32::Foundation::{BOOL, LPARAM, RECT};
    use windows::Win32::Graphics::Gdi::{
        EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFOEXW,
    };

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
        let ctx = &mut *(lparam.0 as *mut MonCtx);
        let mut info = MONITORINFOEXW::default();
        info.monitorInfo.cbSize = std::mem::size_of::<MONITORINFOEXW>() as u32;
        if GetMonitorInfoW(hmon, &mut info.monitorInfo as *mut _ as *mut _).as_bool() {
            let work = info.monitorInfo.rcWork;
            let is_primary = (info.monitorInfo.dwFlags & MONITORINFOF_PRIMARY) != 0;
            let dev_len = info
                .szDevice
                .iter()
                .position(|&c| c == 0)
                .unwrap_or(info.szDevice.len());
            let raw_name = String::from_utf16_lossy(&info.szDevice[..dev_len]);
            let clean_name = raw_name.trim_start_matches(r"\\.\").to_string();
            let idx = ctx.list.len();
            let w = work.right - work.left;
            let h = work.bottom - work.top;
            ctx.list.push(MonitorInfo {
                index: idx,
                name: if is_primary {
                    format!("Monitor {} (Primary · {}×{})", idx + 1, w, h)
                } else {
                    format!("Monitor {} ({} · {}×{})", idx + 1, clean_name, w, h)
                },
                is_primary,
                x: work.left,
                y: work.top,
                width: w,
                height: h,
            });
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

#[cfg(not(windows))]
pub fn list_monitors() -> Vec<MonitorInfo> {
    Vec::new()
}

#[cfg(windows)]
pub fn list_roblox_pids() -> Vec<u32> {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
        TH32CS_SNAPPROCESS,
    };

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

#[cfg(not(windows))]
pub fn list_roblox_pids() -> Vec<u32> {
    Vec::new()
}

#[cfg(windows)]
pub fn list_roblox_instances() -> Vec<RobloxInstanceInfo> {
    use std::collections::HashMap;
    use windows::Win32::Foundation::{CloseHandle, BOOL, FILETIME, HWND, LPARAM, RECT};
    use windows::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
        TH32CS_SNAPPROCESS,
    };
    use windows::Win32::System::ProcessStatus::{K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS};
    use windows::Win32::System::SystemInformation::GetSystemTimeAsFileTime;
    use windows::Win32::System::Threading::{
        GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetWindowRect, GetWindowTextW, GetWindowThreadProcessId, IsIconic,
        IsWindowVisible,
    };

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
        let ctx = &mut *(lparam.0 as *mut EnumCtx);
        if !IsWindowVisible(hwnd).as_bool() {
            return BOOL(1);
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
                return BOOL(1);
            }

            let replace = match ctx.found.get(&pid) {
                None => true,
                Some(prev) => (w * h) > (prev.width * prev.height),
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
                    },
                );
            }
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
            });
        }
    }

    result.sort_by(|a, b| b.uptime_sec.cmp(&a.uptime_sec).then(a.pid.cmp(&b.pid)));
    result
}

#[cfg(not(windows))]
pub fn list_roblox_instances() -> Vec<RobloxInstanceInfo> {
    Vec::new()
}

#[cfg(windows)]
pub fn focus_window(hwnd_val: usize) -> Result<(), String> {
    use std::ffi::c_void;
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::{
        IsIconic, SetForegroundWindow, ShowWindow, SW_RESTORE, SW_SHOW,
    };

    if hwnd_val == 0 {
        return Err("Window handle not available yet".to_string());
    }
    let hwnd = HWND(hwnd_val as *mut c_void);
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

#[cfg(windows)]
pub fn minimize_window(hwnd_val: usize) -> Result<(), String> {
    use std::ffi::c_void;
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::{ShowWindow, SW_MINIMIZE};

    if hwnd_val == 0 {
        return Ok(());
    }
    unsafe {
        let _ = ShowWindow(HWND(hwnd_val as *mut c_void), SW_MINIMIZE);
    }
    Ok(())
}

#[cfg(windows)]
pub fn set_window_title(hwnd_val: usize, title: &str) -> Result<(), String> {
    use std::ffi::c_void;
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::SetWindowTextW;

    if hwnd_val == 0 {
        return Err("Window handle not available".to_string());
    }
    let wide: Vec<u16> = title.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        SetWindowTextW(HWND(hwnd_val as *mut c_void), PCWSTR(wide.as_ptr()))
            .map_err(|e| format!("Failed to set window title: {}", e))?;
    }
    Ok(())
}

#[cfg(windows)]
pub fn close_process(pid: u32) -> Result<(), String> {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Threading::{OpenProcess, TerminateProcess, PROCESS_TERMINATE};

    unsafe {
        let hproc = OpenProcess(PROCESS_TERMINATE, false, pid)
            .map_err(|e| format!("Failed to open PID {}: {}", pid, e))?;
        let res = TerminateProcess(hproc, 0);
        let _ = CloseHandle(hproc);
        res.map_err(|e| format!("Failed to terminate PID {}: {}", pid, e))
    }
}

#[cfg(windows)]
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

#[cfg(windows)]
pub fn minimize_all_roblox() -> Result<usize, String> {
    let instances = list_roblox_instances();
    let mut count = 0;
    for inst in instances {
        if inst.hwnd != 0 {
            let _ = minimize_window(inst.hwnd);
            count += 1;
        }
    }
    Ok(count)
}

#[cfg(windows)]
pub fn arrange_windows(mode: &str, custom_cols: u32, monitor_index: usize) -> Result<usize, String> {
    use std::ffi::c_void;
    use windows::Win32::Foundation::{HWND, RECT};
    use windows::Win32::UI::WindowsAndMessaging::{
        SetWindowPos, ShowWindow, SystemParametersInfoW, SPI_GETWORKAREA, SWP_NOACTIVATE,
        SWP_NOZORDER, SW_RESTORE, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS,
    };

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
        "side_by_side" => n.max(1),
        "grid_2x2" => 2,
        "grid_3x2" => 3,
        "custom" if custom_cols > 0 => custom_cols as usize,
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

    let pad_x = 7;
    let pad_bottom = 7;

    for (i, inst) in instances.iter().enumerate() {
        let col = (i % cols) as i32;
        let row = (i / cols) as i32;

        let x = screen_x + col * cell_w - pad_x;
        let y = screen_y + row * cell_h;
        let w = cell_w + pad_x * 2;
        let h = cell_h + pad_bottom;

        let hwnd = HWND(inst.hwnd as *mut c_void);
        unsafe {
            let _ = ShowWindow(hwnd, SW_RESTORE);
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

#[cfg(windows)]
pub fn open_roblox_uri(uri: &str) -> Result<(), String> {
    use windows::core::{w, PCWSTR};
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

    let wide_uri: Vec<u16> = uri.encode_utf16().chain(std::iter::once(0)).collect();
    let res = unsafe {
        ShellExecuteW(
            None,
            w!("open"),
            PCWSTR(wide_uri.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        )
    };
    if (res.0 as isize) <= 32 {
        return Err(format!(
            "Failed to launch Roblox protocol (code {}). Is Roblox Player installed?",
            res.0 as isize
        ));
    }
    Ok(())
}

#[cfg(not(windows))]
pub fn focus_window(_hwnd: usize) -> Result<(), String> { Ok(()) }
#[cfg(not(windows))]
pub fn minimize_window(_hwnd: usize) -> Result<(), String> { Ok(()) }
#[cfg(not(windows))]
pub fn set_window_title(_hwnd: usize, _title: &str) -> Result<(), String> { Ok(()) }
#[cfg(not(windows))]
pub fn close_process(_pid: u32) -> Result<(), String> { Ok(()) }
#[cfg(not(windows))]
pub fn close_all_roblox() -> Result<usize, String> { Ok(0) }
#[cfg(not(windows))]
pub fn minimize_all_roblox() -> Result<usize, String> { Ok(0) }
#[cfg(not(windows))]
pub fn arrange_windows(_mode: &str, _custom_cols: u32, _monitor_index: usize) -> Result<usize, String> { Ok(0) }
#[cfg(not(windows))]
pub fn open_roblox_uri(_uri: &str) -> Result<(), String> { Ok(()) }
