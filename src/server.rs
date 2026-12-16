use std::sync::{Arc, Mutex};
use tiny_http::{Header, Method, Request, Response, Server};

use crate::platform_utils::{is_autostart_enabled, set_autostart};
use crate::AppState;

pub fn start_background_server(app: Arc<Mutex<AppState>>, port: u16) {
    std::thread::spawn(move || {
        let server = match Server::http(format!("127.0.0.1:{}", port)) {
            Ok(s) => s,
            Err(e) => {
                eprintln!("Помилка запуску веб-сервера на порту {}: {}", port, e);
                return;
            }
        };

        for mut request in server.incoming_requests() {
            let url_str = request.url().to_string();
            let path = url_str.split('?').next().unwrap_or("/");

            match (request.method(), path) {
                (&Method::Get, "/" | "/settings" | "/category") => {
                    let html = get_settings_html();
                    let response = Response::from_string(html)
                        .with_header(Header::from_bytes(&b"Content-Type"[..], &b"text/html; charset=utf-8"[..]).unwrap());
                    let _ = request.respond(response);
                }
                (&Method::Get, "/callback") => {
                    let html = get_callback_html();
                    let response = Response::from_string(html)
                        .with_header(Header::from_bytes(&b"Content-Type"[..], &b"text/html; charset=utf-8"[..]).unwrap());
                    let _ = request.respond(response);
                }
                (&Method::Get, "/save_token") => {
                    let mut token: Option<String> = None;
                    if let Some(query) = url_str.split('?').nth(1) {
                        for pair in query.split('&') {
                            if pair.starts_with("token=") {
                                token = Some(urlencoding::decode(&pair[6..]).unwrap_or_default().into_owned());
                            }
                        }
                    }

                    if let Some(t) = token {
                        let twitch_opt = app.lock().ok().map(|s| s.twitch.clone());
                        if let Some(mut twitch) = twitch_opt {
                            if twitch.login_with_token(&t).is_ok() {
                                let info = twitch.get_channel_info().ok();
                                if let Ok(mut state) = app.lock() {
                                    state.twitch.config.access_token = twitch.config.access_token;
                                    state.twitch.config.user_id = twitch.config.user_id;
                                    state.twitch.config.user_login = twitch.config.user_login;
                                    state.twitch.config.display_name = twitch.config.display_name;
                                    if let Some((title, cat)) = info {
                                        state.stream_title = title;
                                        state.stream_category = cat;
                                    }
                                    crate::update_tray_display(&state);
                                    if let Some(ctx) = &state.egui_ctx {
                                        ctx.request_repaint();
                                    }
                                }
                            }
                        }
                    }

                    let response = Response::from_string("{\"ok\":true}")
                        .with_header(Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]).unwrap());
                    let _ = request.respond(response);
                }
                (&Method::Get, "/api/state") => {
                    let json = if let Ok(state) = app.lock() {
                        serde_json::json!({
                            "user_name": state.twitch.config.display_name,
                            "stream_title": state.stream_title,
                            "stream_category": state.stream_category,
                            "current_game": state.current_game,
                            "current_exe": state.current_exe,
                            "auto_switch": state.twitch.config.auto_switch_enabled,
                            "autostart": is_autostart_enabled(),
                            "idle_category": state.twitch.config.idle_category,
                            "idle_fallback": state.twitch.config.idle_fallback_enabled,
                            "exit_fallback": state.twitch.config.exit_fallback_enabled,
                            "is_logged_in": state.twitch.is_logged_in(),
                        }).to_string()
                    } else {
                        "{}".to_string()
                    };

                    let response = Response::from_string(json)
                        .with_header(Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]).unwrap());
                    let _ = request.respond(response);
                }
                (&Method::Get, "/api/mappings") => {
                    let json = if let Ok(state) = app.lock() {
                        let user_maps = state.mappings.user_mappings.clone();
                        let all_maps = state.mappings.get_all_active_display();
                        serde_json::json!({
                            "user_mappings": user_maps,
                            "all_mappings": all_maps,
                        }).to_string()
                    } else {
                        "{}".to_string()
                    };

                    let response = Response::from_string(json)
                        .with_header(Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]).unwrap());
                    let _ = request.respond(response);
                }
                (&Method::Post, "/api/mappings") => {
                    let body = read_body_string(&mut request);
                    if let Ok(val) = serde_json::from_str::<serde_json::Value>(&body) {
                        let exe = val.get("exe").and_then(|v| v.as_str()).unwrap_or("").trim();
                        let game = val.get("game").and_then(|v| v.as_str()).unwrap_or("").trim();
                        if !exe.is_empty() && !game.is_empty() {
                            let mut exe_str = exe.to_lowercase();
                            if !exe_str.ends_with(".exe") {
                                exe_str.push_str(".exe");
                            }
                            if let Ok(mut state) = app.lock() {
                                state.mappings.set_mapping(&exe_str, game);
                            }
                        }
                    }
                    respond_json(request, "{\"ok\":true}");
                }
                (&Method::Post, "/api/mappings/delete") => {
                    let body = read_body_string(&mut request);
                    if let Ok(val) = serde_json::from_str::<serde_json::Value>(&body) {
                        if let Some(exe) = val.get("exe").and_then(|v| v.as_str()) {
                            if let Ok(mut state) = app.lock() {
                                state.mappings.remove_mapping(exe);
                            }
                        }
                    }
                    respond_json(request, "{\"ok\":true}");
                }
                (&Method::Get, "/api/ignored") => {
                    let json = if let Ok(state) = app.lock() {
                        let all_ignored = state.mappings.get_all_ignored_display();
                        serde_json::json!({
                            "all_ignored": all_ignored
                        }).to_string()
                    } else {
                        "{\"all_ignored\":[]}".to_string()
                    };
                    respond_json(request, &json);
                }
                (&Method::Post, "/api/ignored") => {
                    let body = read_body_string(&mut request);
                    if let Ok(val) = serde_json::from_str::<serde_json::Value>(&body) {
                        if let Some(exe) = val.get("exe").and_then(|v| v.as_str()) {
                            let mut exe_str = exe.trim().to_lowercase();
                            if !exe_str.ends_with(".exe") {
                                exe_str.push_str(".exe");
                            }
                            if let Ok(mut state) = app.lock() {
                                state.mappings.add_ignored(&exe_str);
                            }
                        }
                    }
                    respond_json(request, "{\"ok\":true}");
                }
                (&Method::Post, "/api/ignored/delete") => {
                    let body = read_body_string(&mut request);
                    if let Ok(val) = serde_json::from_str::<serde_json::Value>(&body) {
                        if let Some(exe) = val.get("exe").and_then(|v| v.as_str()) {
                            if let Ok(mut state) = app.lock() {
                                state.mappings.remove_ignored(exe);
                            }
                        }
                    }
                    respond_json(request, "{\"ok\":true}");
                }
                (&Method::Post, "/api/config") => {
                    let body = read_body_string(&mut request);
                    if let Ok(val) = serde_json::from_str::<serde_json::Value>(&body) {
                        if let Ok(mut state) = app.lock() {
                            if let Some(auto) = val.get("auto_switch").and_then(|v| v.as_bool()) {
                                state.twitch.config.auto_switch_enabled = auto;
                            }
                            if let Some(autostart) = val.get("autostart").and_then(|v| v.as_bool()) {
                                set_autostart(autostart);
                            }
                            if let Some(cat) = val.get("idle_category").and_then(|v| v.as_str()) {
                                if !cat.trim().is_empty() {
                                    state.twitch.config.idle_category = cat.trim().to_string();
                                }
                            }
                            if let Some(fb) = val.get("idle_fallback").and_then(|v| v.as_bool()) {
                                state.twitch.config.idle_fallback_enabled = fb;
                            }
                            if let Some(fb) = val.get("exit_fallback").and_then(|v| v.as_bool()) {
                                state.twitch.config.exit_fallback_enabled = fb;
                            }
                            state.twitch.save_config();
                            crate::update_tray_display(&state);
                        }
                    }
                    respond_json(request, "{\"ok\":true}");
                }
                (&Method::Get, path) if path.starts_with("/api/search") => {
                    let mut query = "";
                    if let Some(q_idx) = url_str.find("q=") {
                        query = &url_str[q_idx + 2..];
                        if let Some(amp) = query.find('&') {
                            query = &query[..amp];
                        }
                    }
                    let clean_q = urlencoding::decode(query).unwrap_or_default().into_owned();
                    let items = if let Ok(state) = app.lock() {
                        state.twitch.search_categories(&clean_q)
                    } else {
                        Vec::new()
                    };

                    let json = serde_json::json!(items).to_string();
                    respond_json(request, &json);
                }
                (&Method::Post, "/api/set_category") => {
                    let body = read_body_string(&mut request);
                    let mut ok = false;
                    let mut err_msg = "Помилка".to_string();

                    if let Ok(val) = serde_json::from_str::<serde_json::Value>(&body) {
                        if let Some(id) = val.get("id").and_then(|v| v.as_str()) {
                            let name = val.get("name").and_then(|v| v.as_str()).unwrap_or("").to_string();
                            if let Ok(mut state) = app.lock() {
                                match state.twitch.update_category(id) {
                                    Ok(_) => {
                                        ok = true;
                                        if !name.is_empty() {
                                            state.stream_category = name;
                                        }
                                        crate::update_tray_display(&state);
                                    }
                                    Err(e) => err_msg = e,
                                }
                            }
                        }
                    }

                    if ok {
                        respond_json(request, "{\"ok\":true}");
                    } else {
                        respond_json(request, &serde_json::json!({"ok": false, "error": err_msg}).to_string());
                    }
                }
                _ => {
                    let _ = request.respond(Response::empty(404));
                }
            }
        }
    });
}

