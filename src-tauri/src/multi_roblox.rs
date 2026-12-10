use serde::Serialize;
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex};
use std::thread;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MultiRobloxStatus {
    pub enabled: bool,
    pub mutex_held: bool,
    pub event_held: bool,
    pub last_handles_closed: usize,
    pub message: String,
}

enum ControlMsg {
    Enable(Sender<(bool, bool, String)>),
    Disable(Sender<()>),
}

pub struct MultiRobloxEngine {
    tx: Mutex<Sender<ControlMsg>>,
    status: Arc<Mutex<MultiRobloxStatus>>,
}

impl MultiRobloxEngine {
    pub fn new() -> Self {
        let (tx, rx) = mpsc::channel::<ControlMsg>();
        let status = Arc::new(Mutex::new(MultiRobloxStatus {
            enabled: false,
            mutex_held: false,
            event_held: false,
            last_handles_closed: 0,
            message: "Multi-Roblox is disabled".to_string(),
        }));

        thread::spawn(move || {
            #[cfg(windows)]
            {
                use windows::core::w;
                use windows::Win32::Foundation::{CloseHandle, GetLastError, ERROR_ALREADY_EXISTS, HANDLE};
                use windows::Win32::System::Threading::{CreateEventW, CreateMutexW};

                let mut mutex_handle: Option<HANDLE> = None;
                let mut event_handle: Option<HANDLE> = None;

                while let Ok(msg) = rx.recv() {
                    match msg {
                        ControlMsg::Enable(reply) => {
                            let mut notes = Vec::new();

                            if mutex_handle.is_none() {
                                unsafe {
                                    match CreateMutexW(None, true, w!("ROBLOX_singletonMutex")) {
                                        Ok(h) if !h.is_invalid() => {
                                            if GetLastError() == ERROR_ALREADY_EXISTS {
                                                notes.push("Mutex already existed (attached)".to_string());
                                            }
                                            mutex_handle = Some(h);
                                        }
                                        Ok(_) => notes.push("Mutex returned invalid handle".to_string()),
                                        Err(e) => notes.push(format!("Mutex error: {}", e)),
                                    }
                                }
                            }

                            if event_handle.is_none() {
                                unsafe {
                                    match CreateEventW(None, true, false, w!("ROBLOX_singletonEvent")) {
                                        Ok(h) if !h.is_invalid() => {
                                            if GetLastError() == ERROR_ALREADY_EXISTS {
                                                notes.push("Event already existed (attached)".to_string());
                                            }
                                            event_handle = Some(h);
                                        }
                                        Ok(_) => notes.push("Event returned invalid handle".to_string()),
                                        Err(e) => notes.push(format!("Event error: {}", e)),
                                    }
                                }
                            }

                            let msg_str = if notes.is_empty() {
                                "Active — holding ROBLOX_singletonEvent & ROBLOX_singletonMutex".to_string()
                            } else {
                                format!("Active ({})", notes.join("; "))
                            };

                            let _ = reply.send((mutex_handle.is_some(), event_handle.is_some(), msg_str));
                        }
                        ControlMsg::Disable(reply) => {
                            unsafe {
                                if let Some(h) = mutex_handle.take() {
                                    let _ = CloseHandle(h);
                                }
                                if let Some(h) = event_handle.take() {
                                    let _ = CloseHandle(h);
                                }
                            }
                            let _ = reply.send(());
                        }
                    }
                }

                // Cleanup on exit
                unsafe {
                    if let Some(h) = mutex_handle.take() {
                        let _ = CloseHandle(h);
                    }
                    if let Some(h) = event_handle.take() {
                        let _ = CloseHandle(h);
                    }
                }
            }

            #[cfg(not(windows))]
            {
                while let Ok(msg) = rx.recv() {
                    match msg {
                        ControlMsg::Enable(reply) => {
                            let _ = reply.send((false, false, "Windows only".to_string()));
                        }
                        ControlMsg::Disable(reply) => {
                            let _ = reply.send(());
                        }
                    }
                }
            }
        });

        Self {
            tx: Mutex::new(tx),
            status,
        }
    }

    pub fn set_enabled(&self, enable: bool) -> MultiRobloxStatus {
        let tx = self.tx.lock().unwrap();
        if enable {
            let (rtx, rrx) = mpsc::channel();
            let _ = tx.send(ControlMsg::Enable(rtx));
            if let Ok((m, e, msg)) = rrx.recv() {
                let mut st = self.status.lock().unwrap();
                st.enabled = true;
                st.mutex_held = m;
                st.event_held = e;
                st.message = msg;
                return st.clone();
            }
        } else {
            let (rtx, rrx) = mpsc::channel();
            let _ = tx.send(ControlMsg::Disable(rtx));
            let _ = rrx.recv();
            let mut st = self.status.lock().unwrap();
            st.enabled = false;
            st.mutex_held = false;
            st.event_held = false;
            st.message = "Multi-Roblox is disabled".to_string();
            return st.clone();
        }
        self.status.lock().unwrap().clone()
    }

