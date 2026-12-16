use std::path::Path;
use windows::core::PWSTR;
use windows::Win32::Foundation::{CloseHandle, HWND};
use windows::Win32::System::Threading::{
    GetExitCodeProcess, OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32,
    PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetForegroundWindow, GetWindowTextW, GetWindowThreadProcessId, IsWindowVisible,
};

#[derive(Debug, Clone)]
pub struct ScannedWindow {
    pub exe_name: String,
    pub exe_path: String,
    pub window_title: String,
    pub pid: u32,
}

pub struct GameScanner;

impl GameScanner {
    pub fn new() -> Self {
        Self
    }

    pub fn scan_active_window(&self) -> Option<ScannedWindow> {
        unsafe {
            let hwnd: HWND = GetForegroundWindow();
            if hwnd.0.is_null() || !IsWindowVisible(hwnd).as_bool() {
                return None;
            }

            let mut pid: u32 = 0;
            GetWindowThreadProcessId(hwnd, Some(&mut pid));
            if pid <= 4 || pid == std::process::id() {
                return None;
            }

            // Get window title
            let mut title_buf = [0u16; 512];
            let title_len = GetWindowTextW(hwnd, &mut title_buf);
            let window_title = if title_len > 0 {
                String::from_utf16_lossy(&title_buf[..title_len as usize]).trim().to_string()
            } else {
                String::new()
            };

            // Open process
            let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
            let mut path_buf = [0u16; 1024];
            let mut size = path_buf.len() as u32;

            let query_res = QueryFullProcessImageNameW(
                process,
                PROCESS_NAME_WIN32,
                PWSTR(path_buf.as_mut_ptr()),
                &mut size,
            );
            let _ = CloseHandle(process);

            if query_res.is_err() || size == 0 {
                return None;
            }

            let full_path = String::from_utf16_lossy(&path_buf[..size as usize]);
            let exe_name = Path::new(&full_path)
                .file_name()
                .and_then(|f| f.to_str())
                .unwrap_or("")
                .to_lowercase();

            if exe_name.is_empty() {
                return None;
            }

            Some(ScannedWindow {
                exe_name,
                exe_path: full_path,
                window_title,
                pid,
            })
        }
    }

    pub fn is_process_alive(&self, pid: u32) -> bool {
        if pid <= 4 {
            return false;
        }
        unsafe {
            if let Ok(process) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) {
                let mut exit_code: u32 = 0;
                let ok = GetExitCodeProcess(process, &mut exit_code).is_ok();
                let _ = CloseHandle(process);
                ok && exit_code == 259 // STILL_ACTIVE
            } else {
                false
            }
        }
    }
}
