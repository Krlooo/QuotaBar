use crate::auth;
use crate::providers::{AppConfig, DataSource, Subscription};
use chrono::{DateTime, Utc};
use serde::Deserialize;
use std::fs;
use std::process::Command;
use std::time::Duration;

#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;

#[cfg(target_os = "windows")]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

fn http_agent() -> ureq::Agent {
    let config = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(10)))
        .http_status_as_error(false)
        .build();
    config.into()
}

// ── Claude Code OAuth Usage ──────────────────────────────────────────────────

#[derive(Deserialize)]
struct ClaudeCredsFile {
    #[serde(rename = "claudeAiOauth")]
    claude_ai_oauth: Option<ClaudeOAuth>,
}

#[derive(Deserialize)]
struct ClaudeOAuth {
    #[serde(rename = "accessToken")]
    access_token: String,
    #[serde(rename = "refreshToken")]
    refresh_token: Option<String>,
    #[serde(rename = "subscriptionType")]
    subscription_type: Option<String>,
}

#[derive(Deserialize)]
struct ClaudeUsageResp {
    five_hour: Option<ClaudeWindow>,
    seven_day: Option<ClaudeWindow>,
}

#[derive(Deserialize)]
struct ClaudeWindow {
    utilization: Option<f64>,
    resets_at: Option<String>,
}

fn sync_claude(sub: &mut Subscription) {
    let Some(creds_path) = auth::resolve_claude_creds_path() else {
        sub.sync_error = Some("Sin ruta de sesión".into());
        return;
    };
    let Ok(raw) = fs::read_to_string(&creds_path) else {
        sub.sync_error = Some("Sin sesión · pulsa Login".into());
        return;
    };
    let Ok(parsed) = serde_json::from_str::<ClaudeCredsFile>(&raw) else {
        sub.sync_error = Some("Credenciales inválidas · Login".into());
        return;
    };
    let Some(oauth) = parsed.claude_ai_oauth else {
        sub.sync_error = Some("Sin sesión · pulsa Login".into());
        return;
    };

    if let Some(tier) = oauth.subscription_type.as_deref() {
        let label = match tier.to_ascii_lowercase().as_str() {
            "max" => "Max",
            "pro" => "Pro",
            "team" => "Team",
            "enterprise" => "Enterprise",
            _ => "Claude",
        };
        sub.plan = label.into();
    }

    let agent = http_agent();
    let call_usage = |token: &str| {
        agent
            .get("https://api.anthropic.com/api/oauth/usage")
            .header("Authorization", format!("Bearer {token}"))
            .header("anthropic-beta", "oauth-2025-04-20")
            .header("User-Agent", "claude-code/2.1.0")
            .header("Accept", "application/json")
            .call()
    };

    let mut resp = match call_usage(&oauth.access_token) {
        Ok(r) => r,
        Err(_) => {
            sub.sync_error = Some("Sin conexión".into());
            return;
        }
    };

    // If token expired, silently refresh using refreshToken and retry once.
    if matches!(resp.status().as_u16(), 401 | 403) {
        if let Some(rt) = oauth.refresh_token.as_deref() {
            let save_path = auth::app_claude_creds_path().unwrap_or_else(|| creds_path.clone());
            match auth::refresh_claude_token(&save_path, rt) {
                Ok(new_token) => match call_usage(&new_token) {
                    Ok(r) => resp = r,
                    Err(_) => {
                        sub.sync_error = Some("Sin conexión".into());
                        return;
                    }
                },
                Err(msg) => {
                    sub.sync_error = Some(msg);
                    return;
                }
            }
        }
    }

    let status = resp.status().as_u16();
    if status == 401 || status == 403 {
        sub.sync_error = Some("Sesión expirada · pulsa Login".into());
        return;
    }
    if status == 429 {
        sub.sync_error = Some("Rate limit · reintento 3m".into());
        return;
    }
    if status >= 400 {
        sub.sync_error = Some(format!("HTTP {status}"));
        return;
    }

    let body = match resp.body_mut().read_to_string() {
        Ok(b) => b,
        Err(_) => {
            sub.sync_error = Some("Error leyendo respuesta".into());
            return;
        }
    };

    let usage: ClaudeUsageResp = match serde_json::from_str(&body) {
        Ok(u) => u,
        Err(_) => {
            sub.sync_error = Some("Formato inesperado".into());
            return;
        }
    };

    if let Some(w5) = usage.five_hour {
        if let Some(util) = w5.utilization {
            sub.used = util.clamp(0.0, 100.0);
            sub.limit = 100.0;
        }
        if let Some(ts) = w5.resets_at.as_deref() {
            if let Ok(dt) = DateTime::parse_from_rfc3339(ts) {
                sub.next_reset_utc = Some(dt.with_timezone(&Utc));
            }
        }
    }

    if let Some(w7) = usage.seven_day {
        sub.weekly_used = w7.utilization.map(|u| u.clamp(0.0, 100.0));
        sub.weekly_reset_utc = w7
            .resets_at
            .as_deref()
            .and_then(|ts| DateTime::parse_from_rfc3339(ts).ok())
            .map(|dt| dt.with_timezone(&Utc));
        sub.secondary_info = sub
            .weekly_remaining_pct()
            .map(|rem| format!("7d: {rem}% libre"));
    } else {
        sub.weekly_used = None;
        sub.weekly_reset_utc = None;
        sub.secondary_info = None;
    }

    sub.last_synced_utc = Some(Utc::now());
    sub.sync_error = None;
}

