//! Self-updater: checks GitHub Releases for a newer `cezhegame-vX.Y.Z` tag,
//! downloads `cezhegame.exe`, verifies its SHA-256 and swaps the running binary.

use reqwest::blocking::Client;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::PathBuf;
use std::time::Duration;

pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const RELEASES_PAGE: &str = "https://github.com/maksdq/cezhegame/releases";

const RELEASES_API: &str = "https://api.github.com/repos/maksdq/cezhegame/releases?per_page=20";
const FALLBACK_VERSION_URL: &str = "https://cezhebot.maksde.tech/updates/version.json";
const ASSET_NAME: &str = "cezhegame.exe";
const SHA_ASSET_NAME: &str = "cezhegame.exe.sha256";
const MIN_EXE_SIZE: u64 = 500_000;

#[derive(Debug, Clone)]
pub struct ReleaseInfo {
    pub version: String,
    pub changelog: String,
    pub download_url: String,
    pub sha256_url: Option<String>,
    pub size: u64,
}

#[derive(Debug, Clone, Default)]
pub enum UpdateStatus {
    #[default]
    Idle,
    Checking,
    UpToDate,
    Available(ReleaseInfo),
    Downloading { done: u64, total: u64 },
    Installing,
    Error(String),
}

#[derive(Deserialize)]
struct GhAsset {
    name: String,
    browser_download_url: String,
    #[serde(default)]
    size: u64,
}

#[derive(Deserialize)]
struct GhRelease {
    tag_name: String,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    body: Option<String>,
    #[serde(default)]
    assets: Vec<GhAsset>,
}

fn http_client(timeout_secs: u64) -> Client {
    Client::builder()
        .user_agent(format!("CezheGame/{}", CURRENT_VERSION))
        .timeout(Duration::from_secs(timeout_secs))
        .build()
        .unwrap_or_else(|_| Client::new())
}

fn parse_version(v: &str) -> Vec<u32> {
    v.trim()
        .trim_start_matches(['v', 'V'])
        .split('.')
        .map(|p| {
            p.chars()
                .take_while(|c| c.is_ascii_digit())
                .collect::<String>()
                .parse()
                .unwrap_or(0)
        })
        .collect()
}

fn cmp_versions(a: &[u32], b: &[u32]) -> std::cmp::Ordering {
    let len = a.len().max(b.len());
    for i in 0..len {
        let x = a.get(i).copied().unwrap_or(0);
        let y = b.get(i).copied().unwrap_or(0);
        if x != y {
            return x.cmp(&y);
        }
    }
    std::cmp::Ordering::Equal
}

pub fn is_newer(remote: &str, local: &str) -> bool {
    cmp_versions(&parse_version(remote), &parse_version(local)) == std::cmp::Ordering::Greater
}

#[derive(Deserialize)]
struct FallbackVersionJson {
    version: String,
    download_url: String,
    #[serde(default)]
    sha256_url: Option<String>,
    #[serde(default)]
    changelog: String,
    #[serde(default)]
    size: u64,
}

fn fetch_fallback_version() -> Result<Option<ReleaseInfo>, String> {
    let resp = http_client(10)
        .get(FALLBACK_VERSION_URL)
        .send()
        .map_err(|e| format!("Не вдалося підключитися до сервера оновлень: {}", e))?;

    if !resp.status().is_success() {
        return Err(format!("Сервер оновлень повернув: {}", resp.status()));
    }

    let v: FallbackVersionJson = resp
        .json()
        .map_err(|e| format!("Некоректний формат version.json: {}", e))?;

    if v.version.trim().is_empty() || v.download_url.trim().is_empty() {
        return Ok(None);
    }

    Ok(Some(ReleaseInfo {
        version: v.version.trim().trim_start_matches('v').to_string(),
        changelog: v.changelog.trim().to_string(),
        download_url: v.download_url,
        sha256_url: v.sha256_url,
        size: v.size,
    }))
}

/// Returns the highest published (non-draft, non-prerelease) CezheGame release, if any.
pub fn fetch_latest_release() -> Result<Option<ReleaseInfo>, String> {
    match fetch_latest_from_github() {
        Ok(Some(info)) => Ok(Some(info)),
        Ok(None) => fetch_fallback_version().or(Ok(None)),
        Err(gh_err) => fetch_fallback_version().map_err(|_| gh_err),
    }
}

