use crate::window_manager;
use serde::Serialize;
use std::collections::{HashMap, HashSet};
use std::ffi::c_void;
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex};
use std::thread;
use windows::core::{s, w};
use windows::Win32::Foundation::{
    CloseHandle, DuplicateHandle, GetLastError, DUPLICATE_CLOSE_SOURCE, DUPLICATE_SAME_ACCESS,
    ERROR_ALREADY_EXISTS, HANDLE, NTSTATUS, STATUS_INFO_LENGTH_MISMATCH, UNICODE_STRING,
};
use windows::Win32::System::LibraryLoader::{GetModuleHandleA, GetProcAddress};
use windows::Win32::System::Threading::{
    CreateEventW, CreateMutexW, GetCurrentProcess, OpenProcess, PROCESS_DUP_HANDLE,
};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MultiRobloxStatus {
    pub enabled: bool,
    pub mutex_held: bool,
    pub event_held: bool,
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
            message: "Multi-Roblox is disabled".to_string(),
        }));

        thread::spawn(move || {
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
                            "Active — holding ROBLOX_singletonEvent & ROBLOX_singletonMutex"
                                .to_string()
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
        close_roblox_singleton_handles()
    }
}

/// Safely decodes a `UNICODE_STRING` residing at the start of an aligned `Vec<u64>` buffer
/// returned by `NtQueryObject`, checking returned byte length, alignment, and pointer bounds.
unsafe fn read_unicode_string_in_buf(buf: &[u64], ret_len: u32) -> Option<String> {
    let total_bytes = buf.len().checked_mul(std::mem::size_of::<u64>())?;
    let valid_bytes = (ret_len as usize).min(total_bytes);
    if valid_bytes < std::mem::size_of::<UNICODE_STRING>() {
        return None;
    }

    let ustr = &*(buf.as_ptr() as *const UNICODE_STRING);
    if ustr.Buffer.0.is_null() || ustr.Length == 0 || (ustr.Length % 2) != 0 {
        return None;
    }

    let str_ptr = ustr.Buffer.0 as usize;
    if (str_ptr % std::mem::align_of::<u16>()) != 0 {
        return None;
    }

    let buf_start = buf.as_ptr() as usize;
    let buf_end = buf_start.checked_add(total_bytes)?;
    let str_bytes = ustr.Length as usize;
    let str_end = str_ptr.checked_add(str_bytes)?;
    if str_ptr < buf_start || str_end > buf_end {
        return None;
    }

    let chars = std::slice::from_raw_parts(ustr.Buffer.0, str_bytes / 2);
    Some(String::from_utf16_lossy(chars))
}

/// Scans all running `RobloxPlayerBeta.exe` processes and closes any open kernel handles
/// pointing to `ROBLOX_singletonEvent` or `ROBLOX_singletonMutex` so additional instances
/// can launch even if Roblox was started before XernityMultiple.
pub fn close_roblox_singleton_handles() -> Result<usize, String> {
    const SYSTEM_EXTENDED_HANDLE_INFORMATION: u32 = 64;
    const OBJECT_NAME_INFORMATION: u32 = 1;
    const OBJECT_TYPE_INFORMATION: u32 = 2;
    const MAX_HANDLE_BUF_BYTES: usize = 128 * 1024 * 1024;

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
    struct SystemHandleInformationExHeader {
        number_of_handles: usize,
        reserved: usize,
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
    let roblox_pids: HashSet<usize> = window_manager::list_roblox_pids()
        .into_iter()
        .map(|p| p as usize)
        .collect();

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

    // 3. Query all system handles into an 8-byte aligned Vec<u64> buffer
    let mut buf_bytes: usize = 1024 * 1024;
    let mut buffer: Vec<u64> = vec![0u64; buf_bytes / 8];
    let final_ret_len: usize;
    loop {
        let mut ret_len: u32 = 0;
        let query_len = u32::try_from(buffer.len() * 8)
            .map_err(|_| "System handle buffer exceeds u32::MAX".to_string())?;
        let status = unsafe {
            nt_query_sys_info(
                SYSTEM_EXTENDED_HANDLE_INFORMATION,
                buffer.as_mut_ptr() as *mut c_void,
                query_len,
                &mut ret_len,
            )
        };
        if status == STATUS_INFO_LENGTH_MISMATCH {
            let next_bytes = (ret_len as usize)
                .max(buf_bytes)
                .checked_add(512 * 1024)
                .ok_or_else(|| "System handle buffer size overflow".to_string())?;
            if next_bytes > MAX_HANDLE_BUF_BYTES {
                return Err("System handle table too large".to_string());
            }
            buf_bytes = next_bytes;
            let words = (buf_bytes + 7) / 8;
            buffer.resize(words, 0);
            continue;
        }
        if status.is_err() {
            return Err(format!("NtQuerySystemInformation failed: 0x{:08X}", status.0));
        }
        final_ret_len = ret_len as usize;
        break;
    }

    let mut closed_count = 0usize;

    unsafe {
        let total_buf_bytes = buffer.len() * std::mem::size_of::<u64>();
        let usable_bytes = if final_ret_len == 0 {
            total_buf_bytes
        } else {
            final_ret_len.min(total_buf_bytes)
        };
        let header_size = std::mem::size_of::<SystemHandleInformationExHeader>();
        if usable_bytes < header_size {
            return Ok(0);
        }

        let header = &*(buffer.as_ptr() as *const SystemHandleInformationExHeader);
        let entry_size = std::mem::size_of::<SystemHandleTableEntryInfoEx>();
        let max_entries = (usable_bytes - header_size) / entry_size;
        let entry_count = header.number_of_handles.min(max_entries);

        let entries_ptr =
            (buffer.as_ptr() as *const u8).add(header_size) as *const SystemHandleTableEntryInfoEx;
        let entries = std::slice::from_raw_parts(entries_ptr, entry_count);
        let current_proc = GetCurrentProcess();

        // Open handles to target Roblox processes once per PID
        let mut proc_handles: HashMap<usize, HANDLE> = HashMap::new();
        for &pid in &roblox_pids {
            if let Ok(h) = OpenProcess(PROCESS_DUP_HANDLE, false, pid as u32) {
                proc_handles.insert(pid, h);
            }
        }

        // 8-byte aligned buffers for NtQueryObject (UNICODE_STRING requires 8-byte alignment on x64)
        let mut type_buf: Vec<u64> = vec![0u64; 1024 / 8];
        let mut name_buf: Vec<u64> = vec![0u64; 4096 / 8];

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
                (type_buf.len() * std::mem::size_of::<u64>()) as u32,
                &mut ret_len,
            );

            let mut is_event_or_mutant = false;
            if type_status.is_ok() {
                if let Some(type_name) = read_unicode_string_in_buf(&type_buf, ret_len) {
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
                    (name_buf.len() * std::mem::size_of::<u64>()) as u32,
                    &mut name_ret,
                );
                if name_status.is_ok() {
                    if let Some(obj_name) = read_unicode_string_in_buf(&name_buf, name_ret) {
                        if obj_name.ends_with("ROBLOX_singletonEvent")
                            || obj_name.ends_with("ROBLOX_singletonMutex")
                        {
                            should_close_source = true;
                        }
                    }
                }
            }

            // Keep dup_handle open across DUPLICATE_CLOSE_SOURCE to avoid handle/object reuse race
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

            let _ = CloseHandle(dup_handle);
        }

        for (_, h) in proc_handles {
            let _ = CloseHandle(h);
        }
    }

    Ok(closed_count)
}