fn read_body_string(req: &mut Request) -> String {
    let mut body = String::new();
    let _ = req.as_reader().read_to_string(&mut body);
    body
}

fn respond_json(req: Request, json: &str) {
    let response = Response::from_string(json)
        .with_header(Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]).unwrap());
    let _ = req.respond(response);
}

fn get_callback_html() -> &'static str {
    r#"<!DOCTYPE html>
<html>
<head>
<meta charset="utf-8"><title>CezheGame</title>
<style>
body { font-family: -apple-system, BlinkMacSystemFont, 'Segoe UI', Roboto, sans-serif; background: #141415; color: #ededed; text-align: center; padding-top: 80px; }
.card { max-width: 420px; margin: auto; background: #19191b; padding: 28px; border-radius: 12px; border: 1px solid #2e2e32; }
h2 { margin: 0 0 12px 0; color: #ededed; font-size: 18px; }
p { color: #a1a1a6; font-size: 14px; margin: 0 0 16px 0; }
.ok { color: #4cc38a; font-weight: 500; font-size: 16px; }
</style>
</head>
<body>
<div class="card">
<h2>CezheGame</h2>
<p id="msg">Авторизація Twitch...</p>
</div>
<script>
const hash = window.location.hash.substring(1);
const params = new URLSearchParams(hash);
const token = params.get('access_token');
if (token) {
    fetch('/save_token?token=' + encodeURIComponent(token))
        .then(() => {
            document.getElementById('msg').innerHTML = '<span class="ok">Успішно підключено</span><br><br>Вкладку можна закрити.';
            setTimeout(() => window.close(), 1500);
        });
} else {
    document.getElementById('msg').innerText = 'Помилка: токен не отримано.';
}
</script>
</body>
</html>"#
}

fn get_settings_html() -> &'static str {
    r#"<!DOCTYPE html>
<html lang="uk">
<head>
<meta charset="utf-8">
<title>CezheGame — Налаштування</title>
<meta name="viewport" content="width=device-width, initial-scale=1">
<style>
  :root {
    --bg: #141415;
    --card: #19191b;
    --raised: #232325;
    --border: #2e2e32;
    --border-focus: #484850;
    --text-primary: #ededed;
    --text-secondary: #a1a1a6;
    --text-muted: #85858b;
    --accent: #9146ff;
    --accent-hover: #772ce8;
    --btn-primary-bg: #ededed;
    --btn-primary-fg: #141415;
    --btn-primary-hover: #ffffff;
    --success: #4cc38a;
    --danger: #e5484d;
  }
  * { box-sizing: border-box; margin: 0; padding: 0; }
  body {
    background-color: var(--bg);
    color: var(--text-primary);
    font-family: -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, sans-serif;
    font-size: 14px;
    line-height: 1.5;
    padding: 24px 16px;
    -webkit-font-smoothing: antialiased;
  }
  .container {
    max-width: 640px;
    margin: 0 auto;
  }
  header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    margin-bottom: 20px;
    padding-bottom: 16px;
    border-bottom: 1px solid var(--border);
  }
  .title-group h1 {
    font-size: 18px;
    font-weight: 600;
    letter-spacing: -0.01em;
  }
  .title-group p {
    font-size: 13px;
    color: var(--text-muted);
  }
  .status-badge {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-size: 12px;
    color: var(--text-secondary);
    background: var(--card);
    border: 1px solid var(--border);
    padding: 4px 10px;
    border-radius: 6px;
  }
  .status-dot {
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: var(--success);
  }
  .tabs {
    display: flex;
    gap: 4px;
    background: var(--card);
    border: 1px solid var(--border);
    padding: 4px;
    border-radius: 8px;
    margin-bottom: 20px;
  }
  .tab-btn {
    flex: 1;
    background: transparent;
    border: none;
    color: var(--text-secondary);
    font-size: 13px;
    font-weight: 500;
    padding: 8px 12px;
    border-radius: 6px;
    cursor: pointer;
    transition: background 0.15s, color 0.15s;
    text-align: center;
  }
  .tab-btn.active {
    background: var(--raised);
    color: var(--text-primary);
  }
  .tab-content { display: none; }
  .tab-content.active { display: block; }

  .card {
    background: var(--card);
    border: 1px solid var(--border);
    border-radius: 10px;
    padding: 18px;
    margin-bottom: 16px;
  }
  .card-title {
    font-size: 14px;
    font-weight: 600;
    margin-bottom: 6px;
  }
  .card-desc {
    font-size: 12px;
    color: var(--text-muted);
    margin-bottom: 14px;
  }
  .form-row {
    display: flex;
    gap: 8px;
    margin-bottom: 12px;
  }
  input[type="text"] {
    flex: 1;
    background: var(--raised);
    border: 1px solid var(--border);
    color: var(--text-primary);
    font-family: inherit;
    font-size: 13px;
    padding: 8px 12px;
    border-radius: 6px;
    outline: none;
    transition: border-color 0.15s;
  }
  input[type="text"]:focus {
    border-color: var(--border-focus);
  }
  .btn {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 6px;
    font-family: inherit;
    font-size: 13px;
    font-weight: 500;
    padding: 8px 14px;
    border-radius: 6px;
    border: 1px solid transparent;
    cursor: pointer;
    transition: background 0.15s, color 0.15s;
    white-space: nowrap;
  }
  .btn-primary {
    background: var(--btn-primary-bg);
    color: var(--btn-primary-fg);
  }
  .btn-primary:hover {
    background: var(--btn-primary-hover);
  }
  .btn-secondary {
    background: var(--raised);
    border-color: var(--border);
    color: var(--text-primary);
  }
  .btn-secondary:hover {
    background: #2a2a2e;
  }
  .btn-danger {
    background: transparent;
    color: var(--danger);
    padding: 4px 8px;
    font-size: 12px;
  }
  .btn-danger:hover {
    background: rgba(229, 72, 77, 0.1);
  }
  .list-container {
    max-height: 280px;
    overflow-y: auto;
    border: 1px solid var(--border);
    border-radius: 6px;
    background: var(--raised);
  }
  .list-item {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 8px 12px;
    border-bottom: 1px solid rgba(255,255,255,0.04);
    font-size: 13px;
  }
  .list-item:last-child { border-bottom: none; }
  .list-item .left {
    display: flex;
    align-items: center;
    gap: 10px;
    overflow: hidden;
  }
  .list-item .exe {
    font-family: Consolas, monospace;
    font-size: 12px;
    color: var(--text-primary);
  }
  .list-item .arrow { color: var(--text-muted); font-size: 11px; }
  .list-item .game { color: var(--text-secondary); }
  .list-item .tag {
    font-size: 10px;
    background: rgba(255,255,255,0.06);
    color: var(--text-muted);
    padding: 2px 6px;
    border-radius: 4px;
  }

  .toggle-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 10px 0;
    border-bottom: 1px solid var(--border);
  }
  .toggle-row:last-child { border-bottom: none; }
  .toggle-label { font-size: 13px; }
  .toggle-desc { font-size: 12px; color: var(--text-muted); }
  input[type="checkbox"] {
    width: 16px;
    height: 16px;
    accent-color: var(--accent);
    cursor: pointer;
  }
  .search-results {
    margin-top: 12px;
    display: grid;
    gap: 8px;
    max-height: 320px;
    overflow-y: auto;
  }
  .cat-card {
    display: flex;
    align-items: center;
    justify-content: space-between;
    background: var(--raised);
    border: 1px solid var(--border);
    padding: 8px 12px;
    border-radius: 6px;
  }
  .cat-name { font-size: 13px; font-weight: 500; }
  .toast {
    position: fixed;
    bottom: 20px;
    right: 20px;
    background: var(--card);
    border: 1px solid var(--border);
    color: var(--text-primary);
    padding: 10px 16px;
    border-radius: 6px;
    font-size: 13px;
    display: none;
    box-shadow: 0 4px 16px rgba(0,0,0,0.4);
  }
</style>
</head>
<body>
<div class="container">
  <header>
    <div class="title-group">
      <h1>CezheGame</h1>
      <p id="subhead">Синхронізація гри з Twitch</p>
    </div>
    <div class="status-badge">
      <span class="status-dot"></span>
      <span id="headerStatus">Підключено</span>
    </div>
  </header>

  <div class="tabs">
    <button class="tab-btn active" onclick="switchTab('tab-mappings')">Зіставлення ігор</button>
    <button class="tab-btn" onclick="switchTab('tab-ignored')">Винятки</button>
    <button class="tab-btn" onclick="switchTab('tab-prefs')">Загальні</button>
    <button class="tab-btn" onclick="switchTab('tab-category')">Зміна категорії</button>
  </div>

  <!-- Tab 1: Mappings -->
  <div id="tab-mappings" class="tab-content active">
    <div class="card">
      <div class="card-title">Додати зіставлення гри</div>
      <div class="card-desc">Вкажіть назву файлу процесу (наприклад, cs2.exe) та точну категорію Twitch.</div>
      <div class="form-row">
        <input type="text" id="mapExe" placeholder="cs2.exe" style="max-width: 160px;">
        <input type="text" id="mapGame" placeholder="Counter-Strike 2">
        <button class="btn btn-primary" onclick="addMapping()">Додати</button>
      </div>
    </div>

    <div class="card">
      <div class="card-title">Збережені правила</div>
      <div class="list-container" id="mappingsList">
        <div style="padding: 16px; text-align: center; color: var(--text-muted);">Завантаження...</div>
      </div>
    </div>
  </div>

  <!-- Tab 2: Ignored -->
  <div id="tab-ignored" class="tab-content">
    <div class="card">
      <div class="card-title">Додати виняток (ігнорований процес)</div>
      <div class="card-desc">Процеси, які програма ігнорує і ніколи не вважає іграми (браузери, лаунчери, системні утиліти).</div>
      <div class="form-row">
        <input type="text" id="ignExe" placeholder="discord.exe">
        <button class="btn btn-primary" onclick="addIgnored()">Додати у винятки</button>
      </div>
    </div>

    <div class="card">
      <div class="card-title">Користувацькі винятки</div>
      <div class="list-container" id="ignoredList">
        <div style="padding: 16px; text-align: center; color: var(--text-muted);">Завантаження...</div>
      </div>
    </div>
  </div>

  <!-- Tab 3: Preferences -->
  <div id="tab-prefs" class="tab-content">
    <div class="card">
      <div class="card-title">Акаунт Twitch</div>
      <div style="display: flex; align-items: center; justify-content: space-between; margin-top: 10px;">
        <div>
          <div id="userDisplay" style="font-weight: 600; font-size: 15px;">—</div>
          <div style="font-size: 12px; color: var(--text-muted);">Підключений канал</div>
        </div>
        <button class="btn btn-secondary" onclick="reauthTwitch()">Перепідключити</button>
      </div>
    </div>

    <div class="card">
      <div class="card-title">Поведінка</div>
      <div class="toggle-row">
        <div>
          <div class="toggle-label">Автоматична зміна категорії</div>
          <div class="toggle-desc">Оновлювати категорію стріму під час виявлення гри</div>
        </div>
        <input type="checkbox" id="prefAutoSwitch" onchange="savePrefs()">
      </div>
      <div class="toggle-row">
        <div>
          <div class="toggle-label">Запускати разом із Windows</div>
          <div class="toggle-desc">Автоматичний старт у фоновому режимі системного трея</div>
        </div>
        <input type="checkbox" id="prefAutostart" onchange="savePrefs()">
      </div>
      <div class="toggle-row">
        <div>
          <div class="toggle-label">Повертати категорію при закритті гри</div>
          <div class="toggle-desc">Встановлювати дефолтну категорію, коли жодна гра не запущена</div>
        </div>
        <input type="checkbox" id="prefIdleFallback" onchange="savePrefs()">
      </div>
      <div class="toggle-row">
        <div>
          <div class="toggle-label">Встановлювати категорію при виході</div>
          <div class="toggle-desc">Повертати категорію за замовчуванням під час закриття CezheGame</div>
        </div>
        <input type="checkbox" id="prefExitFallback" onchange="savePrefs()">
      </div>
      <div style="margin-top: 14px;">
        <div style="font-size: 12px; color: var(--text-secondary); margin-bottom: 6px;">Дефолтна категорія:</div>
        <div class="form-row">
          <input type="text" id="prefIdleCategory" placeholder="Just Chatting">
          <button class="btn btn-secondary" onclick="savePrefs()">Зберегти</button>
        </div>
      </div>
    </div>
  </div>

  <!-- Tab 4: Manual Category -->
  <div id="tab-category" class="tab-content">
    <div class="card">
      <div class="card-title">Зміна категорії на Twitch вручну</div>
      <div class="card-desc">Введіть назву гри для пошуку та встановлення на стрімі.</div>
      <div class="form-row">
        <input type="text" id="catQuery" placeholder="Пошук гри (наприклад, Dota 2, Deadlock...)" oninput="debouncedSearch()">
      </div>
      <div class="search-results" id="searchResults"></div>
    </div>
  </div>
</div>

<div class="toast" id="toast"></div>

<script>
  let searchTimer = null;

  function switchTab(id) {
    document.querySelectorAll('.tab-btn').forEach(b => b.classList.remove('active'));
    document.querySelectorAll('.tab-content').forEach(c => c.classList.remove('active'));
    event.target.classList.add('active');
    document.getElementById(id).classList.add('active');
    if (window.location.hash !== '#' + id) {
      window.location.hash = '#' + id;
    }
  }

  function showToast(msg) {
    const t = document.getElementById('toast');
    t.innerText = msg;
    t.style.display = 'block';
    setTimeout(() => { t.style.display = 'none'; }, 2200);
  }

  async function loadState() {
    try {
      const res = await fetch('/api/state');
      const data = await res.json();
      document.getElementById('userDisplay').innerText = data.user_name || 'Не підключено';
      document.getElementById('headerStatus').innerText = data.user_name ? 'Підключено' : 'Потрібен вхід';
      document.getElementById('prefAutoSwitch').checked = !!data.auto_switch;
      document.getElementById('prefAutostart').checked = !!data.autostart;
      document.getElementById('prefIdleFallback').checked = !!data.idle_fallback;
      document.getElementById('prefExitFallback').checked = !!data.exit_fallback;
      document.getElementById('prefIdleCategory').value = data.idle_category || 'Just Chatting';
      document.getElementById('subhead').innerText = data.stream_title ? `Стрім: ${data.stream_title}` : 'Синхронізація гри з Twitch';
    } catch (e) {
      console.error(e);
    }
  }

  async function loadMappings() {
    try {
      const res = await fetch('/api/mappings');
      const data = await res.json();
      const list = document.getElementById('mappingsList');
      list.innerHTML = '';
      const userMaps = data.user_mappings || {};
      const allMaps = data.all_mappings || [];

      if (allMaps.length === 0) {
        list.innerHTML = '<div style="padding:16px; text-align:center; color:var(--text-muted);">Немає правил</div>';
        return;
      }

      allMaps.forEach(([exe, game, isUser]) => {
        const item = document.createElement('div');
        item.className = 'list-item';
        item.innerHTML = `
          <div class="left">
            <span class="exe">${exe}</span>
            <span class="arrow">→</span>
            <span class="game">${game}</span>
            ${isUser ? '<span class="tag">власне</span>' : ''}
          </div>
          ${isUser ? `<button class="btn btn-danger" onclick="deleteMapping('${exe}')">Видалити</button>` : ''}
        `;
        list.appendChild(item);
      });
    } catch (e) {
      console.error(e);
    }
  }

  async function addMapping() {
    const exe = document.getElementById('mapExe').value.trim();
    const game = document.getElementById('mapGame').value.trim();
    if (!exe || !game) return;
    await fetch('/api/mappings', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ exe, game })
    });
    document.getElementById('mapExe').value = '';
    document.getElementById('mapGame').value = '';
    loadMappings();
    showToast('Правило збережено');
  }

  async function deleteMapping(exe) {
    await fetch('/api/mappings/delete', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ exe })
    });
    loadMappings();
    showToast('Правило видалено');
  }

  async function loadIgnored() {
    try {
      const res = await fetch('/api/ignored');
      const data = await res.json();
      const list = document.getElementById('ignoredList');
      list.innerHTML = '';
      if (!data || data.length === 0) {
        list.innerHTML = '<div style="padding:16px; text-align:center; color:var(--text-muted);">Немає користувацьких винятків</div>';
        return;
      }
      data.forEach(exe => {
        const item = document.createElement('div');
        item.className = 'list-item';
        item.innerHTML = `
          <span class="exe">${exe}</span>
          <button class="btn btn-danger" onclick="deleteIgnored('${exe}')">Видалити</button>
        `;
        list.appendChild(item);
      });
    } catch (e) {
      console.error(e);
    }
  }

  async function addIgnored() {
    const exe = document.getElementById('ignExe').value.trim();
    if (!exe) return;
    await fetch('/api/ignored', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ exe })
    });
    document.getElementById('ignExe').value = '';
    loadIgnored();
    showToast('Виняток додано');
  }

  async function deleteIgnored(exe) {
    await fetch('/api/ignored/delete', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ exe })
    });
    loadIgnored();
    showToast('Виняток видалено');
  }

  async function savePrefs() {
    const auto_switch = document.getElementById('prefAutoSwitch').checked;
    const autostart = document.getElementById('prefAutostart').checked;
    const idle_fallback = document.getElementById('prefIdleFallback').checked;
    const exit_fallback = document.getElementById('prefExitFallback').checked;
    const idle_category = document.getElementById('prefIdleCategory').value.trim();

    await fetch('/api/config', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ auto_switch, autostart, idle_fallback, exit_fallback, idle_category })
    });
    showToast('Налаштування збережено');
  }

  function debouncedSearch() {
    clearTimeout(searchTimer);
    searchTimer = setTimeout(performSearch, 300);
  }

  async function performSearch() {
    const q = document.getElementById('catQuery').value.trim();
    const container = document.getElementById('searchResults');
    if (!q) {
      container.innerHTML = '';
      return;
    }
    const res = await fetch('/api/search?q=' + encodeURIComponent(q));
    const items = await res.json();
    container.innerHTML = '';
    if (!items || items.length === 0) {
      container.innerHTML = '<div style="color:var(--text-muted); padding:10px;">Нічого не знайдено</div>';
      return;
    }
    items.forEach(it => {
      const card = document.createElement('div');
      card.className = 'cat-card';
      card.innerHTML = `
        <div class="cat-name">${it.name}</div>
        <button class="btn btn-primary" onclick="setCategory('${it.id}', '${escapeHtml(it.name)}')">Встановити на стрімі</button>
      `;
      container.appendChild(card);
    });
  }

  function escapeHtml(s) {
    return s.replace(/'/g, "\\'");
  }

  async function setCategory(id, name) {
    const res = await fetch('/api/set_category', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ id, name })
    });
    const data = await res.json();
    if (data.ok) {
      showToast(`Категорію змінено на: ${name}`);
      loadState();
    } else {
      alert('Помилка: ' + (data.error || 'не вдалося оновити категорію'));
    }
  }

  function reauthTwitch() {
    window.location.href = 'https://id.twitch.tv/oauth2/authorize?client_id=9tru5t2mtux9kuet6dajqgvb0cs3vs&redirect_uri=http://localhost:17543/callback&response_type=token&scope=channel:manage:broadcast+user:read:broadcast+channel:read:subscriptions';
  }

  window.onload = () => {
    loadState();
    loadMappings();
    loadIgnored();
    if (window.location.hash) {
      const tabId = window.location.hash.substring(1);
      const tabBtn = Array.from(document.querySelectorAll('.tab-btn')).find(b => b.getAttribute('onclick').includes(tabId));
      if (tabBtn) tabBtn.click();
    }
  };
</script>
</body>
</html>"#
}
