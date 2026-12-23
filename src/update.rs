//! Self-update from the public GitHub releases of RustWA.

use std::io::Read;
use std::path::{Path, PathBuf};

pub const REPO: &str = "marcofasi164-ops/rustwa";
pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Clone, Debug)]
pub struct UpdateInfo {
    pub version: String,
    pub url: String,
    pub file_name: String,
}

/// Compare two dotted numeric versions. Returns true when `candidate` is newer.
pub fn is_newer(candidate: &str, current: &str) -> bool {
    let parse = |v: &str| -> Vec<u64> {
        v.trim()
            .trim_start_matches('v')
            .split(|c: char| c == '.' || c == '-' || c == '+')
            .take(3)
            .map(|part| part.parse::<u64>().unwrap_or(0))
            .collect()
    };
    let a = parse(candidate);
    let b = parse(current);
    for i in 0..3 {
        let x = a.get(i).copied().unwrap_or(0);
        let y = b.get(i).copied().unwrap_or(0);
        if x != y {
            return x > y;
        }
    }
    false
}

fn asset_extension() -> &'static str {
    if cfg!(target_os = "windows") {
        "rustwa.exe"
    } else {
        ".deb"
    }
}

/// Ask the GitHub API for the newest published release.
pub fn check_latest() -> Result<Option<UpdateInfo>, String> {
    let url = format!("https://api.github.com/repos/{REPO}/releases/latest");
    let mut response = ureq::get(&url)
        .header("User-Agent", "RustWA-updater")
        .header("Accept", "application/vnd.github+json")
        .call()
        .map_err(|e| e.to_string())?;
    let body = response
        .body_mut()
        .with_config()
        .limit(256 * 1024)
        .read_to_vec()
        .map_err(|e| e.to_string())?;
    let json: serde_json::Value =
        serde_json::from_slice(&body).map_err(|e| format!("Invalid release response: {e}"))?;
    let tag = json
        .get("tag_name")
        .and_then(|v| v.as_str())
        .unwrap_or_default()
        .trim()
        .trim_start_matches('v')
        .to_string();
    if tag.is_empty() || !is_newer(&tag, CURRENT_VERSION) {
        return Ok(None);
    }
    let want = asset_extension();
    let mut chosen: Option<(String, String)> = None;
    if let Some(assets) = json.get("assets").and_then(|v| v.as_array()) {
        for asset in assets {
            let name = asset
                .get("name")
                .and_then(|v| v.as_str())
                .unwrap_or_default()
                .to_string();
            let url = asset
                .get("browser_download_url")
                .and_then(|v| v.as_str())
                .unwrap_or_default()
                .to_string();
            if url.is_empty() || name.is_empty() {
                continue;
            }
            let matches = if want == "rustwa.exe" {
                name.eq_ignore_ascii_case("rustwa.exe")
            } else {
                name.ends_with(want)
            };
            if matches {
                chosen = Some((name, url));
                break;
            }
        }
    }
    let Some((file_name, url)) = chosen else {
        return Err(format!(
            "Release v{tag} has no download for this system ({want})"
        ));
    };
    Ok(Some(UpdateInfo {
        version: tag,
        url,
        file_name,
    }))
}

/// Download a URL into `dest`.
pub fn download(url: &str, dest: &Path) -> Result<(), String> {
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let mut response = ureq::get(url)
        .header("User-Agent", "RustWA-updater")
        .call()
        .map_err(|e| e.to_string())?;
    let mut out = std::fs::File::create(dest).map_err(|e| e.to_string())?;
    let mut reader = response.body_mut().as_reader();
    std::io::copy(&mut reader, &mut out).map_err(|e| e.to_string())?;
    Ok(())
}

/// Where a downloaded update is staged before installation.
pub fn staged_path(data_dir: &Path, info: &UpdateInfo) -> PathBuf {
    data_dir.join("updates").join(&info.file_name)
}

impl UpdateInfo {
    /// Path of the staged installer for this update.
    pub fn staged(&self, data_dir: &Path) -> PathBuf {
        staged_path(data_dir, self)
    }
}

/// Path used to stage the new Windows executable while the app is running.
pub fn pending_exe(data_dir: &Path) -> PathBuf {
    data_dir.join("updates").join("rustwa.new.exe")
}

#[cfg(target_os = "windows")]
pub fn supports_self_replace() -> bool {
    true
}

#[cfg(not(target_os = "windows"))]
pub fn supports_self_replace() -> bool {
    false
}

/// Move `from` over `to`, replacing it.
fn replace_file(from: &Path, to: &Path) -> std::io::Result<()> {
    if to.exists() {
        let _ = std::fs::remove_file(to);
    }
    if std::fs::rename(from, to).is_ok() {
        return Ok(());
    }
    std::fs::copy(from, to)?;
    let _ = std::fs::remove_file(from);
    Ok(())
}

/// On Windows: if a previous session staged `rustwa.new.exe`, swap it in now.
/// Runs before the UI starts. Returns true when a new binary was installed.
pub fn apply_pending_exe(data_dir: &Path) -> bool {
    if !supports_self_replace() {
        return false;
    }
    let staged = pending_exe(data_dir);
    if !staged.exists() {
        return false;
    }
    let Ok(current) = std::env::current_exe() else {
        return false;
    };
    let backup = current.with_extension("old.exe");
    // A running executable can be renamed on Windows, so move it out of the way first.
    if backup.exists() {
        let _ = std::fs::remove_file(&backup);
    }
    if std::fs::rename(&current, &backup).is_err() {
        return false;
    }
    match replace_file(&staged, &current) {
        Ok(()) => {
            let _ = std::fs::remove_file(&backup);
            true
        }
        Err(_) => {
            // Roll back so the app still starts.
            let _ = std::fs::rename(&backup, &current);
            false
        }
    }
}

/// Prepare a restart so the staged executable is installed on next launch.
pub fn restart_app(data_dir: &Path) -> bool {
    let staged = pending_exe(data_dir);
    if !staged.exists() {
        return false;
    }
    let Ok(current) = std::env::current_exe() else {
        return false;
    };
    let backup = current.with_extension("old.exe");
    if backup.exists() {
        let _ = std::fs::remove_file(&backup);
    }
    if std::fs::rename(&current, &backup).is_err() {
        return false;
    }
    if replace_file(&staged, &current).is_err() {
        let _ = std::fs::rename(&backup, &current);
        return false;
    }
    let exe = if current.exists() { current } else { backup };
    let _ = std::process::Command::new(exe).spawn();
    true
}

/// Read at most 1 byte to make sure the reader import is used on all platforms.
#[allow(dead_code)]
fn _touch_reader<R: Read>(_r: R) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_comparison() {
        assert!(is_newer("0.2.0", "0.1.0"));
        assert!(is_newer("v1.0.0", "0.9.9"));
        assert!(!is_newer("0.1.0", "0.1.0"));
        assert!(!is_newer("0.1.0", "0.2.0"));
        assert!(is_newer("0.10.0", "0.9.0"));
    }
}
