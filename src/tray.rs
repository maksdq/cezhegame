use std::ffi::c_void;
use windows::Win32::Foundation::{HWND, LPARAM, POINT, TRUE, WPARAM};
use windows::Win32::Graphics::Gdi::{
    CreateBitmap, CreateDIBSection, DeleteObject, GetDC, ReleaseDC, BITMAPINFO, BITMAPINFOHEADER,
    BI_RGB, DIB_RGB_COLORS,
};
use windows::Win32::UI::Shell::{
    Shell_NotifyIconW, NIM_ADD, NIM_DELETE, NIM_MODIFY, NIF_ICON, NIF_MESSAGE, NIF_TIP,
    NOTIFYICONDATAW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreateIconIndirect, CreatePopupMenu, DestroyIcon, DestroyMenu,
    GetCursorPos, PostMessageW, SetForegroundWindow, TrackPopupMenuEx, HICON,
    ICONINFO, MF_CHECKED, MF_DISABLED, MF_GRAYED, MF_SEPARATOR, MF_STRING, MF_UNCHECKED,
    TPM_RETURNCMD, TPM_RIGHTBUTTON, WM_APP, WM_NULL,
};

const ICON_WHITE_PNG: &[u8] = include_bytes!("../assets/white.png");
const ICON_BLACK_PNG: &[u8] = include_bytes!("../assets/black.png");
const ICON_GREEN_PNG: &[u8] = include_bytes!("../assets/green.png");
const ICON_YELLOW_PNG: &[u8] = include_bytes!("../assets/yellow.png");

pub const WM_TRAY_CALLBACK: u32 = WM_APP + 1;

// Menu Command IDs
pub const CMD_USER_INFO: usize = 1001;
pub const CMD_STREAM_TITLE: usize = 1002;
pub const CMD_STREAM_GAME: usize = 1003;
pub const CMD_AUTO_SWITCH: usize = 1004;
pub const CMD_REFRESH: usize = 1005;
pub const CMD_MANUAL_CATEGORY: usize = 1006;
pub const CMD_SETTINGS: usize = 1007;
pub const CMD_AUTOSTART: usize = 1008;
pub const CMD_REAUTH: usize = 1009;
pub const CMD_QUIT: usize = 1010;
pub const CMD_UPDATE: usize = 1011;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayState {
    Idle,      // White / Gray dot (no active game)
    Active,    // Emerald green dot (syncing active game)
    Uncertain, // Amber dot (new unrecognized game)
}

pub struct TrayIcon {
    nid: NOTIFYICONDATAW,
    current_icon: HICON,
}

impl TrayIcon {
    pub fn new(hwnd: HWND) -> Self {
        let mut nid = NOTIFYICONDATAW::default();
        nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
        nid.hWnd = hwnd;
        nid.uID = 1;
        nid.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
        nid.uCallbackMessage = WM_TRAY_CALLBACK;

        let icon = create_status_icon(TrayState::Idle);
        nid.hIcon = icon;

        let tip = "CezheGame — Очікування гри";
        let tip_u16: Vec<u16> = tip.encode_utf16().chain(std::iter::once(0)).collect();
        let len = tip_u16.len().min(nid.szTip.len());
        nid.szTip[..len].copy_from_slice(&tip_u16[..len]);

        unsafe {
            let _ = Shell_NotifyIconW(NIM_ADD, &nid);
        }

        Self {
            nid,
            current_icon: icon,
        }
    }

    pub fn update(&mut self, state: TrayState, tooltip: &str) {
        unsafe {
            if !self.current_icon.0.is_null() {
                let _ = DestroyIcon(self.current_icon);
            }
            let new_icon = create_status_icon(state);
            self.current_icon = new_icon;
            self.nid.hIcon = new_icon;

            let tip_u16: Vec<u16> = tooltip.encode_utf16().chain(std::iter::once(0)).collect();
            let len = tip_u16.len().min(self.nid.szTip.len());
            self.nid.szTip.fill(0);
            self.nid.szTip[..len].copy_from_slice(&tip_u16[..len]);

            let _ = Shell_NotifyIconW(NIM_MODIFY, &self.nid);
        }
    }
}

