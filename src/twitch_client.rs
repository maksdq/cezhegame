use reqwest::blocking::Client;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use std::time::Duration;

pub const DEFAULT_CLIENT_ID: &str = "9tru5t2mtux9kuet6dajqgvb0cs3vs";
pub const REDIRECT_PORT: u16 = 17543;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TwitchConfig {
    pub client_id: String,
    pub access_token: String,
    pub user_id: String,
    pub user_login: String,
    pub display_name: String,
    pub auto_switch_enabled: bool,
    pub idle_category: String,
    pub idle_fallback_enabled: bool,
    pub exit_fallback_enabled: bool,
    #[serde(default = "default_true")]
    pub auto_update: bool,
}

fn default_true() -> bool {
    true
}

impl Default for TwitchConfig {
    fn default() -> Self {
        Self {
            client_id: DEFAULT_CLIENT_ID.into(),
            access_token: String::new(),
            user_id: String::new(),
            user_login: String::new(),
            display_name: String::new(),
            auto_switch_enabled: true,
            idle_category: "Just Chatting".into(),
            idle_fallback_enabled: false,
            exit_fallback_enabled: false,
            auto_update: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CategoryItem {
    pub id: String,
    pub name: String,
    pub box_art_url: Option<String>,
}

#[derive(Debug, Deserialize)]
struct ValidateResponse {
    user_id: Option<String>,
    login: Option<String>,
}

#[derive(Debug, Deserialize)]
struct HelixUsersResponse {
    data: Vec<HelixUser>,
}

#[derive(Debug, Deserialize)]
struct HelixUser {
    id: String,
    login: String,
    display_name: String,
}

#[derive(Debug, Deserialize)]
struct HelixChannelResponse {
    data: Vec<HelixChannel>,
}

#[derive(Debug, Deserialize)]
struct HelixChannel {
    title: String,
    game_name: String,
}

#[derive(Debug, Deserialize)]
struct HelixSearchCategories {
    data: Vec<CategoryItem>,
}

#[derive(Clone)]
pub struct TwitchClient {
    pub config: TwitchConfig,
    data_dir: PathBuf,
    client: Client,
}

impl TwitchClient {
    pub fn new(data_dir: PathBuf) -> Self {
        let client = Client::builder()
            .timeout(Duration::from_secs(10))
            .build()
            .unwrap_or_else(|_| Client::new());

        let mut tc = Self {
            config: TwitchConfig::default(),
            data_dir,
            client,
        };
        tc.load_config();
        tc
    }

    pub fn load_config(&mut self) {
        let cfg_path = self.data_dir.join("config.json");
        if let Ok(content) = fs::read_to_string(&cfg_path) {
            if let Ok(loaded) = serde_json::from_str::<TwitchConfig>(&content) {
                self.config = loaded;
            }
        }
    }

    pub fn save_config(&self) {
        let _ = fs::create_dir_all(&self.data_dir);
        let cfg_path = self.data_dir.join("config.json");
        if let Ok(json) = serde_json::to_string_pretty(&self.config) {
            let _ = fs::write(cfg_path, json);
        }
    }

    pub fn is_logged_in(&self) -> bool {
        !self.config.access_token.is_empty() && !self.config.user_id.is_empty()
    }

    pub fn login_with_token(&mut self, token_or_url: &str) -> Result<String, String> {
        let mut token = token_or_url.trim().to_string();
        if token.contains("access_token=") {
            if let Some(pos) = token.find("access_token=") {
                let sub = &token[pos + 13..];
                token = sub.split('&').next().unwrap_or(sub).to_string();
            }
        }

        if token.is_empty() {
            return Err("Порожній токен".into());
        }

        // Validate
        let resp = self.client.get("https://id.twitch.tv/oauth2/validate")
            .header("Authorization", format!("OAuth {}", token))
            .send()
            .map_err(|e| format!("Помилка запиту: {}", e))?;

        if !resp.status().is_success() {
            return Err("Недійсний токен Twitch".into());
        }

        let _val: ValidateResponse = resp.json().map_err(|e| format!("Помилка відповіді: {}", e))?;

        // Get user info
        let user_resp = self.client.get("https://api.twitch.tv/helix/users")
            .header("Authorization", format!("Bearer {}", token))
            .header("Client-Id", &self.config.client_id)
            .send()
            .map_err(|e| format!("Помилка отримання даних користувача: {}", e))?;

        let user_data: HelixUsersResponse = user_resp.json().map_err(|e| format!("Помилка розбору користувача: {}", e))?;
        let user = user_data.data.into_iter().next().ok_or("Користувача не знайдено")?;

        self.config.access_token = token;
        self.config.user_id = user.id;
        self.config.user_login = user.login;
        self.config.display_name = user.display_name.clone();
        self.save_config();

        Ok(user.display_name)
    }

    pub fn get_channel_info(&self) -> Result<(String, String), String> {
        if !self.is_logged_in() {
            return Err("Не авторизовано".into());
        }

        let url = format!("https://api.twitch.tv/helix/channels?broadcaster_id={}", self.config.user_id);
        let resp = self.client.get(&url)
            .header("Authorization", format!("Bearer {}", self.config.access_token))
            .header("Client-Id", &self.config.client_id)
            .send()
            .map_err(|e| format!("Помилка запиту: {}", e))?;

        if !resp.status().is_success() {
            return Err(format!("Помилка Twitch API: {}", resp.status()));
        }

        let ch: HelixChannelResponse = resp.json().map_err(|e| format!("Помилка розбору: {}", e))?;
        let info = ch.data.into_iter().next().ok_or("Дані каналу відсутні")?;
        Ok((info.title, info.game_name))
    }

    pub fn update_category(&self, category_id: &str) -> Result<(), String> {
        if !self.is_logged_in() {
            return Err("Не авторизовано".into());
        }

        let url = format!("https://api.twitch.tv/helix/channels?broadcaster_id={}", self.config.user_id);
        let body = serde_json::json!({ "game_id": category_id });

        let resp = self.client.patch(&url)
            .header("Authorization", format!("Bearer {}", self.config.access_token))
            .header("Client-Id", &self.config.client_id)
            .json(&body)
            .send()
            .map_err(|e| format!("Помилка оновлення: {}", e))?;

        if resp.status().is_success() {
            Ok(())
        } else {
            let status = resp.status();
            let text = resp.text().unwrap_or_default();
            Err(format!("Помилка {}: {}", status, text))
        }
    }

    pub fn search_categories(&self, query: &str) -> Vec<CategoryItem> {
        if !self.is_logged_in() || query.trim().is_empty() {
            return Vec::new();
        }

        let url = format!("https://api.twitch.tv/helix/search/categories?query={}", urlencoding::encode(query));
        let resp = match self.client.get(&url)
            .header("Authorization", format!("Bearer {}", self.config.access_token))
            .header("Client-Id", &self.config.client_id)
            .send() {
            Ok(r) => r,
            Err(_) => return Vec::new(),
        };

        if let Ok(res) = resp.json::<HelixSearchCategories>() {
            res.data
        } else {
            Vec::new()
        }
    }

    pub fn get_category_by_name(&self, name: &str) -> Option<(String, String)> {
        if !self.is_logged_in() || name.trim().is_empty() {
            return None;
        }

        let url = format!("https://api.twitch.tv/helix/games?name={}", urlencoding::encode(name));
        let resp = self.client.get(&url)
            .header("Authorization", format!("Bearer {}", self.config.access_token))
            .header("Client-Id", &self.config.client_id)
            .send().ok()?;

        if let Ok(res) = resp.json::<HelixSearchCategories>() {
            res.data.into_iter().next().map(|c| (c.id, c.name))
        } else {
            None
        }
    }

    pub fn get_oauth_url(&self) -> String {
        format!(
            "https://id.twitch.tv/oauth2/authorize?client_id={}&redirect_uri=http://localhost:{}/callback&response_type=token&scope=channel:manage:broadcast+user:read:broadcast+channel:read:subscriptions",
            self.config.client_id, REDIRECT_PORT
        )
    }

    pub fn open_oauth_browser(&self) {
        let auth_url = self.get_oauth_url();
        let _ = webbrowser::open(&auth_url);
    }
}