fn fetch_latest_from_github() -> Result<Option<ReleaseInfo>, String> {
    let resp = http_client(15)
        .get(RELEASES_API)
        .header("Accept", "application/vnd.github+json")
        .send()
        .map_err(|e| format!("Не вдалося підключитися до GitHub: {}", e))?;

    if !resp.status().is_success() {
        return Err(format!("GitHub повернув помилку: {}", resp.status()));
    }

    let releases: Vec<GhRelease> = resp
        .json()
        .map_err(|e| format!("Некоректна відповідь GitHub: {}", e))?;

    let mut best: Option<(Vec<u32>, ReleaseInfo)> = None;
    for r in releases {
        if r.draft || r.prerelease {
            continue;
        }
        let raw_tag = r.tag_name.trim();
        let version = raw_tag
            .strip_prefix("cezhegame-v")
            .or_else(|| raw_tag.strip_prefix('v'))
            .or_else(|| raw_tag.strip_prefix('V'))
            .unwrap_or(raw_tag);
        if !version.chars().next().map(|c| c.is_ascii_digit()).unwrap_or(false) {
            continue;
        }
        let Some(exe_asset) = r.assets.iter().find(|a| a.name == ASSET_NAME) else {
            continue;
        };
        let sha256_url = r
            .assets
            .iter()
            .find(|a| a.name == SHA_ASSET_NAME)
            .map(|a| a.browser_download_url.clone());

        let parsed = parse_version(version);
        let is_better = match &best {
            Some((cur, _)) => cmp_versions(&parsed, cur) == std::cmp::Ordering::Greater,
            None => true,
        };
        if is_better {
            best = Some((
                parsed,
                ReleaseInfo {
                    version: version.to_string(),
                    changelog: r.body.unwrap_or_default().trim().to_string(),
                    download_url: exe_asset.browser_download_url.clone(),
                    sha256_url,
                    size: exe_asset.size,
                },
            ));
        }
    }

    Ok(best.map(|(_, info)| info))
}

fn sibling(exe: &std::path::Path, suffix: &str) -> PathBuf {
    let name = exe
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "cezhegame.exe".into());
    exe.with_file_name(format!("{}.{}", name, suffix))
}

/// Removes leftovers of a previous update. Call once on startup.
pub fn cleanup_old_files() {
    if let Ok(exe) = std::env::current_exe() {
        let _ = fs::remove_file(sibling(&exe, "old"));
        let _ = fs::remove_file(sibling(&exe, "new"));
    }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{:02x}", b)).collect()
}

fn download_to(
    info: &ReleaseInfo,
    path: &std::path::Path,
    on_progress: &mut dyn FnMut(u64, u64),
) -> Result<(), String> {
    let mut resp = http_client(900)
        .get(&info.download_url)
        .send()
        .map_err(|e| format!("Помилка завантаження: {}", e))?;
    if !resp.status().is_success() {
        return Err(format!("Сервер повернув помилку: {}", resp.status()));
    }

    let total = resp.content_length().unwrap_or(info.size);
    let mut file = File::create(path).map_err(|e| {
        format!(
            "Не вдалося створити файл оновлення (потрібен доступ на запис до папки програми): {}",
            e
        )
    })?;

    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 64 * 1024];
    let mut done: u64 = 0;
    let mut magic = [0u8; 2];
    loop {
        let n = resp
            .read(&mut buf)
            .map_err(|e| format!("Обрив завантаження: {}", e))?;
        if n == 0 {
            break;
        }
        if done == 0 && n >= 2 {
            magic.copy_from_slice(&buf[..2]);
        }
        file.write_all(&buf[..n])
            .map_err(|e| format!("Помилка запису файлу: {}", e))?;
        hasher.update(&buf[..n]);
        done += n as u64;
        on_progress(done, total);
    }
    file.flush().map_err(|e| e.to_string())?;
    drop(file);

    if done < MIN_EXE_SIZE || &magic != b"MZ" {
        return Err("Завантажений файл пошкоджений".into());
    }

    if let Some(sha_url) = &info.sha256_url {
        let text = http_client(30)
            .get(sha_url)
            .send()
            .and_then(|r| r.text())
            .map_err(|e| format!("Не вдалося отримати контрольну суму: {}", e))?;
        let expected = text
            .split_whitespace()
            .next()
            .unwrap_or("")
            .to_ascii_lowercase();
        let actual = hex(&hasher.finalize());
        if expected != actual {
            return Err("Контрольна сума не збігається, оновлення скасовано".into());
        }
    }

    Ok(())
}

/// Downloads the release and swaps it in place of the running executable.
/// Returns the path of the (new) executable to launch.
pub fn download_and_install(
    info: &ReleaseInfo,
    on_progress: &mut dyn FnMut(u64, u64),
) -> Result<PathBuf, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let new_path = sibling(&exe, "new");
    let old_path = sibling(&exe, "old");

    if let Err(e) = download_to(info, &new_path, on_progress) {
        let _ = fs::remove_file(&new_path);
        return Err(e);
    }

    // A running exe cannot be overwritten on Windows, but it can be renamed.
    let _ = fs::remove_file(&old_path);
    if let Err(e) = fs::rename(&exe, &old_path) {
        let _ = fs::remove_file(&new_path);
        return Err(format!(
            "Не вдалося замінити файл програми (потрібен доступ на запис до папки): {}",
            e
        ));
    }
    if let Err(e) = fs::rename(&new_path, &exe) {
        let _ = fs::rename(&old_path, &exe);
        let _ = fs::remove_file(&new_path);
        return Err(format!("Не вдалося встановити оновлення: {}", e));
    }

    Ok(exe)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_comparison() {
        assert!(is_newer("1.0.1", "1.0.0"));
        assert!(is_newer("v1.10.0", "1.9.9"));
        assert!(is_newer("2.0", "1.9.9"));
        assert!(!is_newer("1.0.0", "1.0.0"));
        assert!(!is_newer("1.0", "1.0.0"));
        assert!(!is_newer("0.9.9", "1.0.0"));
    }
}