pub fn show_tray_menu(
    hwnd: HWND,
    user_name: &str,
    stream_title: &str,
    stream_category: &str,
    auto_switch: bool,
    autostart: bool,
) -> Option<usize> {
    unsafe {
        let hmenu = CreatePopupMenu().ok()?;

        let to_u16 = |s: &str| -> Vec<u16> { s.encode_utf16().chain(std::iter::once(0)).collect() };

        let u_user = to_u16(&format!("Акаунт: {}", user_name));
        let u_title = to_u16(&format!("Стрім: {}", stream_title));
        let u_game = to_u16(&format!("Категорія: {}", stream_category));
        let u_auto = to_u16("Автоматична зміна категорії");
        let u_ref = to_u16("Оновити зараз");
        let u_cat = to_u16("Змінити категорію...");
        let u_set = to_u16("Налаштування...");
        let u_upd = to_u16("Перевірити оновлення...");
        let u_start = to_u16("Запускати разом з Windows");
        let u_auth = to_u16("Перепідключити Twitch...");
        let u_quit = to_u16("Вийти");

        let _ = AppendMenuW(hmenu, MF_STRING | MF_DISABLED | MF_GRAYED, CMD_USER_INFO, windows::core::PCWSTR(u_user.as_ptr()));
        let _ = AppendMenuW(hmenu, MF_STRING | MF_DISABLED | MF_GRAYED, CMD_STREAM_TITLE, windows::core::PCWSTR(u_title.as_ptr()));
        let _ = AppendMenuW(hmenu, MF_STRING | MF_DISABLED | MF_GRAYED, CMD_STREAM_GAME, windows::core::PCWSTR(u_game.as_ptr()));
        let _ = AppendMenuW(hmenu, MF_SEPARATOR, 0, None);

        let auto_flags = if auto_switch { MF_CHECKED } else { MF_UNCHECKED };
        let _ = AppendMenuW(hmenu, MF_STRING | auto_flags, CMD_AUTO_SWITCH, windows::core::PCWSTR(u_auto.as_ptr()));
        let _ = AppendMenuW(hmenu, MF_STRING, CMD_REFRESH, windows::core::PCWSTR(u_ref.as_ptr()));
        let _ = AppendMenuW(hmenu, MF_STRING, CMD_MANUAL_CATEGORY, windows::core::PCWSTR(u_cat.as_ptr()));
        let _ = AppendMenuW(hmenu, MF_STRING, CMD_SETTINGS, windows::core::PCWSTR(u_set.as_ptr()));
        let _ = AppendMenuW(hmenu, MF_STRING, CMD_UPDATE, windows::core::PCWSTR(u_upd.as_ptr()));
        let _ = AppendMenuW(hmenu, MF_SEPARATOR, 0, None);

        let start_flags = if autostart { MF_CHECKED } else { MF_UNCHECKED };
        let _ = AppendMenuW(hmenu, MF_STRING | start_flags, CMD_AUTOSTART, windows::core::PCWSTR(u_start.as_ptr()));
        let _ = AppendMenuW(hmenu, MF_STRING, CMD_REAUTH, windows::core::PCWSTR(u_auth.as_ptr()));
        let _ = AppendMenuW(hmenu, MF_STRING, CMD_QUIT, windows::core::PCWSTR(u_quit.as_ptr()));

        let mut pt = POINT::default();
        let _ = GetCursorPos(&mut pt);
        let _ = SetForegroundWindow(hwnd);

        let cmd = TrackPopupMenuEx(
            hmenu,
            (TPM_RIGHTBUTTON | TPM_RETURNCMD).0,
            pt.x,
            pt.y,
            hwnd,
            None,
        );

        let _ = PostMessageW(hwnd, WM_NULL, WPARAM(0), LPARAM(0));
        let _ = DestroyMenu(hmenu);

        if cmd.0 != 0 {
            Some(cmd.0 as usize)
        } else {
            None
        }
    }
}

impl Drop for TrayIcon {
    fn drop(&mut self) {
        unsafe {
            let _ = Shell_NotifyIconW(NIM_DELETE, &self.nid);
            if !self.current_icon.0.is_null() {
                let _ = DestroyIcon(self.current_icon);
            }
        }
    }
}

/// Loads the original CezheGame custom tray icons (white.png, black.png, green.png, yellow.png)
/// with full 32-bit BGRA alpha transparency.
fn create_status_icon(state: TrayState) -> HICON {
    let png_bytes = match state {
        TrayState::Active => ICON_GREEN_PNG,
        TrayState::Uncertain => ICON_YELLOW_PNG,
        TrayState::Idle => {
            if crate::platform_utils::is_windows_dark_theme() {
                ICON_WHITE_PNG
            } else {
                ICON_BLACK_PNG
            }
        }
    };

    let Ok(decoded) = image::load_from_memory(png_bytes) else {
        return HICON(std::ptr::null_mut());
    };
    let rgba = decoded.into_rgba8();
    let (width, height) = rgba.dimensions();

    unsafe {
        let mut bmi = BITMAPINFO::default();
        bmi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
        bmi.bmiHeader.biWidth = width as i32;
        bmi.bmiHeader.biHeight = -(height as i32); // top-down
        bmi.bmiHeader.biPlanes = 1;
        bmi.bmiHeader.biBitCount = 32;
        bmi.bmiHeader.biCompression = BI_RGB.0;

        let mut bits_ptr: *mut c_void = std::ptr::null_mut();
        let screen_dc = GetDC(HWND(std::ptr::null_mut()));
        let dib_res = CreateDIBSection(screen_dc, &bmi, DIB_RGB_COLORS, &mut bits_ptr, None, 0);
        let _ = ReleaseDC(HWND(std::ptr::null_mut()), screen_dc);

        let Ok(color_bmp) = dib_res else {
            return HICON(std::ptr::null_mut());
        };

        if !bits_ptr.is_null() {
            let raw = rgba.into_raw();
            let dst = std::slice::from_raw_parts_mut(bits_ptr as *mut u8, raw.len());
            for (src_px, dst_px) in raw.chunks_exact(4).zip(dst.chunks_exact_mut(4)) {
                dst_px[0] = src_px[2]; // B
                dst_px[1] = src_px[1]; // G
                dst_px[2] = src_px[0]; // R
                dst_px[3] = src_px[3]; // A
            }
        }

        let mask_bmp = CreateBitmap(width as i32, height as i32, 1, 1, None);

        let icon_info = ICONINFO {
            fIcon: TRUE,
            xHotspot: 0,
            yHotspot: 0,
            hbmMask: mask_bmp,
            hbmColor: color_bmp,
        };

        let hicon = CreateIconIndirect(&icon_info).unwrap_or(HICON(std::ptr::null_mut()));

        let _ = DeleteObject(color_bmp);
        let _ = DeleteObject(mask_bmp);

        hicon
    }
}
