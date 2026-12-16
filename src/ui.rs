use eframe::egui::{
    self, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, IconData, Margin, RichText,
    Stroke, Vec2, WindowLevel,
};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use std::sync::{Arc, Mutex};
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_USE_IMMERSIVE_DARK_MODE};
use windows::Win32::System::Threading::{GetCurrentProcess, SetProcessWorkingSetSize};
use windows::Win32::UI::WindowsAndMessaging::{
    GetWindowRect, IsIconic, SetForegroundWindow, SetWindowPos, ShowWindow, SystemParametersInfoW,
    HWND_NOTOPMOST, HWND_TOPMOST, SPI_GETWORKAREA, SWP_NOSIZE, SWP_SHOWWINDOW, SW_HIDE, SW_RESTORE,
    SW_SHOW, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS,
};

use crate::platform_utils::{is_autostart_enabled, set_autostart};
use crate::twitch_client::CategoryItem;
use crate::AppState;

const APP_ICON_PNG: &[u8] = include_bytes!("../assets/icon.png");
pub static ALLOW_EXIT: AtomicBool = AtomicBool::new(false);
static UI_HWND: AtomicIsize = AtomicIsize::new(0);

// Graphite Dark Ramp (Unslop)
const BG_COLOR: Color32 = Color32::from_rgb(20, 20, 21);         // #141415
const CARD_BG: Color32 = Color32::from_rgb(25, 25, 27);          // #19191b
const INPUT_BG: Color32 = Color32::from_rgb(35, 35, 37);         // #232325
const BORDER_COLOR: Color32 = Color32::from_rgb(46, 46, 50);     // #2e2e32
const BORDER_FOCUS: Color32 = Color32::from_rgb(72, 72, 80);     // #484850
const TEXT_PRIMARY: Color32 = Color32::from_rgb(237, 237, 237);  // #ededed
const TEXT_SECONDARY: Color32 = Color32::from_rgb(161, 161, 166);// #a1a1a6
const TEXT_MUTED: Color32 = Color32::from_rgb(133, 133, 139);    // #85858b

const BTN_PRIMARY_BG: Color32 = Color32::from_rgb(237, 237, 237);
const BTN_PRIMARY_FG: Color32 = Color32::from_rgb(20, 20, 21);
const ACCENT_PURPLE: Color32 = Color32::from_rgb(145, 70, 255);  // #9146ff
const STATUS_SUCCESS: Color32 = Color32::from_rgb(76, 195, 138); // #4cc38a
const STATUS_DANGER: Color32 = Color32::from_rgb(229, 72, 77);   // #e5484d

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UiMode {
    Settings,
    Category,
    Unknown,
    Update,
}

#[derive(Debug, Clone)]
pub struct UiOpenRequest {
    pub mode: UiMode,
    pub unknown_exe: Option<String>,
    pub unknown_title: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SettingsTab {
    Mappings,
    Ignored,
    General,
    Category,
}

#[derive(Default)]
struct SearchState {
    results: Vec<CategoryItem>,
    searching: bool,
}

pub fn mode_specs(mode: UiMode) -> (&'static str, [f32; 2], bool) {
    match mode {
        UiMode::Settings => ("CezheGame — Налаштування", [620.0, 540.0], false),
        UiMode::Category => ("CezheGame — Зміна категорії", [420.0, 380.0], false),
        UiMode::Unknown => ("CezheGame — Новий процес", [420.0, 350.0], true),
        UiMode::Update => ("CezheGame — Оновлення", [440.0, 340.0], false),
    }
}

fn get_work_area() -> Option<RECT> {
    unsafe {
        let mut rect = RECT::default();
        let ok = SystemParametersInfoW(
            SPI_GETWORKAREA,
            0,
            Some(&mut rect as *mut RECT as *mut c_void),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        );
        if ok.is_ok() && rect.right > rect.left && rect.bottom > rect.top {
            Some(rect)
        } else {
            None
        }
    }
}

fn snap_hwnd_above_taskbar(hwnd: HWND, always_on_top: bool) {
    if hwnd.0.is_null() {
        return;
    }
    unsafe {
        let Some(work) = get_work_area() else {
            return;
        };
        let mut win_rect = RECT::default();
        if GetWindowRect(hwnd, &mut win_rect).is_ok() {
            let win_w = win_rect.right - win_rect.left;
            let win_h = win_rect.bottom - win_rect.top;
            let margin = 10;
            let x = (work.right - win_w - margin).max(work.left + margin);
            let y = (work.bottom - win_h - margin).max(work.top + margin);
            let z_order = if always_on_top {
                HWND_TOPMOST
            } else {
                HWND_NOTOPMOST
            };
            let _ = SetWindowPos(
                hwnd,
                z_order,
                x,
                y,
                0,
                0,
                SWP_NOSIZE | SWP_SHOWWINDOW,
            );
            if IsIconic(hwnd).as_bool() {
                let _ = ShowWindow(hwnd, SW_RESTORE);
            } else {
                let _ = ShowWindow(hwnd, SW_SHOW);
            }
            let _ = SetForegroundWindow(hwnd);
        }
    }
}

fn apply_dark_titlebar_to_hwnd(hwnd: HWND) {
    if hwnd.0.is_null() {
        return;
    }
    unsafe {
        let val: i32 = 1;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            &val as *const i32 as *const c_void,
            std::mem::size_of::<i32>() as u32,
        );
    }
}

