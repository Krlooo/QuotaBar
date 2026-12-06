use crate::providers::AppConfig;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::fs;
use std::path::PathBuf;
use std::time::Duration;

const FEED_URL: &str = "https://www.xataka.com/categoria/robotica-e-ia/rss2.xml";

#[derive(Debug, Clone)]
pub struct NewsItem {
    pub id: String,
    pub title: String,
    pub url: String,
    pub age_short: String,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct SeenStore {
    ids: VecDeque<String>,
}

fn seen_path() -> Option<PathBuf> {
    Some(AppConfig::config_path().parent()?.join("news_seen.json"))
}

fn load_seen() -> SeenStore {
    seen_path()
        .and_then(|p| fs::read_to_string(p).ok())
        .and_then(|raw| serde_json::from_str(&raw).ok())
        .unwrap_or_default()
}

fn save_seen(store: &SeenStore) {
    if let Some(p) = seen_path() {
        if let Some(parent) = p.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if let Ok(json) = serde_json::to_string(store) {
            let _ = fs::write(p, json);
        }
    }
}

pub fn mark_seen(id: &str) {
    let mut store = load_seen();
    if !store.ids.iter().any(|x| x == id) {
        store.ids.push_back(id.to_string());
        while store.ids.len() > 200 {
            store.ids.pop_front();
        }
        save_seen(&store);
    }
}

fn extract_tag<'a>(block: &'a str, tag: &str) -> Option<&'a str> {
    let open = format!("<{tag}>");
    let close = format!("</{tag}>");
    let start = block.find(&open)? + open.len();
    let end = block[start..].find(&close)? + start;
    Some(block[start..end].trim())
}

fn clean_xml_text(raw: &str) -> String {
    let inner = raw
        .trim()
        .strip_prefix("<![CDATA[")
        .and_then(|s| s.strip_suffix("]]>"))
        .unwrap_or(raw.trim());
    inner
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&#39;", "'")
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace('\n', " ")
        .replace('\r', " ")
        .trim()
        .to_string()
}

fn format_age(pub_ts: i64) -> String {
    let now = Utc::now().timestamp();
    let mins = ((now - pub_ts) / 60).max(1);
    if mins < 60 {
        format!("{mins}m")
    } else if mins < 60 * 24 {
        format!("{}h", mins / 60)
    } else {
        format!("{}d", mins / (60 * 24))
    }
}

/// Fetches fresh Spanish AI news from Xataka Robótica e IA RSS (< 48h, unseen only).
pub fn fetch_unread_news() -> Vec<NewsItem> {
    let seen = load_seen();
    let cutoff = Utc::now().timestamp() - 48 * 3600;

    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(10)))
        .http_status_as_error(false)
        .build()
        .into();

    let Ok(mut resp) = agent
        .get(FEED_URL)
        .header("User-Agent", "QuotaBar/0.2")
        .call()
    else {
        return Vec::new();
    };
    if resp.status().as_u16() >= 400 {
        return Vec::new();
    }
    let Ok(body) = resp.body_mut().read_to_string() else {
        return Vec::new();
    };

    let mut items = Vec::new();
    let mut rest = body.as_str();
    while let Some(start) = rest.find("<item>") {
        let after = &rest[start + 6..];
        let Some(end) = after.find("</item>") else { break };
        let block = &after[..end];
        rest = &after[end + 7..];

        let Some(raw_title) = extract_tag(block, "title") else { continue };
        let Some(raw_link) = extract_tag(block, "link") else { continue };
        let title = clean_xml_text(raw_title);
        let url = clean_xml_text(raw_link);
        if title.is_empty() || url.is_empty() {
            continue;
        }
        if seen.ids.iter().any(|id| id == &url) {
            continue;
        }

        let pub_ts = extract_tag(block, "pubDate")
            .and_then(|d| DateTime::parse_from_rfc2822(d.trim()).ok())
            .map(|dt| dt.timestamp());
        if let Some(ts) = pub_ts {
            if ts < cutoff {
                continue;
            }
        }
        let age_short = pub_ts.map(format_age).unwrap_or_else(|| "hoy".into());

        items.push(NewsItem {
            id: url.clone(),
            title,
            url,
            age_short,
        });
        if items.len() >= 12 {
            break;
        }
    }

    items
}
