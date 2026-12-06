use serde::Deserialize;
use std::process::Command;
use std::sync::OnceLock;
use std::time::Duration;

#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;

#[cfg(target_os = "windows")]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

const DATA_URL: &str = "https://hayahora.futbol/estado/data.json";
pub const WEB_URL: &str = "https://hayahora.futbol/";

#[derive(Debug, Clone, Default)]
pub struct LaLigaStatus {
    pub checked: bool,
    pub blocked: bool,
    #[allow(dead_code)]
    pub blocked_entries: usize,
    pub warp_installed: bool,
    pub warp_connected: bool,
}

#[derive(Deserialize)]
struct HayAhoraRoot {
    data: Vec<HayAhoraEntry>,
}

#[derive(Deserialize)]
struct HayAhoraEntry {
    #[serde(rename = "stateChanges", default)]
    state_changes: Vec<StateChange>,
}

#[derive(Deserialize)]
struct StateChange {
    state: bool,
}

static WARP_BIN: OnceLock<Option<String>> = OnceLock::new();

fn find_warp_cli() -> Option<&'static str> {
    WARP_BIN
        .get_or_init(|| {
            let candidates = [
                "warp-cli",
                r"C:\Program Files\Cloudflare\Cloudflare WARP\warp-cli.exe",
            ];
            for c in candidates {
                let mut cmd = Command::new(c);
                cmd.arg("--version");
                #[cfg(target_os = "windows")]
                cmd.creation_flags(CREATE_NO_WINDOW);
                if cmd.output().is_ok_and(|o| o.status.success()) {
                    return Some(c.to_string());
                }
            }
            None
        })
        .as_deref()
}

pub fn check_warp_status() -> (bool, bool) {
    let Some(bin) = find_warp_cli() else {
        return (false, false);
    };
    let mut cmd = Command::new(bin);
    cmd.arg("status");
    #[cfg(target_os = "windows")]
    cmd.creation_flags(CREATE_NO_WINDOW);
    let Ok(out) = cmd.output() else {
        return (true, false);
    };
    let txt = String::from_utf8_lossy(&out.stdout).to_ascii_lowercase();
    let connected = txt
        .lines()
        .any(|l| l.trim().ends_with("connected") && !l.contains("disconnected"));
    (true, connected)
}

pub fn warp_connect() {
    if let Some(bin) = find_warp_cli() {
        let mut cmd = Command::new(bin);
        cmd.arg("connect");
        #[cfg(target_os = "windows")]
        cmd.creation_flags(CREATE_NO_WINDOW);
        let _ = cmd.output();
    }
}

pub fn warp_disconnect() {
    if let Some(bin) = find_warp_cli() {
        let mut cmd = Command::new(bin);
        cmd.arg("disconnect");
        #[cfg(target_os = "windows")]
        cmd.creation_flags(CREATE_NO_WINDOW);
        let _ = cmd.output();
    }
}

pub fn fetch_status() -> LaLigaStatus {
    let (warp_installed, warp_connected) = check_warp_status();

    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(10)))
        .http_status_as_error(false)
        .build()
        .into();

    let Ok(mut resp) = agent
        .get(DATA_URL)
        .header("User-Agent", "QuotaBar/0.2")
        .call()
    else {
        return LaLigaStatus {
            checked: false,
            blocked: false,
            blocked_entries: 0,
            warp_installed,
            warp_connected,
        };
    };

    if resp.status().as_u16() >= 400 {
        return LaLigaStatus {
            checked: false,
            blocked: false,
            blocked_entries: 0,
            warp_installed,
            warp_connected,
        };
    }

    let Ok(body) = resp.body_mut().with_config().limit(10 * 1024 * 1024).read_to_string() else {
        return LaLigaStatus {
            checked: false,
            blocked: false,
            blocked_entries: 0,
            warp_installed,
            warp_connected,
        };
    };

    let Ok(parsed) = serde_json::from_str::<HayAhoraRoot>(&body) else {
        return LaLigaStatus {
            checked: false,
            blocked: false,
            blocked_entries: 0,
            warp_installed,
            warp_connected,
        };
    };

    let blocked_entries = parsed
        .data
        .iter()
        .filter(|e| e.state_changes.last().is_some_and(|sc| sc.state))
        .count();

    LaLigaStatus {
        checked: true,
        blocked: blocked_entries > 0,
        blocked_entries,
        warp_installed,
        warp_connected,
    }
}