fn extract_hwnd(frame: &eframe::Frame) -> HWND {
    if let Ok(handle) = frame.window_handle() {
        if let RawWindowHandle::Win32(win32) = handle.as_raw() {
            return HWND(win32.hwnd.get() as *mut c_void);
        }
    }
    HWND(std::ptr::null_mut())
}

fn load_app_icon() -> Option<Arc<IconData>> {
    let img = image::load_from_memory(APP_ICON_PNG).ok()?.into_rgba8();
    let (width, height) = img.dimensions();
    Some(Arc::new(IconData {
        rgba: img.into_raw(),
        width,
        height,
    }))
}

pub fn request_open_ui(state: &Arc<Mutex<AppState>>, ctx: &egui::Context, req: UiOpenRequest) {
    let (title, size, always_on_top) = mode_specs(req.mode);
    if let Ok(mut s) = state.lock() {
        s.pending_ui = Some(req);
    }

    // Wake hidden HWND first so Windows delivers WM_PAINT / RedrawRequested to winit immediately
    let raw_hwnd = UI_HWND.load(Ordering::SeqCst);
    if raw_hwnd != 0 {
        let hwnd = HWND(raw_hwnd as *mut c_void);
        snap_hwnd_above_taskbar(hwnd, always_on_top);
    }

    ctx.send_viewport_cmd(egui::ViewportCommand::Title(title.to_string()));
    ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(Vec2::new(size[0], size[1])));
    ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(if always_on_top {
        WindowLevel::AlwaysOnTop
    } else {
        WindowLevel::Normal
    }));
    ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
    ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
    ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
    ctx.request_repaint();
}

pub fn run_resident_ui(state: Arc<Mutex<AppState>>) {
    let (title, size, _) = mode_specs(UiMode::Settings);
    let mut viewport = egui::ViewportBuilder::default()
        .with_inner_size(size)
        .with_position(egui::pos2(-10000.0, -10000.0))
        .with_resizable(false)
        .with_minimize_button(true)
        .with_maximize_button(false);

    if let Some(icon) = load_app_icon() {
        viewport = viewport.with_icon(icon);
    }

    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    let _ = eframe::run_native(
        title,
        options,
        Box::new(move |cc| {
            setup_fonts_and_style(&cc.egui_ctx);
            crate::start_tray_thread(Arc::clone(&state), cc.egui_ctx.clone());
            Ok(Box::new(CezheUiApp::new(state, cc.egui_ctx.clone())))
        }),
    );
}

fn setup_fonts_and_style(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    if let Ok(bytes) = std::fs::read("C:\\Windows\\Fonts\\segoeui.ttf") {
        fonts.font_data.insert(
            "segoe_ui".to_owned(),
            std::sync::Arc::new(FontData::from_owned(bytes)),
        );
        fonts
            .families
            .entry(FontFamily::Proportional)
            .or_default()
            .insert(0, "segoe_ui".to_owned());
    }
    if let Ok(bytes) = std::fs::read("C:\\Windows\\Fonts\\consola.ttf") {
        fonts.font_data.insert(
            "consolas".to_owned(),
            std::sync::Arc::new(FontData::from_owned(bytes)),
        );
        fonts
            .families
            .entry(FontFamily::Monospace)
            .or_default()
            .insert(0, "consolas".to_owned());
    }
    ctx.set_fonts(fonts);

    let mut visuals = egui::Visuals::dark();
    visuals.window_fill = BG_COLOR;
    visuals.panel_fill = BG_COLOR;
    visuals.extreme_bg_color = INPUT_BG;
    visuals.faint_bg_color = CARD_BG;

    visuals.widgets.noninteractive.bg_fill = CARD_BG;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, BORDER_COLOR);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, TEXT_PRIMARY);
    visuals.widgets.noninteractive.corner_radius = CornerRadius::same(8);

    visuals.widgets.inactive.bg_fill = INPUT_BG;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, BORDER_COLOR);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, TEXT_PRIMARY);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(6);

    visuals.widgets.hovered.bg_fill = Color32::from_rgb(44, 44, 48);
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, BORDER_FOCUS);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, TEXT_PRIMARY);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(6);

    visuals.widgets.active.bg_fill = Color32::from_rgb(52, 52, 58);
    visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, BORDER_FOCUS);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, TEXT_PRIMARY);
    visuals.widgets.active.corner_radius = CornerRadius::same(6);

    visuals.selection.bg_fill = ACCENT_PURPLE;
    visuals.selection.stroke = Stroke::new(1.0_f32, ACCENT_PURPLE);

    ctx.set_visuals(visuals);

    let mut style = (*ctx.style()).clone();
    style.spacing.item_spacing = Vec2::new(8.0, 8.0);
    style.spacing.button_padding = Vec2::new(12.0, 6.0);
    ctx.set_style(style);
}

struct CezheUiApp {
    state: Arc<Mutex<AppState>>,
    ctx: egui::Context,
    mode: UiMode,
    tab: SettingsTab,

    // Cached lists so we don't re-sort 300+ items on every mouse move
    cached_mappings: Vec<(String, String, bool)>,
    cached_ignored: Vec<(String, bool)>,
    cache_dirty: bool,

    // Inputs
    new_map_exe: String,
    new_map_game: String,
    map_filter: String,
    new_ign_exe: String,
    ign_filter: String,
    idle_cat_input: String,
    autostart_cached: bool,

