use crate::providers::AppConfig;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use std::time::Duration;

const REPO: &str = "Krlooo/QuotaBar";
const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateNotice {
    pub version: String,
    pub notes: String,
}

#[derive(Deserialize)]
struct GhRelease {
    tag_name: String,
    body: Option<String>,
    assets: Vec<GhAsset>,
}

#[derive(Deserialize)]
struct GhAsset {
    name: String,
    browser_download_url: String,
}

fn notice_path() -> Option<PathBuf> {
    Some(AppConfig::config_path().parent()?.join("just_updated.json"))
}

/// Reads and deletes the one-shot update notice created before self-restarting.
pub fn take_update_notice() -> Option<UpdateNotice> {
    let path = notice_path()?;
    let raw = fs::read_to_string(&path).ok()?;
    let _ = fs::remove_file(&path);
    serde_json::from_str::<UpdateNotice>(&raw).ok()
}

fn parse_semver(tag: &str) -> Option<(u32, u32, u32)> {
    let clean = tag.trim().trim_start_matches('v').trim_start_matches('V');
    let core = clean.split('-').next()?;
    let mut parts = core.split('.');
    let major = parts.next()?.parse().ok()?;
    let minor = parts.next().unwrap_or("0").parse().ok()?;
    let patch = parts.next().unwrap_or("0").parse().ok()?;
    Some((major, minor, patch))
}

fn is_newer(remote_tag: &str, current: &str) -> bool {
    match (parse_semver(remote_tag), parse_semver(current)) {
        (Some(r), Some(c)) => r > c,
        _ => false,
    }
}

fn summarize_notes(body: Option<&str>) -> String {
    let Some(raw) = body else {
        return "Mejoras de rendimiento y estabilidad.".into();
    };
    let mut lines: Vec<String> = Vec::new();
    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with("<!--") {
            continue;
        }
        let cleaned = trimmed
            .trim_start_matches("- ")
            .trim_start_matches("* ")
            .replace("**", "")
            .replace('`', "");
        if !cleaned.is_empty() {
            lines.push(format!("• {cleaned}"));
        }
        if lines.len() >= 3 {
            break;
        }
    }
    if lines.is_empty() {
        "Nueva versión instalada automáticamente.".into()
    } else {
        let joined = lines.join("\n");
        if joined.chars().count() > 220 {
            let cut: String = joined.chars().take(217).collect();
            format!("{cut}…")
        } else {
            joined
        }
    }
}

/// Checks GitHub Releases for a newer version. If found, downloads `status-notch.exe`,
/// writes `just_updated.json`, schedules silent replacement + relaunch, and returns `true`
/// so the caller can exit cleanly.
pub fn check_and_apply_update() -> bool {
    let url = format!("https://api.github.com/repos/{REPO}/releases/latest");
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(20)))
        .http_status_as_error(false)
        .build()
        .into();

    let Ok(mut resp) = agent
        .get(&url)
        .header("User-Agent", format!("QuotaBar/{CURRENT_VERSION}"))
        .header("Accept", "application/vnd.github+json")
        .call()
    else {
        return false;
    };
    if resp.status().as_u16() != 200 {
        return false;
    }
    let Ok(body) = resp.body_mut().read_to_string() else {
        return false;
    };
    let Ok(release) = serde_json::from_str::<GhRelease>(&body) else {
        return false;
    };

    if !is_newer(&release.tag_name, CURRENT_VERSION) {
        return false;
    }

    let Some(asset) = release
        .assets
        .iter()
        .find(|a| a.name.eq_ignore_ascii_case("quotabar.exe"))
    else {
        return false;
    };

    let Ok(current_exe) = std::env::current_exe() else {
        return false;
    };
    let Some(parent_dir) = current_exe.parent() else {
        return false;
    };
    let staging_exe = parent_dir.join("quotabar.new.exe");

    let Ok(mut dl) = agent
        .get(&asset.browser_download_url)
        .header("User-Agent", format!("QuotaBar/{CURRENT_VERSION}"))
        .call()
    else {
        return false;
    };
    if dl.status().as_u16() >= 400 {
        return false;
    }
    let Ok(bytes) = dl.body_mut().with_config().limit(25 * 1024 * 1024).read_to_vec() else {
        return false;
    };
    if bytes.len() < 100_000 {
        return false;
    }
    if fs::write(&staging_exe, &bytes).is_err() {
        return false;
    }

    if let Some(np) = notice_path() {
        if let Some(p) = np.parent() {
            let _ = fs::create_dir_all(p);
        }
        let notice = UpdateNotice {
            version: release.tag_name.trim_start_matches('v').to_string(),
            notes: summarize_notes(release.body.as_deref()),
        };
        if let Ok(json) = serde_json::to_string(&notice) {
            let _ = fs::write(np, json);
        }
    }

    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        use std::process::Command;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;

        let cur = current_exe.display().to_string();
        let stg = staging_exe.display().to_string();
        // Wait for current process to exit, replace binary, re-register version, and relaunch.
        let script = format!(
            "ping 127.0.0.1 -n 3 > nul & move /Y \"{stg}\" \"{cur}\" > nul & \"{cur}\" --install & start \"\" \"{cur}\""
        );
        if Command::new("cmd")
            .args(["/C", &script])
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .is_ok()
        {
            return true;
        }
    }

    false
}