    pub fn get_status(&self) -> MultiRobloxStatus {
        self.status.lock().unwrap().clone()
    }

    pub fn sweep_singleton_handles(&self) -> Result<usize, String> {
        let closed = close_roblox_singleton_handles()?;
        let mut st = self.status.lock().unwrap();
        st.last_handles_closed = closed;
        Ok(closed)
    }
}

/// Scans all running `RobloxPlayerBeta.exe` processes and closes any open kernel handles
/// pointing to `ROBLOX_singletonEvent` or `ROBLOX_singletonMutex` so additional instances
/// can launch even if Roblox was started before XernityMultiple.
#[cfg(windows)]
pub fn close_roblox_singleton_handles() -> Result<usize, String> {
    use std::collections::HashSet;
    use std::ffi::c_void;
    use windows::core::s;
    use windows::Win32::Foundation::{
        CloseHandle, DuplicateHandle, DUPLICATE_CLOSE_SOURCE, DUPLICATE_SAME_ACCESS, HANDLE,
        NTSTATUS, STATUS_INFO_LENGTH_MISMATCH, UNICODE_STRING,
    };
    use windows::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
        TH32CS_SNAPPROCESS,
    };
    use windows::Win32::System::LibraryLoader::{GetModuleHandleA, GetProcAddress};
    use windows::Win32::System::Threading::{
        GetCurrentProcess, OpenProcess, PROCESS_DUP_HANDLE,
    };

    const SYSTEM_EXTENDED_HANDLE_INFORMATION: u32 = 64;
    const OBJECT_NAME_INFORMATION: u32 = 1;
    const OBJECT_TYPE_INFORMATION: u32 = 2;

    #[repr(C)]
    struct SystemHandleTableEntryInfoEx {
        object: *mut c_void,
        unique_process_id: usize,
        handle_value: usize,
        granted_access: u32,
        creator_back_trace_index: u16,
        object_type_index: u16,
        handle_attributes: u32,
        reserved: u32,
    }

    #[repr(C)]
    struct SystemHandleInformationEx {
        number_of_handles: usize,
        reserved: usize,
        handles: [SystemHandleTableEntryInfoEx; 1],
    }

    type NtQuerySystemInformationFn = unsafe extern "system" fn(
        system_information_class: u32,
        system_information: *mut c_void,
        system_information_length: u32,
        return_length: *mut u32,
    ) -> NTSTATUS;

    type NtQueryObjectFn = unsafe extern "system" fn(
        handle: HANDLE,
        object_information_class: u32,
        object_information: *mut c_void,
        object_information_length: u32,
        return_length: *mut u32,
    ) -> NTSTATUS;

    // 1. Collect PIDs of RobloxPlayerBeta.exe
    let mut roblox_pids: HashSet<usize> = HashSet::new();
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0)
            .map_err(|e| format!("Process snapshot failed: {}", e))?;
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
                    roblox_pids.insert(entry.th32ProcessID as usize);
                }
                if Process32NextW(snap, &mut entry).is_err() {
                    break;
                }
            }
        }
        let _ = CloseHandle(snap);
    }

    if roblox_pids.is_empty() {
        return Ok(0);
    }

    // 2. Resolve NtQuerySystemInformation and NtQueryObject from ntdll.dll
    let (nt_query_sys_info, nt_query_object): (NtQuerySystemInformationFn, NtQueryObjectFn) = unsafe {
        let ntdll = GetModuleHandleA(s!("ntdll.dll"))
            .map_err(|e| format!("Failed to get ntdll handle: {}", e))?;
        let p_sys = GetProcAddress(ntdll, s!("NtQuerySystemInformation"))
            .ok_or_else(|| "NtQuerySystemInformation not found".to_string())?;
        let p_obj = GetProcAddress(ntdll, s!("NtQueryObject"))
            .ok_or_else(|| "NtQueryObject not found".to_string())?;
        (std::mem::transmute(p_sys), std::mem::transmute(p_obj))
    };

    // 3. Query all system handles
    let mut buf_size: u32 = 1024 * 1024;
    let mut buffer: Vec<u8> = vec![0u8; buf_size as usize];
    loop {
        let mut ret_len: u32 = 0;
        let status = unsafe {
            nt_query_sys_info(
                SYSTEM_EXTENDED_HANDLE_INFORMATION,
                buffer.as_mut_ptr() as *mut c_void,
                buf_size,
                &mut ret_len,
            )
        };
        if status == STATUS_INFO_LENGTH_MISMATCH {
            buf_size = (ret_len.max(buf_size) as usize + 512 * 1024) as u32;
            if buf_size > 128 * 1024 * 1024 {
                return Err("System handle table too large".to_string());
            }
            buffer.resize(buf_size as usize, 0);
            continue;
        }
        if status.is_err() {
            return Err(format!("NtQuerySystemInformation failed: 0x{:08X}", status.0));
        }
        break;
    }

    let mut closed_count = 0usize;

    unsafe {
        let info = &*(buffer.as_ptr() as *const SystemHandleInformationEx);
        let entries = std::slice::from_raw_parts(info.handles.as_ptr(), info.number_of_handles);
        let current_proc = GetCurrentProcess();

        // Open handles to target Roblox processes once per PID
        let mut proc_handles: std::collections::HashMap<usize, HANDLE> =
            std::collections::HashMap::new();
        for &pid in &roblox_pids {
            if let Ok(h) = OpenProcess(PROCESS_DUP_HANDLE, false, pid as u32) {
                proc_handles.insert(pid, h);
            }
        }

        let mut type_buf = vec![0u8; 1024];
        let mut name_buf = vec![0u8; 4096];

        for entry in entries {
            let Some(&src_proc) = proc_handles.get(&entry.unique_process_id) else {
                continue;
            };

            let mut dup_handle = HANDLE::default();
            let dup_ok = DuplicateHandle(
                src_proc,
                HANDLE(entry.handle_value as *mut c_void),
                current_proc,
                &mut dup_handle,
                0,
                false,
                DUPLICATE_SAME_ACCESS,
            );
            if dup_ok.is_err() {
                continue;
            }

            // First check ObjectTypeInformation — safe against named-pipe deadlocks
            let mut ret_len = 0u32;
            let type_status = nt_query_object(
                dup_handle,
                OBJECT_TYPE_INFORMATION,
                type_buf.as_mut_ptr() as *mut c_void,
                type_buf.len() as u32,
                &mut ret_len,
            );

            let mut is_event_or_mutant = false;
            if type_status.is_ok() {
                let ustr = &*(type_buf.as_ptr() as *const UNICODE_STRING);
                if !ustr.Buffer.is_null() && ustr.Length > 0 {
                    let chars = std::slice::from_raw_parts(
                        ustr.Buffer.0,
                        (ustr.Length / 2) as usize,
                    );
                    let type_name = String::from_utf16_lossy(chars);
                    if type_name == "Event" || type_name == "Mutant" {
                        is_event_or_mutant = true;
                    }
                }
            }

            let mut should_close_source = false;
            if is_event_or_mutant {
                let mut name_ret = 0u32;
                let name_status = nt_query_object(
                    dup_handle,
                    OBJECT_NAME_INFORMATION,
                    name_buf.as_mut_ptr() as *mut c_void,
                    name_buf.len() as u32,
                    &mut name_ret,
                );
                if name_status.is_ok() {
                    let ustr = &*(name_buf.as_ptr() as *const UNICODE_STRING);
                    if !ustr.Buffer.is_null() && ustr.Length > 0 {
                        let chars = std::slice::from_raw_parts(
                            ustr.Buffer.0,
                            (ustr.Length / 2) as usize,
                        );
                        let obj_name = String::from_utf16_lossy(chars);
                        if obj_name.ends_with("ROBLOX_singletonEvent")
                            || obj_name.ends_with("ROBLOX_singletonMutex")
                        {
                            should_close_source = true;
                        }
                    }
                }
            }

            let _ = CloseHandle(dup_handle);

            if should_close_source {
                let mut dummy = HANDLE::default();
                if DuplicateHandle(
                    src_proc,
                    HANDLE(entry.handle_value as *mut c_void),
                    current_proc,
                    &mut dummy,
                    0,
                    false,
                    DUPLICATE_CLOSE_SOURCE,
                )
                .is_ok()
                {
                    if !dummy.is_invalid() {
                        let _ = CloseHandle(dummy);
                    }
                    closed_count += 1;
                }
            }
        }

        for (_, h) in proc_handles {
            let _ = CloseHandle(h);
        }
    }

    Ok(closed_count)
}

#[cfg(not(windows))]
pub fn close_roblox_singleton_handles() -> Result<usize, String> {
    Ok(0)
}