    // Search
    search: Arc<Mutex<SearchState>>,
    search_query: String,
    last_searched_query: String,
    selected_cat_idx: Option<usize>,

    // Unknown mode
    unknown_exe: String,
    unknown_title: String,
    remember_choice: bool,

    // Native window tracking
    cached_hwnd: HWND,
    dark_bar_applied: bool,
    should_be_visible: bool,
    startup_hide_frames: u8,
    snap_frames_remaining: u8,
}

impl CezheUiApp {
    fn new(state: Arc<Mutex<AppState>>, ctx: egui::Context) -> Self {
        let idle_cat = state
            .lock()
            .map(|s| s.twitch.config.idle_category.clone())
            .unwrap_or_else(|_| "Just Chatting".to_string());

        Self {
            state,
            ctx,
            mode: UiMode::Settings,
            tab: SettingsTab::Mappings,
            cached_mappings: Vec::new(),
            cached_ignored: Vec::new(),
            cache_dirty: true,
            new_map_exe: String::new(),
            new_map_game: String::new(),
            map_filter: String::new(),
            new_ign_exe: String::new(),
            ign_filter: String::new(),
            idle_cat_input: idle_cat,
            autostart_cached: is_autostart_enabled(),
            search: Arc::new(Mutex::new(SearchState::default())),
            search_query: String::new(),
            last_searched_query: String::new(),
            selected_cat_idx: None,
            unknown_exe: String::new(),
            unknown_title: String::new(),
            remember_choice: true,
            cached_hwnd: HWND(std::ptr::null_mut()),
            dark_bar_applied: false,
            should_be_visible: false,
            startup_hide_frames: 3,
            snap_frames_remaining: 0,
        }
    }

    fn refresh_caches(&mut self) {
        if let Ok(s) = self.state.lock() {
            self.cached_mappings = s.mappings.get_all_active_display();
            self.cached_ignored = s.mappings.get_all_ignored_display();
            self.idle_cat_input = s.twitch.config.idle_category.clone();
        }
        self.autostart_cached = is_autostart_enabled();
        self.cache_dirty = false;
    }

    fn hide_window(&mut self, ctx: &egui::Context) {
        self.should_be_visible = false;
        if !self.cached_hwnd.0.is_null() {
            unsafe {
                let _ = ShowWindow(self.cached_hwnd, SW_HIDE);
            }
        }
        ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
        unsafe {
            let _ = SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX);
        }
    }

    fn trigger_search(&self, query: &str) {
        let q = query.trim().to_string();
        if q.is_empty() {
            if let Ok(mut s) = self.search.lock() {
                s.results.clear();
                s.searching = false;
            }
            return;
        }

        let twitch_opt = self.state.lock().ok().map(|s| s.twitch.clone());
        let Some(twitch) = twitch_opt else {
            return;
        };

        if let Ok(mut s) = self.search.lock() {
            s.searching = true;
        }

        let search_arc = Arc::clone(&self.search);
        let ctx = self.ctx.clone();
        std::thread::spawn(move || {
            let results = twitch.search_categories(&q);
            if let Ok(mut s) = search_arc.lock() {
                s.results = results;
                s.searching = false;
            }
            ctx.request_repaint();
        });
    }

    fn apply_category_async(&self, cat_id: String, cat_name: String) {
        let state_arc = Arc::clone(&self.state);
        let ctx = self.ctx.clone();
        std::thread::spawn(move || {
            let twitch_opt = state_arc.lock().ok().map(|s| s.twitch.clone());
            if let Some(twitch) = twitch_opt {
                if twitch.update_category(&cat_id).is_ok() {
                    if let Ok(mut s) = state_arc.lock() {
                        s.stream_category = cat_name;
                        crate::update_tray_display(&s);
                    }
                    ctx.request_repaint();
                }
            }
        });
    }

    fn primary_button(&self, ui: &mut egui::Ui, text: &str) -> egui::Response {
        let btn = egui::Button::new(RichText::new(text).color(BTN_PRIMARY_FG).strong().size(13.0))
            .fill(BTN_PRIMARY_BG)
            .stroke(Stroke::NONE)
            .corner_radius(CornerRadius::same(6))
            .min_size(Vec2::new(0.0, 30.0));
        ui.add(btn)
    }

    fn secondary_button(&self, ui: &mut egui::Ui, text: &str) -> egui::Response {
        let btn = egui::Button::new(RichText::new(text).color(TEXT_PRIMARY).size(13.0))
            .fill(INPUT_BG)
            .stroke(Stroke::new(1.0_f32, BORDER_COLOR))
            .corner_radius(CornerRadius::same(6))
            .min_size(Vec2::new(0.0, 30.0));
        ui.add(btn)
    }
}

impl eframe::App for CezheUiApp {
    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        if self.cached_hwnd.0.is_null() {
            self.cached_hwnd = extract_hwnd(frame);
            if !self.cached_hwnd.0.is_null() {
                UI_HWND.store(self.cached_hwnd.0 as isize, Ordering::SeqCst);
            }
        }
        if !self.dark_bar_applied && !self.cached_hwnd.0.is_null() {
            apply_dark_titlebar_to_hwnd(self.cached_hwnd);
            self.dark_bar_applied = true;
        }

