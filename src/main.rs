#![windows_subsystem = "windows"]

mod game_scanner;
mod mappings;
mod platform_utils;
mod server;
mod tray;
mod twitch_client;
mod ui;
mod updater;

use std::collections::HashSet;
use std::time::{Duration, Instant};
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use windows::core::w;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetMessageW, PostQuitMessage,
    RegisterClassW, SetTimer, TranslateMessage, MSG, WINDOW_EX_STYLE, WM_DESTROY,
    WM_LBUTTONDBLCLK, WM_LBUTTONUP, WM_RBUTTONUP, WM_TIMER, WNDCLASSW, WS_OVERLAPPEDWINDOW,
};

use game_scanner::GameScanner;
use mappings::MappingManager;
use platform_utils::{get_data_dir, is_autostart_enabled, is_windows_dark_theme, set_autostart};
use tray::{
    TrayIcon, TrayState, CMD_AUTOSTART, CMD_AUTO_SWITCH, CMD_MANUAL_CATEGORY, CMD_QUIT,
    CMD_REAUTH, CMD_REFRESH, CMD_SETTINGS, CMD_UPDATE, WM_TRAY_CALLBACK,
};
use twitch_client::TwitchClient;
use ui::{UiMode, UiOpenRequest, ALLOW_EXIT};
use updater::UpdateStatus;

pub struct AppState {
    pub twitch: TwitchClient,
    pub mappings: MappingManager,
    pub scanner: GameScanner,
    pub current_game: Option<String>,
    pub current_exe: Option<String>,
    pub current_pid: Option<u32>,
    pub stream_title: String,
    pub stream_category: String,
    pub current_state: TrayState,
    pub last_dark_theme: bool,
    pub prompted_processes: HashSet<String>,
    pub egui_ctx: Option<eframe::egui::Context>,
    pub pending_ui: Option<UiOpenRequest>,
    pub update_status: UpdateStatus,
    pub update_prompted: Option<String>,
}

static mut APP_STATE: Option<Arc<Mutex<AppState>>> = None;
static mut TRAY_ICON: Option<TrayIcon> = None;

const TIMER_SCAN_ID: usize = 100;
const TIMER_CHANNEL_INFO_ID: usize = 101;

fn open_ui(mode: UiMode, unknown_exe: Option<String>, unknown_title: Option<String>) {
    unsafe {
        if let Some(app) = &*(&raw const APP_STATE) {
            let ctx_opt = app.lock().ok().and_then(|s| s.egui_ctx.clone());
            if let Some(ctx) = ctx_opt {
                ui::request_open_ui(
                    app,
                    &ctx,
                    UiOpenRequest {
                        mode,
                        unknown_exe,
                        unknown_title,
                    },
                );
            }
        }
    }
}

