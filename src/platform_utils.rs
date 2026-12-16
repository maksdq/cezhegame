use std::path::PathBuf;
use windows::core::w;
use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::System::Registry::{
    RegCloseKey, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW, HKEY,
    HKEY_CURRENT_USER, KEY_READ, KEY_SET_VALUE, REG_DWORD, REG_SZ,
};

pub fn get_data_dir() -> PathBuf {
    if let Ok(appdata) = std::env::var("APPDATA") {
        PathBuf::from(appdata).join("cezhegame")
    } else if let Ok(home) = std::env::var("USERPROFILE") {
        PathBuf::from(home).join(".cezhegame")
    } else {
        PathBuf::from(".cezhegame")
    }
}

pub fn is_autostart_enabled() -> bool {
    unsafe {
        let mut hkey: HKEY = HKEY::default();
        let subkey = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
        let status = RegOpenKeyExW(HKEY_CURRENT_USER, subkey, 0, KEY_READ, &mut hkey);
        if status != ERROR_SUCCESS {
            return false;
        }

        let val_name = w!("CezheGame");
        let mut data_type = REG_SZ;
        let mut buf_size: u32 = 0;

        let query = RegQueryValueExW(
            hkey,
            val_name,
            None,
            Some(&mut data_type),
            None,
            Some(&mut buf_size),
        );
        let _ = RegCloseKey(hkey);

        query == ERROR_SUCCESS && buf_size > 0
    }
}

pub fn set_autostart(enable: bool) {
    unsafe {
        let mut hkey: HKEY = HKEY::default();
        let subkey = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
        let status = RegOpenKeyExW(HKEY_CURRENT_USER, subkey, 0, KEY_SET_VALUE, &mut hkey);
        if status != ERROR_SUCCESS {
            return;
        }

        let val_name = w!("CezheGame");

        if enable {
            if let Ok(exe_path) = std::env::current_exe() {
                let cmd = format!("\"{}\"", exe_path.display());
                let cmd_u16: Vec<u16> = cmd.encode_utf16().chain(std::iter::once(0)).collect();
                let bytes = std::slice::from_raw_parts(
                    cmd_u16.as_ptr() as *const u8,
                    cmd_u16.len() * 2,
                );
                let _ = RegSetValueExW(hkey, val_name, 0, REG_SZ, Some(bytes));
            }
        } else {
            let _ = RegDeleteValueW(hkey, val_name);
        }

        let _ = RegCloseKey(hkey);
    }
}

pub fn is_windows_dark_theme() -> bool {
    unsafe {
        let mut hkey: HKEY = HKEY::default();
        let subkey = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize");
        if RegOpenKeyExW(HKEY_CURRENT_USER, subkey, 0, KEY_READ, &mut hkey) != ERROR_SUCCESS {
            return true;
        }

        let mut val: u32 = 0;
        let mut val_size: u32 = std::mem::size_of::<u32>() as u32;
        let mut data_type = REG_DWORD;

        // Check SystemUsesLightTheme first (controls Windows taskbar/tray), fallback to AppsUseLightTheme
        let mut status = RegQueryValueExW(
            hkey,
            w!("SystemUsesLightTheme"),
            None,
            Some(&mut data_type),
            Some(&mut val as *mut u32 as *mut u8),
            Some(&mut val_size),
        );
        if status != ERROR_SUCCESS {
            val_size = std::mem::size_of::<u32>() as u32;
            status = RegQueryValueExW(
                hkey,
                w!("AppsUseLightTheme"),
                None,
                Some(&mut data_type),
                Some(&mut val as *mut u32 as *mut u8),
                Some(&mut val_size),
            );
        }

        let _ = RegCloseKey(hkey);
        if status == ERROR_SUCCESS {
            val == 0
        } else {
            true
        }
    }
}