        // Intercept window [X] button: hide in 0ms instead of exiting, unless app is quitting
        if ctx.input(|i| i.viewport().close_requested()) {
            if !ALLOW_EXIT.load(Ordering::SeqCst) {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                self.hide_window(ctx);
                return;
            }
        }

        // Check if a new UI open request arrived from the tray / game scanner
        let pending = self.state.lock().ok().and_then(|mut s| s.pending_ui.take());
        if let Some(req) = pending {
            self.should_be_visible = true;
            self.startup_hide_frames = 0;
            self.mode = req.mode;
            self.cache_dirty = true;
            self.snap_frames_remaining = 3; // Snap across resize frames so outer rect is exact

            match req.mode {
                UiMode::Settings => {
                    if self.tab == SettingsTab::Category {
                        self.tab = SettingsTab::Mappings;
                    }
                }
                UiMode::Category => {
                    self.selected_cat_idx = None;
                }
                UiMode::Update => {}
                UiMode::Unknown => {
                    self.unknown_exe = req.unknown_exe.unwrap_or_default();
                    self.unknown_title = req.unknown_title.unwrap_or_default();
                    self.remember_choice = true;
                    self.selected_cat_idx = None;
                    self.search_query = self.unknown_title.clone();
                    self.last_searched_query = self.search_query.clone();
                    if !self.search_query.trim().is_empty() {
                        self.trigger_search(&self.search_query);
                    }
                }
            }
        }

        // eframe forces window visible after frame 0; hide immediately across initial frames
        if !self.should_be_visible {
            if self.startup_hide_frames > 0 && !self.cached_hwnd.0.is_null() {
                self.startup_hide_frames -= 1;
                self.hide_window(ctx);
                if self.startup_hide_frames > 0 {
                    ctx.request_repaint();
                }
            }
            return;
        }

        if self.cache_dirty {
            self.refresh_caches();
        }

        if self.snap_frames_remaining > 0 && !self.cached_hwnd.0.is_null() {
            let (_, _, always_on_top) = mode_specs(self.mode);
            snap_hwnd_above_taskbar(self.cached_hwnd, always_on_top);
            self.snap_frames_remaining -= 1;
            if self.snap_frames_remaining > 0 {
                ctx.request_repaint();
            }
        }

        let (search_results, searching) = {
            let g = self.search.lock().unwrap();
            (g.results.clone(), g.searching)
        };

        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(BG_COLOR).inner_margin(Margin::same(16)))
            .show(ctx, |ui| match self.mode {
                UiMode::Settings => {
                    self.render_settings(ui, ctx, &search_results, searching);
                }
                UiMode::Category => {
                    self.render_category_dialog(ui, ctx, &search_results, searching);
                }
                UiMode::Unknown => {
                    self.render_unknown_dialog(ui, ctx, &search_results, searching);
                }
                UiMode::Update => {
                    self.render_update_dialog(ui, ctx);
                }
            });
    }
}