unsafe extern "system" fn window_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_TRAY_CALLBACK => {
            let event = lparam.0 as u32;
            if event == WM_RBUTTONUP {
                if let Some(app) = &*(&raw const APP_STATE) {
                    if let Ok(state) = app.lock() {
                        let user_name = if !state.twitch.config.display_name.is_empty() {
                            state.twitch.config.display_name.clone()
                        } else {
                            "Не авторизовано".into()
                        };

                        let autostart = is_autostart_enabled();
                        let auto_switch = state.twitch.config.auto_switch_enabled;
                        let title = state.stream_title.clone();
                        let cat = state.stream_category.clone();

                        drop(state);

                        if let Some(cmd) = tray::show_tray_menu(
                            hwnd,
                            &user_name,
                            &title,
                            &cat,
                            auto_switch,
                            autostart,
                        ) {
                            handle_menu_command(cmd, hwnd);
                        }
                    }
                }
            } else if event == WM_LBUTTONUP || event == WM_LBUTTONDBLCLK {
                open_ui(UiMode::Settings, None, None);
            }
            LRESULT(0)
        }
        WM_TIMER => {
            if wparam.0 == TIMER_SCAN_ID {
                run_scanner_tick();
            } else if wparam.0 == TIMER_CHANNEL_INFO_ID {
                refresh_channel_info_async();
            }
            LRESULT(0)
        }
        WM_DESTROY => {
            PostQuitMessage(0);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

fn handle_menu_command(cmd: usize, hwnd: HWND) {
    match cmd {
        CMD_AUTO_SWITCH => unsafe {
            if let Some(app) = &*(&raw const APP_STATE) {
                if let Ok(mut state) = app.lock() {
                    state.twitch.config.auto_switch_enabled =
                        !state.twitch.config.auto_switch_enabled;
                    state.twitch.save_config();
                    update_tray_display(&state);
                    if let Some(ctx) = &state.egui_ctx {
                        ctx.request_repaint();
                    }
                }
            }
        },
        CMD_REFRESH => {
            refresh_channel_info_async();
            run_scanner_tick();
        }
        CMD_SETTINGS => {
            open_ui(UiMode::Settings, None, None);
        }
        CMD_MANUAL_CATEGORY => {
            open_ui(UiMode::Category, None, None);
        }
        CMD_UPDATE => {
            check_for_updates_async(true, true);
        }
        CMD_AUTOSTART => {
            let current = is_autostart_enabled();
            set_autostart(!current);
            unsafe {
                if let Some(app) = &*(&raw const APP_STATE) {
                    if let Ok(state) = app.lock() {
                        if let Some(ctx) = &state.egui_ctx {
                            ctx.request_repaint();
                        }
                    }
                }
            }
        }
        CMD_REAUTH => unsafe {
            if let Some(app) = &*(&raw const APP_STATE) {
                let auth_url = app.lock().ok().map(|state| state.twitch.get_oauth_url());
                if let Some(url) = auth_url {
                    let _ = webbrowser::open(&url);
                }
            }
        },
        CMD_QUIT => unsafe {
            ALLOW_EXIT.store(true, Ordering::SeqCst);

            // Remove tray icon immediately so it feels responsive
            let _ = (&mut *(&raw mut TRAY_ICON)).take();

            let mut exit_fallback: Option<(TwitchClient, String)> = None;
            let mut egui_ctx_opt: Option<eframe::egui::Context> = None;

            if let Some(app) = &*(&raw const APP_STATE) {
                if let Ok(state) = app.lock() {
                    egui_ctx_opt = state.egui_ctx.clone();
                    if state.twitch.config.exit_fallback_enabled && state.twitch.is_logged_in() {
                        exit_fallback = Some((
                            state.twitch.clone(),
                            state.twitch.config.idle_category.clone(),
                        ));
                    }
                }
            }

            if let Some((twitch, idle_cat)) = exit_fallback {
                if let Some((cat_id, _)) = twitch.get_category_by_name(&idle_cat) {
                    let _ = twitch.update_category(&cat_id);
                }
            }

            if let Some(ctx) = egui_ctx_opt {
                ctx.send_viewport_cmd(eframe::egui::ViewportCommand::Close);
                ctx.request_repaint();
            }
            let _ = DestroyWindow(hwnd);
            std::process::exit(0);
        },
        _ => {}
    }
}

fn set_update_status(app: &Arc<Mutex<AppState>>, status: UpdateStatus) {
    if let Ok(mut state) = app.lock() {
        state.update_status = status;
        if let Some(ctx) = &state.egui_ctx {
            ctx.request_repaint();
        }
    }
}

/// `manual`: user asked for the check (report "up to date" and errors).
/// `open_window`: bring the update window to the front right away.
pub fn check_for_updates_async(manual: bool, open_window: bool) {
    unsafe {
        let Some(app) = (&*(&raw const APP_STATE)).as_ref().map(Arc::clone) else {
            return;
        };

        let busy = {
            let Ok(mut state) = app.lock() else {
                return;
            };
            let busy = matches!(
                state.update_status,
                UpdateStatus::Checking | UpdateStatus::Downloading { .. } | UpdateStatus::Installing
            );
            if !busy {
                state.update_status = UpdateStatus::Checking;
            }
            busy
        };

        if open_window {
            open_ui(UiMode::Update, None, None);
        }
        if busy {
            return;
        }

        std::thread::spawn(move || {
            let result = updater::fetch_latest_release();
            let mut show_prompt = false;

            if let Ok(mut state) = app.lock() {
                state.update_status = match result {
                    Ok(Some(info)) if updater::is_newer(&info.version, updater::CURRENT_VERSION) => {
                        if !manual && state.update_prompted.as_deref() != Some(info.version.as_str()) {
                            state.update_prompted = Some(info.version.clone());
                            show_prompt = true;
                        }
                        UpdateStatus::Available(info)
                    }
                    Ok(_) => UpdateStatus::UpToDate,
                    Err(e) if manual => UpdateStatus::Error(e),
                    Err(_) => UpdateStatus::Idle,
                };
                if let Some(ctx) = &state.egui_ctx {
                    ctx.request_repaint();
                }
            }

            if show_prompt {
                open_ui(UiMode::Update, None, None);
            }
        });
    }
}

pub fn start_update_async() {
    unsafe {
        let Some(app) = (&*(&raw const APP_STATE)).as_ref().map(Arc::clone) else {
            return;
        };

        let info = {
            let Ok(mut state) = app.lock() else {
                return;
            };
            let UpdateStatus::Available(info) = state.update_status.clone() else {
                return;
            };
            state.update_status = UpdateStatus::Downloading {
                done: 0,
                total: info.size,
            };
            info
        };
        set_update_status(
            &app,
            UpdateStatus::Downloading {
                done: 0,
                total: info.size,
            },
        );

        std::thread::spawn(move || {
            let mut last_report = Instant::now();
            let app_progress = Arc::clone(&app);
            let result = updater::download_and_install(&info, &mut |done, total| {
                if last_report.elapsed() >= Duration::from_millis(100) || done == total {
                    last_report = Instant::now();
                    set_update_status(&app_progress, UpdateStatus::Downloading { done, total });
                }
            });

            match result {
                Ok(exe) => {
                    set_update_status(&app, UpdateStatus::Installing);
                    restart_after_update(exe);
                }
                Err(e) => set_update_status(&app, UpdateStatus::Error(e)),
            }
        });
    }
}

fn restart_after_update(exe: std::path::PathBuf) -> ! {
    ALLOW_EXIT.store(true, Ordering::SeqCst);
    unsafe {
        let _ = (&mut *(&raw mut TRAY_ICON)).take();
    }
    let _ = std::process::Command::new(&exe).arg("--updated").spawn();
    std::process::exit(0);
}

fn refresh_channel_info_async() {
    unsafe {
        let Some(app) = (&*(&raw const APP_STATE)).as_ref().map(Arc::clone) else {
            return;
        };
        std::thread::spawn(move || {
            let twitch_opt = app.lock().ok().and_then(|s| {
                if s.twitch.is_logged_in() {
                    Some(s.twitch.clone())
                } else {
                    None
                }
            });
            if let Some(twitch) = twitch_opt {
                if let Ok((title, category)) = twitch.get_channel_info() {
                    if let Ok(mut state) = app.lock() {
                        state.stream_title = title;
                        state.stream_category = category;
                        update_tray_display(&state);
                        if let Some(ctx) = &state.egui_ctx {
                            ctx.request_repaint();
                        }
                    }
                }
            }
        });
    }
}

fn switch_twitch_category_async(game_name: String) {
    unsafe {
        let Some(app) = (&*(&raw const APP_STATE)).as_ref().map(Arc::clone) else {
            return;
        };
        std::thread::spawn(move || {
            let twitch_opt = app.lock().ok().and_then(|s| {
                if s.twitch.is_logged_in() {
                    Some(s.twitch.clone())
                } else {
                    None
                }
            });
            if let Some(twitch) = twitch_opt {
                if let Some((cat_id, resolved_name)) = twitch.get_category_by_name(&game_name) {
                    if twitch.update_category(&cat_id).is_ok() {
                        if let Ok(mut state) = app.lock() {
                            state.stream_category = resolved_name;
                            update_tray_display(&state);
                            if let Some(ctx) = &state.egui_ctx {
                                ctx.request_repaint();
                            }
                        }
                    }
                }
            }
        });
    }
}

fn reset_to_idle_if_needed(state: &mut AppState) {
    if state.current_state != TrayState::Idle {
        state.current_state = TrayState::Idle;
        state.current_game = None;
        state.current_exe = None;
        state.current_pid = None;
        update_tray_display(state);

        if state.twitch.config.idle_fallback_enabled {
            switch_twitch_category_async(state.twitch.config.idle_category.clone());
        }
    }
}

fn run_scanner_tick() {
    unsafe {
        let mut pending_unknown: Option<(String, String)> = None;
        let mut pending_switch: Option<String> = None;

        if let Some(app) = &*(&raw const APP_STATE) {
            if let Ok(mut state) = app.lock() {
                let is_dark = is_windows_dark_theme();
                if is_dark != state.last_dark_theme {
                    state.last_dark_theme = is_dark;
                    if state.current_state == TrayState::Idle {
                        update_tray_display(&state);
                    }
                }

                if let Some(scanned) = state.scanner.scan_active_window() {
                    let exe = scanned.exe_name.clone();

                    if state.mappings.is_ignored_process(&exe, &scanned.exe_path) {
                        if let Some(pid) = state.current_pid {
                            if !state.scanner.is_process_alive(pid) {
                                reset_to_idle_if_needed(&mut state);
                            }
                        } else if state.current_state == TrayState::Uncertain {
                            reset_to_idle_if_needed(&mut state);
                        }
                        return;
                    }

                    if let Some(game_name) = state.mappings.get_game_name(&exe) {
                        state.current_pid = Some(scanned.pid);
                        if state.current_game.as_deref() != Some(&game_name) {
                            state.current_game = Some(game_name.clone());
                            state.current_exe = Some(exe);
                            state.current_state = TrayState::Active;
                            update_tray_display(&state);

                            if state.twitch.config.auto_switch_enabled {
                                pending_switch = Some(game_name);
                            }
                        }
                    } else if state.current_state != TrayState::Uncertain
                        || state.current_exe.as_deref() != Some(&exe)
                    {
                        state.current_state = TrayState::Uncertain;
                        state.current_exe = Some(exe.clone());
                        state.current_pid = Some(scanned.pid);
                        update_tray_display(&state);

                        if !scanned.window_title.is_empty()
                            && !state.prompted_processes.contains(&exe)
                        {
                            state.prompted_processes.insert(exe.clone());
                            pending_unknown = Some((exe, scanned.window_title));
                        }
                    }
                } else if let Some(pid) = state.current_pid {
                    if !state.scanner.is_process_alive(pid) {
                        reset_to_idle_if_needed(&mut state);
                    }
                } else {
                    reset_to_idle_if_needed(&mut state);
                }
            }
        }

        if let Some(game_name) = pending_switch {
            switch_twitch_category_async(game_name);
        }
        if let Some((exe, title)) = pending_unknown {
            open_ui(UiMode::Unknown, Some(exe), Some(title));
        }
    }
}

pub fn update_tray_display(state: &AppState) {
    unsafe {
        if let Some(tray) = &mut *(&raw mut TRAY_ICON) {
            let status_line = match state.current_state {
                TrayState::Active => {
                    format!(
                        "Активна гра: {}",
                        state.current_game.as_deref().unwrap_or("—")
                    )
                }
                TrayState::Uncertain => format!(
                    "Новий процес: {}",
                    state.current_exe.as_deref().unwrap_or("—")
                ),
                TrayState::Idle => "Очікування гри".to_string(),
            };

            let auto_str = if state.twitch.config.auto_switch_enabled {
                "авто-зміна"
            } else {
                "ручний режим"
            };

            let tooltip = format!(
                "Стрім: {}\nКатегорія: {}\n{} • {}",
                state.stream_title, state.stream_category, status_line, auto_str
            );

            tray.update(state.current_state, &tooltip);
        }
    }
}

pub fn start_tray_thread(state: Arc<Mutex<AppState>>, egui_ctx: eframe::egui::Context) {
    if let Ok(mut guard) = state.lock() {
        guard.egui_ctx = Some(egui_ctx);
    }

    std::thread::spawn(move || unsafe {
        APP_STATE = Some(Arc::clone(&state));

        let hinstance = GetModuleHandleW(None).unwrap();
        let class_name = w!("CezheGameHiddenClass");

        let wc = WNDCLASSW {
            lpfnWndProc: Some(window_proc),
            hInstance: hinstance.into(),
            lpszClassName: class_name,
            ..Default::default()
        };

        RegisterClassW(&wc);

        let hwnd = CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            class_name,
            w!("CezheGameHiddenWindow"),
            WS_OVERLAPPEDWINDOW,
            0,
            0,
            0,
            0,
            HWND(std::ptr::null_mut()),
            None,
            hinstance,
            None,
        )
        .unwrap();

        TRAY_ICON = Some(TrayIcon::new(hwnd));

        SetTimer(hwnd, TIMER_SCAN_ID, 2500, None);
        SetTimer(hwnd, TIMER_CHANNEL_INFO_ID, 60000, None);

        // Fetch channel info asynchronously so startup is instant
        refresh_channel_info_async();

        // Background auto-update checks: 10s after start, then every 30 minutes
        std::thread::spawn(|| {
            std::thread::sleep(Duration::from_secs(10));
            loop {
                let enabled = (&*(&raw const APP_STATE))
                    .as_ref()
                    .and_then(|app| app.lock().ok().map(|s| s.twitch.config.auto_update))
                    .unwrap_or(true);
                if enabled {
                    check_for_updates_async(false, false);
                }
                std::thread::sleep(Duration::from_secs(30 * 60));
            }
        });

        // Prompt OAuth if not logged in on first start
        let auth_url = {
            let guard = state.lock().unwrap();
            if !guard.twitch.is_logged_in() {
                Some(guard.twitch.get_oauth_url())
            } else {
                None
            }
        };
        if let Some(url) = auth_url {
            let _ = webbrowser::open(&url);
        }

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, HWND(std::ptr::null_mut()), 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    });
}

fn main() {
    // After a self-update the previous instance needs a moment to release the tray icon and port.
    if std::env::args().any(|a| a == "--updated") {
        std::thread::sleep(Duration::from_millis(1500));
    }
    updater::cleanup_old_files();

    let data_dir = get_data_dir();
    let mappings = MappingManager::new(data_dir.clone());
    let twitch = TwitchClient::new(data_dir);
    let scanner = GameScanner::new();

    let state = Arc::new(Mutex::new(AppState {
        twitch,
        mappings,
        scanner,
        current_game: None,
        current_exe: None,
        current_pid: None,
        stream_title: "Завантаження...".to_string(),
        stream_category: "Завантаження...".to_string(),
        current_state: TrayState::Idle,
        last_dark_theme: is_windows_dark_theme(),
        prompted_processes: HashSet::new(),
        egui_ctx: None,
        pending_ui: None,
        update_status: UpdateStatus::Idle,
        update_prompted: None,
    }));

    // Start background HTTP server for OAuth callbacks
    server::start_background_server(Arc::clone(&state), 17543);

    // Run pre-warmed resident native UI loop (starts hidden, opens in < 5ms near taskbar)
    ui::run_resident_ui(state);
}