// ── Antigravity CLI (`agy usage --json`) Quota ───────────────────────────────

#[derive(Deserialize)]
struct AgyUsageRoot {
    status: Option<String>,
    command: Option<AgyCommand>,
}

#[derive(Deserialize)]
struct AgyCommand {
    data: Option<AgyUsageData>,
}

#[derive(Deserialize)]
struct AgyUsageData {
    groups: Option<Vec<AgyGroup>>,
}

#[derive(Deserialize)]
struct AgyGroup {
    name: String,
    buckets: Vec<AgyBucket>,
}

#[derive(Deserialize)]
struct AgyBucket {
    window: Option<String>,
    remaining_fraction: Option<f64>,
    reset_time: Option<String>,
}

fn sync_gemini_via_agy(sub: &mut Subscription) {
    let mut cmd = Command::new("agy");
    cmd.args(["usage", "--json"]);
    #[cfg(target_os = "windows")]
    cmd.creation_flags(CREATE_NO_WINDOW);

    let output = match cmd.output() {
        Ok(out) => out,
        Err(_) => {
            sub.sync_error = Some("Opcional · requiere agy CLI".into());
            return;
        }
    };

    if !output.status.success() {
        sub.sync_error = Some("Sin sesión en agy · pulsa Login".into());
        return;
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    let parsed: AgyUsageRoot = match serde_json::from_str(&stdout) {
        Ok(v) => v,
        Err(_) => {
            sub.sync_error = Some("Respuesta de agy inválida".into());
            return;
        }
    };

    if parsed.status.as_deref() != Some("SUCCESS") {
        sub.sync_error = Some("Inicia sesión en agy · Login".into());
        return;
    }

    let groups = parsed
        .command
        .and_then(|c| c.data)
        .and_then(|d| d.groups)
        .unwrap_or_default();

    let gemini_group = groups
        .iter()
        .find(|g| g.name.to_ascii_lowercase().contains("gemini"))
        .or_else(|| groups.first());

    let Some(group) = gemini_group else {
        sub.sync_error = Some("Sin datos de Gemini en agy".into());
        return;
    };

    let b5h = group
        .buckets
        .iter()
        .find(|b| b.window.as_deref() == Some("5h"));
    let b7d = group
        .buckets
        .iter()
        .find(|b| b.window.as_deref() == Some("weekly"));

    let primary = b5h.or(b7d);
    if let Some(bucket) = primary {
        sub.plan = "Antigravity".into();
        if let Some(rem_frac) = bucket.remaining_fraction {
            sub.limit = 100.0;
            sub.used = ((1.0 - rem_frac) * 100.0).clamp(0.0, 100.0);
        }
        if let Some(ts) = bucket.reset_time.as_deref() {
            if let Ok(dt) = DateTime::parse_from_rfc3339(ts) {
                let dt_utc = dt.with_timezone(&Utc);
                if dt_utc.timestamp() > 0 {
                    sub.next_reset_utc = Some(dt_utc);
                } else {
                    sub.next_reset_utc = None;
                }
            }
        }
    }

    if let Some(w) = b7d {
        sub.weekly_used = w
            .remaining_fraction
            .map(|f| ((1.0 - f) * 100.0).clamp(0.0, 100.0));
        sub.weekly_reset_utc = w
            .reset_time
            .as_deref()
            .and_then(|ts| DateTime::parse_from_rfc3339(ts).ok())
            .map(|dt| dt.with_timezone(&Utc))
            .filter(|dt| dt.timestamp() > 0);
        sub.secondary_info = sub
            .weekly_remaining_pct()
            .map(|rem| format!("7d: {rem}% libre"));
    } else {
        sub.weekly_used = None;
        sub.weekly_reset_utc = None;
        sub.secondary_info = None;
    }

    sub.last_synced_utc = Some(Utc::now());
    sub.sync_error = None;
}

// ── ChatGPT / Codex OAuth Usage ──────────────────────────────────────────────

#[derive(Deserialize)]
struct CodexAuthFile {
    tokens: Option<CodexTokens>,
}

#[derive(Deserialize)]
struct CodexTokens {
    access_token: Option<String>,
    account_id: Option<String>,
}

#[derive(Deserialize)]
struct CodexUsageResp {
    plan_type: Option<String>,
    rate_limit: Option<CodexRateLimit>,
}

#[derive(Deserialize)]
struct CodexRateLimit {
    primary_window: Option<CodexWindow>,
    secondary_window: Option<CodexWindow>,
}

#[derive(Deserialize)]
struct CodexWindow {
    used_percent: Option<f64>,
    reset_at: Option<i64>,
}

fn sync_codex(sub: &mut Subscription) {
    let Some(creds_path) = auth::codex_creds_path() else {
        sub.sync_error = Some("Sin ruta de sesión".into());
        return;
    };
    let Ok(raw) = fs::read_to_string(&creds_path) else {
        sub.sync_error = Some("Sin sesión · pulsa Login".into());
        return;
    };
    let Ok(parsed) = serde_json::from_str::<CodexAuthFile>(&raw) else {
        sub.sync_error = Some("Credenciales inválidas · Login".into());
        return;
    };
    let Some(tokens) = parsed.tokens else {
        sub.sync_error = Some("Sin sesión · pulsa Login".into());
        return;
    };
    let Some(access_token) = tokens.access_token.filter(|t| !t.trim().is_empty()) else {
        sub.sync_error = Some("Sin token · pulsa Login".into());
        return;
    };

    let agent = http_agent();
    let mut req = agent
        .get("https://chatgpt.com/backend-api/wham/usage")
        .header("Authorization", format!("Bearer {access_token}"))
        .header("Accept", "application/json")
        .header("User-Agent", "codex-cli/0.1.0");
    if let Some(acc) = tokens.account_id.as_deref().filter(|a| !a.is_empty()) {
        req = req.header("ChatGPT-Account-Id", acc);
    }

    let mut resp = match req.call() {
        Ok(r) => r,
        Err(_) => {
            sub.sync_error = Some("Sin conexión".into());
            return;
        }
    };

    let status = resp.status().as_u16();
    if status == 401 || status == 403 {
        sub.sync_error = Some("Sesión expirada · pulsa Login".into());
        return;
    }
    if status == 429 {
        sub.sync_error = Some("Rate limit · reintento 3m".into());
        return;
    }
    if status >= 400 {
        sub.sync_error = Some(format!("HTTP {status}"));
        return;
    }

    let body = match resp.body_mut().read_to_string() {
        Ok(b) => b,
        Err(_) => {
            sub.sync_error = Some("Error leyendo respuesta".into());
            return;
        }
    };

    let usage: CodexUsageResp = match serde_json::from_str(&body) {
        Ok(u) => u,
        Err(_) => {
            sub.sync_error = Some("Formato inesperado".into());
            return;
        }
    };

    if let Some(plan) = usage.plan_type.as_deref() {
        let label = match plan.to_ascii_lowercase().as_str() {
            "plus" => "Plus",
            "pro" => "Pro",
            "team" => "Team",
            "enterprise" => "Enterprise",
            "free" => "Free",
            _ => "ChatGPT",
        };
        sub.plan = label.into();
    }

    if let Some(rl) = usage.rate_limit {
        if let Some(w5) = rl.primary_window {
            if let Some(used_pct) = w5.used_percent {
                sub.used = used_pct.clamp(0.0, 100.0);
                sub.limit = 100.0;
            }
            if let Some(ts) = w5.reset_at {
                sub.next_reset_utc = DateTime::from_timestamp(ts, 0);
            }
        }
        if let Some(w7) = rl.secondary_window {
            sub.weekly_used = w7.used_percent.map(|u| u.clamp(0.0, 100.0));
            sub.weekly_reset_utc = w7.reset_at.and_then(|ts| DateTime::from_timestamp(ts, 0));
            sub.secondary_info = sub
                .weekly_remaining_pct()
                .map(|rem| format!("7d: {rem}% libre"));
        } else {
            sub.weekly_used = None;
            sub.weekly_reset_utc = None;
            sub.secondary_info = None;
        }
    }

    sub.last_synced_utc = Some(Utc::now());
    sub.sync_error = None;
}

// ── Dispatcher ───────────────────────────────────────────────────────────────

pub fn sync_all(config: &mut AppConfig) {
    for sub in &mut config.subscriptions {
        if !sub.enabled {
            continue;
        }
        match sub.source {
            DataSource::ClaudeOAuth => sync_claude(sub),
            DataSource::CodexOAuth => sync_codex(sub),
            DataSource::GeminiOAuth | DataSource::AntigravityUsage => sync_gemini_via_agy(sub),
            DataSource::LocalFile { ref path } => {
                if let Ok(raw) = fs::read_to_string(path) {
                    if let Ok(val) = serde_json::from_str::<serde_json::Value>(&raw) {
                        if let Some(u) = val.get("used").and_then(|v| v.as_f64()) {
                            sub.used = u;
                        }
                        if let Some(l) = val.get("limit").and_then(|v| v.as_f64()) {
                            sub.limit = l;
                        }
                        if let Some(ts) = val.get("next_reset_utc").and_then(|v| v.as_str()) {
                            if let Ok(dt) = DateTime::parse_from_rfc3339(ts) {
                                sub.next_reset_utc = Some(dt.with_timezone(&Utc));
                            }
                        }
                        sub.last_synced_utc = Some(Utc::now());
                        sub.sync_error = None;
                    }
                }
            }
        }
    }
}