impl CezheUiApp {
    fn render_settings(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        search_results: &[CategoryItem],
        searching: bool,
    ) {
        let (user_name, stream_title, is_logged_in, mut auto_sw, mut idle_fb, mut exit_fb, mut auto_upd, oauth_url) = {
            let s = self.state.lock().unwrap();
            (
                s.twitch.config.display_name.clone(),
                s.stream_title.clone(),
                s.twitch.is_logged_in(),
                s.twitch.config.auto_switch_enabled,
                s.twitch.config.idle_fallback_enabled,
                s.twitch.config.exit_fallback_enabled,
                s.twitch.config.auto_update,
                s.twitch.get_oauth_url(),
            )
        };

        // Header
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(RichText::new("CezheGame").size(16.0).strong().color(TEXT_PRIMARY));
                let sub = if stream_title.is_empty() || stream_title == "Невідомо" {
                    "Синхронізація категорії Twitch".to_string()
                } else {
                    format!("Стрім: {}", stream_title)
                };
                ui.label(RichText::new(sub).size(12.0).color(TEXT_MUTED));
            });

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                egui::Frame::NONE
                    .fill(CARD_BG)
                    .stroke(Stroke::new(1.0_f32, BORDER_COLOR))
                    .corner_radius(CornerRadius::same(6))
                    .inner_margin(Margin::symmetric(10, 4))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            let dot_color = if is_logged_in { STATUS_SUCCESS } else { TEXT_MUTED };
                            let (rect, _) =
                                ui.allocate_exact_size(Vec2::splat(6.0), egui::Sense::hover());
                            ui.painter().circle_filled(rect.center(), 3.0, dot_color);
                            let label = if is_logged_in && !user_name.is_empty() {
                                user_name.as_str()
                            } else {
                                "Не підключено"
                            };
                            ui.label(RichText::new(label).size(12.0).color(TEXT_SECONDARY));
                        });
                    });
            });
        });

        ui.add_space(12.0);

        // Tabs bar
        egui::Frame::NONE
            .fill(CARD_BG)
            .stroke(Stroke::new(1.0_f32, BORDER_COLOR))
            .corner_radius(CornerRadius::same(8))
            .inner_margin(Margin::same(4))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    let tabs = [
                        (SettingsTab::Mappings, "Зіставлення ігор"),
                        (SettingsTab::Ignored, "Винятки"),
                        (SettingsTab::General, "Загальні"),
                        (SettingsTab::Category, "Зміна категорії"),
                    ];
                    let w = (ui.available_width() - 24.0) / 4.0;
                    for (t, label) in tabs {
                        let active = self.tab == t;
                        let bg = if active { INPUT_BG } else { Color32::TRANSPARENT };
                        let fg = if active { TEXT_PRIMARY } else { TEXT_SECONDARY };
                        let btn = egui::Button::new(RichText::new(label).color(fg).size(12.5))
                            .fill(bg)
                            .stroke(Stroke::NONE)
                            .corner_radius(CornerRadius::same(6))
                            .min_size(Vec2::new(w, 28.0));
                        if ui.add(btn).clicked() {
                            self.tab = t;
                        }
                    }
                });
            });

        ui.add_space(12.0);

        match self.tab {
            SettingsTab::Mappings => {
                egui::Frame::NONE
                    .fill(CARD_BG)
                    .stroke(Stroke::new(1.0_f32, BORDER_COLOR))
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(Margin::same(12))
                    .show(ui, |ui| {
                        ui.label(RichText::new("Додати правило").size(13.0).strong().color(TEXT_PRIMARY));
                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            ui.add(
                                egui::TextEdit::singleline(&mut self.new_map_exe)
                                    .hint_text("cs2.exe")
                                    .desired_width(135.0),
                            );
                            ui.add(
                                egui::TextEdit::singleline(&mut self.new_map_game)
                                    .hint_text("Counter-Strike 2")
                                    .desired_width(ui.available_width() - 96.0),
                            );
                            if self.primary_button(ui, "Додати").clicked() {
                                let mut exe = self.new_map_exe.trim().to_lowercase();
                                let game = self.new_map_game.trim().to_string();
                                if !exe.is_empty() && !game.is_empty() {
                                    if !exe.ends_with(".exe") {
                                        exe.push_str(".exe");
                                    }
                                    if let Ok(mut s) = self.state.lock() {
                                        s.mappings.set_mapping(&exe, &game);
                                    }
                                    self.new_map_exe.clear();
                                    self.new_map_game.clear();
                                    self.cache_dirty = true;
                                }
                            }
                        });
                    });

                ui.add_space(10.0);

                let mut to_delete: Option<String> = None;
                let total_count = self.cached_mappings.len();
                egui::Frame::NONE
                    .fill(CARD_BG)
                    .stroke(Stroke::new(1.0_f32, BORDER_COLOR))
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(Margin::same(12))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(format!("Збережені відповідності ({})", total_count))
                                    .size(13.0)
                                    .strong()
                                    .color(TEXT_PRIMARY),
                            );
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                ui.add(
                                    egui::TextEdit::singleline(&mut self.map_filter)
                                        .hint_text("Фільтр ігор...")
                                        .desired_width(180.0),
                                );
                            });
                        });
                        ui.add_space(6.0);

                        let filter_q = self.map_filter.trim().to_lowercase();
                        egui::ScrollArea::vertical()
                            .max_height(ui.available_height() - 8.0)
                            .show(ui, |ui| {
                                for (exe, game, is_user) in &self.cached_mappings {
                                    if !filter_q.is_empty()
                                        && !exe.to_lowercase().contains(&filter_q)
                                        && !game.to_lowercase().contains(&filter_q)
                                    {
                                        continue;
                                    }
                                    ui.horizontal(|ui| {
                                        ui.label(RichText::new(exe).monospace().size(12.0).color(TEXT_PRIMARY));
                                        ui.label(RichText::new("→").size(12.0).color(TEXT_MUTED));
                                        ui.label(RichText::new(game).size(12.5).color(TEXT_SECONDARY));
                                        if *is_user {
                                            ui.label(RichText::new("(власне)").size(11.0).color(STATUS_SUCCESS));
                                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                                let del = egui::Button::new(
                                                    RichText::new("Видалити").size(11.5).color(STATUS_DANGER),
                                                )
                                                .fill(Color32::TRANSPARENT)
                                                .stroke(Stroke::NONE);
                                                if ui.add(del).clicked() {
                                                    to_delete = Some(exe.clone());
                                                }
                                            });
                                        }
                                    });
                                    ui.separator();
                                }
                            });
                    });

                if let Some(exe) = to_delete {
                    if let Ok(mut s) = self.state.lock() {
                        s.mappings.remove_mapping(&exe);
                    }
                    self.cache_dirty = true;
                }
            }
            SettingsTab::Ignored => {
                egui::Frame::NONE
                    .fill(CARD_BG)
                    .stroke(Stroke::new(1.0_f32, BORDER_COLOR))
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(Margin::same(12))
                    .show(ui, |ui| {
                        ui.label(RichText::new("Додати процес у винятки").size(13.0).strong().color(TEXT_PRIMARY));
                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            ui.add(
                                egui::TextEdit::singleline(&mut self.new_ign_exe)
                                    .hint_text("discord.exe")
                                    .desired_width(ui.available_width() - 150.0),
                            );
                            if self.primary_button(ui, "Додати у винятки").clicked() {
                                let mut exe = self.new_ign_exe.trim().to_lowercase();
                                if !exe.is_empty() {
                                    if !exe.ends_with(".exe") {
                                        exe.push_str(".exe");
                                    }
                                    if let Ok(mut s) = self.state.lock() {
                                        s.mappings.add_ignored(&exe);
                                    }
                                    self.new_ign_exe.clear();
                                    self.cache_dirty = true;
                                }
                            }
                        });
                    });

                ui.add_space(10.0);

                let mut to_delete_ign: Option<String> = None;
                let total_ign = self.cached_ignored.len();
                egui::Frame::NONE
                    .fill(CARD_BG)
                    .stroke(Stroke::new(1.0_f32, BORDER_COLOR))
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(Margin::same(12))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(format!("Ігноровані програми ({})", total_ign))
                                    .size(13.0)
                                    .strong()
                                    .color(TEXT_PRIMARY),
                            );
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                ui.add(
                                    egui::TextEdit::singleline(&mut self.ign_filter)
                                        .hint_text("Фільтр програм...")
                                        .desired_width(180.0),
                                );
                            });
                        });
                        ui.add_space(6.0);

                        let filter_q = self.ign_filter.trim().to_lowercase();
                        egui::ScrollArea::vertical()
                            .max_height(ui.available_height() - 8.0)
                            .show(ui, |ui| {
                                for (exe, is_user) in &self.cached_ignored {
                                    if !filter_q.is_empty() && !exe.to_lowercase().contains(&filter_q) {
                                        continue;
                                    }
                                    ui.horizontal(|ui| {
                                        ui.label(RichText::new(exe).monospace().size(12.5).color(TEXT_PRIMARY));
                                        if *is_user {
                                            ui.label(RichText::new("(власне)").size(11.0).color(STATUS_SUCCESS));
                                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                                let del = egui::Button::new(
                                                    RichText::new("Видалити").size(11.5).color(STATUS_DANGER),
                                                )
                                                .fill(Color32::TRANSPARENT)
                                                .stroke(Stroke::NONE);
                                                if ui.add(del).clicked() {
                                                    to_delete_ign = Some(exe.clone());
                                                }
                                            });
                                        } else {
                                            ui.label(RichText::new("(базове)").size(11.0).color(TEXT_MUTED));
                                        }
                                    });
                                    ui.separator();
                                }
                            });
                    });

                if let Some(exe) = to_delete_ign {
                    if let Ok(mut s) = self.state.lock() {
                        s.mappings.remove_ignored(&exe);
                    }
                    self.cache_dirty = true;
                }
            }
            SettingsTab::General => {
                // Account Card
                egui::Frame::NONE
                    .fill(CARD_BG)
                    .stroke(Stroke::new(1.0_f32, BORDER_COLOR))
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(Margin::same(14))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                ui.label(RichText::new("Акаунт Twitch").size(12.0).color(TEXT_MUTED));
                                let name = if user_name.is_empty() {
                                    "Не авторизовано"
                                } else {
                                    user_name.as_str()
                                };
                                ui.label(RichText::new(name).size(15.0).strong().color(TEXT_PRIMARY));
                                ui.label(
                                    RichText::new(format!("Версія {}", crate::updater::CURRENT_VERSION))
                                        .size(11.5)
                                        .color(TEXT_MUTED),
                                );
                            });
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if self.secondary_button(ui, "Перепідключити").clicked() {
                                    let _ = webbrowser::open(&oauth_url);
                                }
                                if self.secondary_button(ui, "Перевірити оновлення").clicked() {
                                    crate::check_for_updates_async(true, true);
                                }
                            });
                        });
                    });

                ui.add_space(10.0);

                // Behavior Card
                egui::Frame::NONE
                    .fill(CARD_BG)
                    .stroke(Stroke::new(1.0_f32, BORDER_COLOR))
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(Margin::same(14))
                    .show(ui, |ui| {
                        ui.label(RichText::new("Поведінка").size(13.0).strong().color(TEXT_PRIMARY));
                        ui.add_space(8.0);

                        if ui.checkbox(&mut auto_sw, "Автоматична зміна категорії під час гри").changed() {
                            if let Ok(mut s) = self.state.lock() {
                                s.twitch.config.auto_switch_enabled = auto_sw;
                                s.twitch.save_config();
                                crate::update_tray_display(&s);
                            }
                        }

                        if ui.checkbox(&mut self.autostart_cached, "Запускати CezheGame разом із Windows").changed() {
                            set_autostart(self.autostart_cached);
                        }

                        if ui.checkbox(&mut idle_fb, "Повертати категорію при закритті гри").changed() {
                            if let Ok(mut s) = self.state.lock() {
                                s.twitch.config.idle_fallback_enabled = idle_fb;
                                s.twitch.save_config();
                            }
                        }

                        if ui.checkbox(&mut exit_fb, "Встановлювати категорію при виході з CezheGame").changed() {
                            if let Ok(mut s) = self.state.lock() {
                                s.twitch.config.exit_fallback_enabled = exit_fb;
                                s.twitch.save_config();
                            }
                        }

                        if ui.checkbox(&mut auto_upd, "Автоматично перевіряти оновлення").changed() {
                            if let Ok(mut s) = self.state.lock() {
                                s.twitch.config.auto_update = auto_upd;
                                s.twitch.save_config();
                            }
                        }

                        ui.add_space(10.0);
                        ui.label(RichText::new("Дефолтна категорія:").size(12.0).color(TEXT_SECONDARY));
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            ui.add(
                                egui::TextEdit::singleline(&mut self.idle_cat_input)
                                    .hint_text("Just Chatting")
                                    .desired_width(220.0),
                            );
                            if self.primary_button(ui, "Зберегти").clicked() {
                                let cat = self.idle_cat_input.trim().to_string();
                                if !cat.is_empty() {
                                    if let Ok(mut s) = self.state.lock() {
                                        s.twitch.config.idle_category = cat;
                                        s.twitch.save_config();
                                    }
                                }
                            }
                            if self.secondary_button(ui, "Just Chatting").clicked() {
                                self.idle_cat_input = "Just Chatting".to_string();
                                if let Ok(mut s) = self.state.lock() {
                                    s.twitch.config.idle_category = "Just Chatting".to_string();
                                    s.twitch.save_config();
                                }
                            }
                        });
                    });
            }
            SettingsTab::Category => {
                self.render_category_inner(ui, ctx, search_results, searching, false);
            }
        }
    }

    fn render_update_dialog(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        use crate::updater::{UpdateStatus, CURRENT_VERSION, RELEASES_PAGE};

        let status = self
            .state
            .lock()
            .map(|s| s.update_status.clone())
            .unwrap_or_default();

        ui.label(RichText::new("Оновлення CezheGame").size(15.0).strong().color(TEXT_PRIMARY));
        ui.label(
            RichText::new(format!("Поточна версія {}", CURRENT_VERSION))
                .size(12.0)
                .color(TEXT_MUTED),
        );
        ui.add_space(12.0);

        let mut should_hide = false;
        match status {
            UpdateStatus::Idle | UpdateStatus::UpToDate => {
                ui.label(RichText::new("Встановлено останню версію").size(13.0).color(STATUS_SUCCESS));
                ui.add_space(16.0);
                ui.horizontal(|ui| {
                    if self.secondary_button(ui, "Перевірити знову").clicked() {
                        crate::check_for_updates_async(true, false);
                    }
                    if self.primary_button(ui, "Закрити").clicked() {
                        should_hide = true;
                    }
                });
            }
            UpdateStatus::Checking => {
                ui.label(RichText::new("Перевірка оновлень...").size(13.0).color(TEXT_SECONDARY));
            }
            UpdateStatus::Available(info) => {
                ui.label(
                    RichText::new(format!("Доступна версія {}", info.version))
                        .size(14.0)
                        .strong()
                        .color(TEXT_PRIMARY),
                );
                ui.add_space(8.0);
                egui::Frame::NONE
                    .fill(CARD_BG)
                    .stroke(Stroke::new(1.0_f32, BORDER_COLOR))
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(Margin::same(10))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        egui::ScrollArea::vertical().max_height(110.0).show(ui, |ui| {
                            let text = if info.changelog.is_empty() {
                                "Зміни не вказано"
                            } else {
                                info.changelog.as_str()
                            };
                            ui.label(RichText::new(text).size(12.5).color(TEXT_SECONDARY));
                        });
                    });
                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    if self.primary_button(ui, "Оновити зараз").clicked() {
                        crate::start_update_async();
                    }
                    if self.secondary_button(ui, "Пізніше").clicked() {
                        should_hide = true;
                    }
                });
            }
            UpdateStatus::Downloading { done, total } => {
                let frac = if total > 0 { (done as f32 / total as f32).clamp(0.0, 1.0) } else { 0.0 };
                ui.label(RichText::new("Завантаження оновлення").size(13.0).color(TEXT_SECONDARY));
                ui.add_space(8.0);
                ui.add(
                    egui::ProgressBar::new(frac)
                        .fill(ACCENT_PURPLE)
                        .desired_height(8.0)
                        .corner_radius(CornerRadius::same(4)),
                );
                ui.add_space(6.0);
                let mb = |b: u64| b as f64 / (1024.0 * 1024.0);
                ui.label(
                    RichText::new(format!("{:.1} / {:.1} МБ", mb(done), mb(total)))
                        .size(12.0)
                        .color(TEXT_MUTED),
                );
            }
            UpdateStatus::Installing => {
                ui.label(RichText::new("Встановлення і перезапуск...").size(13.0).color(TEXT_SECONDARY));
            }
            UpdateStatus::Error(msg) => {
                ui.label(RichText::new("Не вдалося оновити").size(13.0).strong().color(STATUS_DANGER));
                ui.add_space(4.0);
                ui.label(RichText::new(msg).size(12.0).color(TEXT_SECONDARY));
                ui.add_space(14.0);
                ui.horizontal(|ui| {
                    if self.primary_button(ui, "Спробувати знову").clicked() {
                        crate::check_for_updates_async(true, false);
                    }
                    if self.secondary_button(ui, "Сторінка релізів").clicked() {
                        let _ = webbrowser::open(RELEASES_PAGE);
                    }
                    if self.secondary_button(ui, "Закрити").clicked() {
                        should_hide = true;
                    }
                });
            }
        }

        if should_hide {
            self.hide_window(ctx);
        }
    }

    fn render_category_dialog(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        search_results: &[CategoryItem],
        searching: bool,
    ) {
        ui.label(RichText::new("Зміна категорії на Twitch").size(15.0).strong().color(TEXT_PRIMARY));
        ui.add_space(8.0);
        self.render_category_inner(ui, ctx, search_results, searching, true);
    }

    fn render_category_inner(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        search_results: &[CategoryItem],
        searching: bool,
        close_on_apply: bool,
    ) {
        ui.horizontal(|ui| {
            let resp = ui.add(
                egui::TextEdit::singleline(&mut self.search_query)
                    .hint_text("Пошук гри (наприклад, Dota 2, Deadlock)")
                    .desired_width(ui.available_width() - 80.0),
            );
            if resp.changed() && self.search_query != self.last_searched_query {
                self.last_searched_query = self.search_query.clone();
                self.selected_cat_idx = None;
                self.trigger_search(&self.search_query);
            }
            if self.secondary_button(ui, "Пошук").clicked() {
                self.trigger_search(&self.search_query);
            }
        });

        ui.add_space(8.0);

        if searching {
            ui.label(RichText::new("Пошук...").size(12.0).color(TEXT_MUTED));
        }

        let list_h = (ui.available_height() - 44.0).max(100.0);
        egui::Frame::NONE
            .fill(CARD_BG)
            .stroke(Stroke::new(1.0_f32, BORDER_COLOR))
            .corner_radius(CornerRadius::same(8))
            .inner_margin(Margin::same(8))
            .show(ui, |ui| {
                egui::ScrollArea::vertical().max_height(list_h).show(ui, |ui| {
                    if search_results.is_empty() && !searching {
                        ui.label(RichText::new("Введіть назву гри для пошуку").size(12.5).color(TEXT_MUTED));
                    }
                    for (i, item) in search_results.iter().enumerate() {
                        let selected = self.selected_cat_idx == Some(i);
                        let resp = ui.selectable_label(selected, RichText::new(&item.name).size(13.0));
                        if resp.clicked() {
                            self.selected_cat_idx = Some(i);
                        }
                    }
                });
            });

        ui.add_space(10.0);

        let mut should_hide = false;
        ui.horizontal(|ui| {
            let chosen = self
                .selected_cat_idx
                .and_then(|idx| search_results.get(idx))
                .or_else(|| search_results.first());

            if self.primary_button(ui, "Встановити категорію").clicked() {
                if let Some(cat) = chosen {
                    self.apply_category_async(cat.id.clone(), cat.name.clone());
                    if close_on_apply {
                        should_hide = true;
                    }
                }
            }
            if close_on_apply && self.secondary_button(ui, "Скасувати").clicked() {
                should_hide = true;
            }
        });

        if should_hide {
            self.hide_window(ctx);
        }
    }

    fn render_unknown_dialog(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        search_results: &[CategoryItem],
        searching: bool,
    ) {
        ui.label(RichText::new("Виявлено процес").size(14.0).strong().color(TEXT_PRIMARY));
        ui.label(
            RichText::new(format!("{} • {}", self.unknown_exe, self.unknown_title))
                .size(12.0)
                .color(TEXT_MUTED),
        );
        ui.add_space(8.0);

        let resp = ui.add(
            egui::TextEdit::singleline(&mut self.search_query)
                .hint_text("Пошук категорії на Twitch")
                .desired_width(ui.available_width()),
        );
        if resp.changed() && self.search_query != self.last_searched_query {
            self.last_searched_query = self.search_query.clone();
            self.selected_cat_idx = None;
            self.trigger_search(&self.search_query);
        }

        ui.add_space(6.0);
        if searching {
            ui.label(RichText::new("Пошук...").size(12.0).color(TEXT_MUTED));
        }

        egui::Frame::NONE
            .fill(CARD_BG)
            .stroke(Stroke::new(1.0_f32, BORDER_COLOR))
            .corner_radius(CornerRadius::same(8))
            .inner_margin(Margin::same(8))
            .show(ui, |ui| {
                egui::ScrollArea::vertical().max_height(120.0).show(ui, |ui| {
                    for (i, item) in search_results.iter().enumerate() {
                        let selected = self.selected_cat_idx == Some(i);
                        if ui.selectable_label(selected, RichText::new(&item.name).size(13.0)).clicked() {
                            self.selected_cat_idx = Some(i);
                        }
                    }
                });
            });

        ui.add_space(8.0);
        ui.checkbox(&mut self.remember_choice, format!("Запам'ятати для {}", self.unknown_exe));
        ui.add_space(8.0);

        let mut should_hide = false;
        ui.horizontal(|ui| {
            let chosen = self
                .selected_cat_idx
                .and_then(|idx| search_results.get(idx))
                .or_else(|| search_results.first());

            if self.primary_button(ui, "Встановити категорію").clicked() {
                if let Some(cat) = chosen {
                    if self.remember_choice && !self.unknown_exe.is_empty() {
                        if let Ok(mut s) = self.state.lock() {
                            s.mappings.set_mapping(&self.unknown_exe, &cat.name);
                            s.current_game = Some(cat.name.clone());
                            s.current_state = crate::tray::TrayState::Active;
                            crate::update_tray_display(&s);
                        }
                        self.cache_dirty = true;
                    }
                    self.apply_category_async(cat.id.clone(), cat.name.clone());
                    should_hide = true;
                }
            }

            if self.secondary_button(ui, "Ігнорувати").clicked() {
                if !self.unknown_exe.is_empty() {
                    if let Ok(mut s) = self.state.lock() {
                        s.mappings.add_ignored(&self.unknown_exe);
                        s.current_state = crate::tray::TrayState::Idle;
                        s.current_exe = None;
                        crate::update_tray_display(&s);
                    }
                    self.cache_dirty = true;
                }
                should_hide = true;
            }
        });

        if should_hide {
            self.hide_window(ctx);
        }
    }
}
