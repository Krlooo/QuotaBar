use chrono::{DateTime, Duration, Local, Utc};
use directories::ProjectDirs;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UsageLevel {
    Healthy,
    Warning,
    Critical,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum DataSource {
    ClaudeOAuth,
    AntigravityUsage,
    CodexOAuth,
    /// Legacy alias kept so existing config.json files seamlessly use `agy usage --json`.
    GeminiOAuth,
    LocalFile { path: String },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Subscription {
    pub id: String,
    pub name: String,
    pub plan: String,
    pub icon: String,
    pub accent_hex: String,
    pub used: f64,
    pub limit: f64,
    #[serde(default)]
    pub next_reset_utc: Option<DateTime<Utc>>,
    #[serde(default)]
    pub weekly_used: Option<f64>,
    #[serde(default)]
    pub weekly_reset_utc: Option<DateTime<Utc>>,
    #[serde(default)]
    pub secondary_info: Option<String>,
    #[serde(default)]
    pub last_synced_utc: Option<DateTime<Utc>>,
    #[serde(default)]
    pub sync_error: Option<String>,
    #[serde(default = "default_true")]
    pub enabled: bool,
    pub source: DataSource,
}

fn default_true() -> bool {
    true
}

fn default_sync_interval() -> u64 {
    180
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum NotchSize {
    Small,
    #[default]
    Medium,
    Large,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum DockPosition {
    #[default]
    Taskbar,
    TopNotch,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ThemeMode {
    #[default]
    Auto,
    Dark,
    Light,
}

impl Subscription {
    pub fn has_live_data(&self) -> bool {
        self.last_synced_utc.is_some()
    }

    pub fn remaining(&self) -> f64 {
        (self.limit - self.used).max(0.0)
    }

    pub fn remaining_fraction(&self) -> f32 {
        if self.limit <= 0.0 {
            return 0.0;
        }
        (self.remaining() / self.limit).clamp(0.0, 1.0) as f32
    }

    pub fn remaining_pct(&self) -> u32 {
        (self.remaining_fraction() * 100.0).round() as u32
    }

    pub fn status_level_for_pct(pct: u32) -> UsageLevel {
        if pct >= 40 {
            UsageLevel::Healthy
        } else if pct >= 15 {
            UsageLevel::Warning
        } else {
            UsageLevel::Critical
        }
    }

    pub fn status_level(&self) -> UsageLevel {
        Self::status_level_for_pct(self.remaining_pct())
    }

    pub fn weekly_remaining_fraction(&self) -> Option<f32> {
        self.weekly_used
            .map(|u| ((100.0 - u) / 100.0).clamp(0.0, 1.0) as f32)
    }

    pub fn weekly_remaining_pct(&self) -> Option<u32> {
        self.weekly_remaining_fraction()
            .map(|f| (f * 100.0).round() as u32)
    }

    pub fn format_countdown(target: Option<DateTime<Utc>>, now: DateTime<Utc>) -> String {
        let Some(reset) = target else {
            return "--".into();
        };
        let diff = reset.signed_duration_since(now);
        if diff <= Duration::zero() {
            return "Ahora".into();
        }
        let total_mins = diff.num_minutes();
        if total_mins < 1 {
            return "<1m".into();
        }
        let days = total_mins / (60 * 24);
        let hours = (total_mins % (60 * 24)) / 60;
        let mins = total_mins % 60;
        if days > 0 {
            format!("{days}d {hours}h")
        } else if hours > 0 {
            format!("{hours}h {mins:02}m")
        } else {
            format!("{mins}m")
        }
    }

    pub fn reset_countdown_short(&self, now: DateTime<Utc>) -> String {
        Self::format_countdown(self.next_reset_utc, now)
    }

    pub fn weekly_countdown_short(&self, now: DateTime<Utc>) -> String {
        Self::format_countdown(self.weekly_reset_utc, now)
    }

    pub fn reset_local_clock(&self) -> String {
        match self.next_reset_utc {
            Some(dt) => dt.with_timezone(&Local).format("%H:%M").to_string(),
            None => "--:--".into(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    pub subscriptions: Vec<Subscription>,
    #[serde(default)]
    pub dock_display: Option<usize>,
    #[serde(default)]
    pub dock_x_ratio: Option<f32>,
    #[serde(default)]
    pub taskbar_x_ratio: Option<f32>,
    #[serde(default)]
    pub dock_position: DockPosition,
    #[serde(default)]
    pub theme_mode: ThemeMode,
    #[serde(default)]
    pub notch_size: NotchSize,
    #[serde(default = "default_sync_interval")]
    pub sync_interval_secs: u64,
    #[serde(default)]
    pub show_news: bool,
    #[serde(default = "default_true")]
    pub show_laliga: bool,
    #[serde(default = "default_true")]
    pub show_local_llm: bool,
    #[serde(default)]
    pub local_llm_start_script: Option<String>,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            subscriptions: vec![
                Subscription {
                    id: "claude".into(),
                    name: "Claude".into(),
                    plan: "5h".into(),
                    icon: "claude".into(),
                    accent_hex: "#D97757".into(),
                    used: 0.0,
                    limit: 100.0,
                    next_reset_utc: None,
                    weekly_used: None,
                    weekly_reset_utc: None,
                    secondary_info: None,
                    last_synced_utc: None,
                    sync_error: None,
                    enabled: true,
                    source: DataSource::ClaudeOAuth,
                },
                Subscription {
                    id: "gemini".into(),
                    name: "Gemini".into(),
                    plan: "AGY".into(),
                    icon: "gemini".into(),
                    accent_hex: "#4E8CFF".into(),
                    used: 0.0,
                    limit: 100.0,
                    next_reset_utc: None,
                    weekly_used: None,
                    weekly_reset_utc: None,
                    secondary_info: None,
                    last_synced_utc: None,
                    sync_error: None,
                    enabled: true,
                    source: DataSource::AntigravityUsage,
                },
                Self::default_codex_sub(),
            ],
            dock_display: None,
            dock_x_ratio: None,
            taskbar_x_ratio: None,
            dock_position: DockPosition::Taskbar,
            theme_mode: ThemeMode::Auto,
            notch_size: NotchSize::Medium,
            sync_interval_secs: default_sync_interval(),
            show_news: false,
            show_laliga: true,
            show_local_llm: true,
            local_llm_start_script: None,
        }
    }
}

impl AppConfig {
    pub fn default_codex_sub() -> Subscription {
        Subscription {
            id: "codex".into(),
            name: "Codex".into(),
            plan: "5h".into(),
            icon: "codex".into(),
            accent_hex: "#10A37F".into(),
            used: 0.0,
            limit: 100.0,
            next_reset_utc: None,
            weekly_used: None,
            weekly_reset_utc: None,
            secondary_info: None,
            last_synced_utc: None,
            sync_error: None,
            enabled: true,
            source: DataSource::CodexOAuth,
        }
    }

    pub fn config_path() -> PathBuf {
        if let Some(dirs) = ProjectDirs::from("dev", "quotabar", "QuotaBar") {
            return dirs.config_dir().join("config.json");
        }
        PathBuf::from("quotabar.config.json")
    }

    pub fn load_or_create() -> (Self, PathBuf) {
        let path = Self::config_path();
        if let Ok(raw) = fs::read_to_string(&path) {
            if let Ok(mut cfg) = serde_json::from_str::<AppConfig>(&raw) {
                if !cfg.subscriptions.iter().any(|s| s.id == "codex") {
                    cfg.subscriptions.push(Self::default_codex_sub());
                    let _ = cfg.save(&path);
                }
                return (cfg, path);
            }
        }
        let cfg = Self::default();
        let _ = cfg.save(&path);
        (cfg, path)
    }

    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let json = serde_json::to_string_pretty(self)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
        fs::write(path, json)
    }
}
