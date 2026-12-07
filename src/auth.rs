use crate::providers::AppConfig;
use chrono::Utc;
use serde::Deserialize;
use std::fs;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const CLAUDE_CLIENT_ID: &str = "9d1c250a-e61b-44d9-88ed-5944d1962f5e";
const CLAUDE_TOKEN_URL: &str = "https://console.anthropic.com/v1/oauth/token";
const CLAUDE_AUTH_URL: &str = "https://claude.ai/oauth/authorize";

pub fn home_dir() -> Option<PathBuf> {
    std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from)
}

pub fn claude_creds_path() -> Option<PathBuf> {
    Some(home_dir()?.join(".claude").join(".credentials.json"))
}

pub fn codex_creds_path() -> Option<PathBuf> {
    Some(home_dir()?.join(".codex").join("auth.json"))
}

pub fn login_codex_browser() -> Result<(), String> {
    let status = Command::new("cmd")
        .args(["/C", "codex", "login"])
        .status()
        .map_err(|_| "Instala codex CLI para iniciar sesión".to_string())?;
    if status.success() {
        Ok(())
    } else {
        Err("Login de Codex cancelado".into())
    }
}

/// StatusNotch's own isolated Claude OAuth token file (no Claude CLI required).
pub fn app_claude_creds_path() -> Option<PathBuf> {
    let dir = AppConfig::config_path().parent()?.to_path_buf();
    Some(dir.join("claude_tokens.json"))
}

/// Prefer StatusNotch's own token file; fall back to `~/.claude/.credentials.json` if present.
pub fn resolve_claude_creds_path() -> Option<PathBuf> {
    if let Some(own) = app_claude_creds_path() {
        if own.exists() {
            return Some(own);
        }
    }
    if let Some(legacy) = claude_creds_path() {
        if legacy.exists() {
            return Some(legacy);
        }
    }
    app_claude_creds_path()
}

fn http_agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(12)))
        .http_status_as_error(false)
        .build()
        .into()
}

pub fn open_browser(url: &str) {
    let url = url.to_string();
    std::thread::spawn(move || {
        #[cfg(target_os = "windows")]
        {
            use windows::Win32::UI::Shell::ShellExecuteW;
            use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
            use windows::core::{PCWSTR, w};
            let wide_url: Vec<u16> = url.encode_utf16().chain(std::iter::once(0)).collect();
            unsafe {
                ShellExecuteW(
                    None,
                    w!("open"),
                    PCWSTR(wide_url.as_ptr()),
                    PCWSTR::null(),
                    PCWSTR::null(),
                    SW_SHOWNORMAL,
                );
            }
        }
        #[cfg(not(target_os = "windows"))]
        {
            let _ = Command::new("xdg-open").arg(&url).spawn();
        }
    });
}

#[derive(Deserialize)]
struct OAuthTokenResp {
    access_token: String,
    refresh_token: Option<String>,
    expires_in: Option<i64>,
}

/// Auto-refresh Claude's expired access token using its stored refreshToken.
pub fn refresh_claude_token(creds_path: &Path, refresh_token: &str) -> Result<String, String> {
    let payload = serde_json::json!({
        "grant_type": "refresh_token",
        "refresh_token": refresh_token,
        "client_id": CLAUDE_CLIENT_ID,
    });

    let agent = http_agent();
    let mut resp = agent
        .post(CLAUDE_TOKEN_URL)
        .header("Content-Type", "application/json")
        .send(payload.to_string())
        .map_err(|_| "Sin conexión al refrescar token".to_string())?;

    let status = resp.status().as_u16();
    let body = resp
        .body_mut()
        .read_to_string()
        .map_err(|_| "Error leyendo token".to_string())?;

    if status >= 400 {
        return Err("Sesión expirada · pulsa Login".into());
    }

    let tok: OAuthTokenResp =
        serde_json::from_str(&body).map_err(|_| "Respuesta de token inválida".to_string())?;

    save_claude_tokens(creds_path, &tok)?;
    Ok(tok.access_token)
}

fn save_claude_tokens(creds_path: &Path, tok: &OAuthTokenResp) -> Result<(), String> {
    let mut root: serde_json::Value = fs::read_to_string(creds_path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_else(|| serde_json::json!({}));

    let expires_at = Utc::now().timestamp_millis() + tok.expires_in.unwrap_or(3600) * 1000;
    let obj = root
        .as_object_mut()
        .ok_or_else(|| "JSON raíz inválido".to_string())?;

    let entry = obj
        .entry("claudeAiOauth")
        .or_insert_with(|| serde_json::json!({}));
    if let Some(map) = entry.as_object_mut() {
        map.insert("accessToken".into(), serde_json::json!(tok.access_token));
        if let Some(rt) = &tok.refresh_token {
            map.insert("refreshToken".into(), serde_json::json!(rt));
        }
        map.insert("expiresAt".into(), serde_json::json!(expires_at));
    }

    if let Some(parent) = creds_path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let formatted =
        serde_json::to_string_pretty(&root).map_err(|_| "Error serializando".to_string())?;
    fs::write(creds_path, formatted).map_err(|_| "Error guardando credenciales".to_string())
}

/// Interactive browser PKCE OAuth login for Claude.
pub fn login_claude_browser() -> Result<(), String> {
    let listener =
        TcpListener::bind("127.0.0.1:0").map_err(|_| "No se pudo abrir puerto local".to_string())?;
    let port = listener
        .local_addr()
        .map_err(|_| "Sin dirección local".to_string())?
        .port();
    listener
        .set_nonblocking(true)
        .map_err(|_| "Error en socket local".to_string())?;

    let redirect_uri = format!("http://localhost:{port}/callback");
    let verifier = make_pkce_verifier();
    let challenge = base64url(&sha256(verifier.as_bytes()));
    let state = &verifier[..24];

    let auth_url = format!(
        "{CLAUDE_AUTH_URL}?client_id={CLAUDE_CLIENT_ID}&response_type=code&redirect_uri={}&scope=org%3Acreate_api_key%20user%3Aprofile%20user%3Ainference&code_challenge={challenge}&code_challenge_method=S256&state={state}",
        url_encode(&redirect_uri),
    );
    open_browser(&auth_url);

    let deadline = Instant::now() + Duration::from_secs(120);
    let code = loop {
        if Instant::now() > deadline {
            return Err("Tiempo agotado esperando login".into());
        }
        match listener.accept() {
            Ok((mut stream, _)) => {
                let mut buf = [0u8; 4096];
                let n = stream.read(&mut buf).unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]);
                let html = "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nConnection: close\r\n\r\n<html><body style='background:#080809;color:#f4f4f5;font-family:Segoe UI,sans-serif;display:flex;align-items:center;justify-content:center;height:100vh;margin:0'><div><h2>StatusNotch conectado</h2><p style='color:#8e8e93'>Ya puedes cerrar esta pestaña.</p></div></body></html>";
                let _ = stream.write_all(html.as_bytes());
                if let Some(code) = extract_query_param(&req, "code") {
                    break code;
                }
                return Err("Login cancelado".into());
            }
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                std::thread::sleep(Duration::from_millis(120));
            }
            Err(_) => return Err("Error recibiendo callback".into()),
        }
    };

    let payload = serde_json::json!({
        "grant_type": "authorization_code",
        "code": code,
        "state": state,
        "client_id": CLAUDE_CLIENT_ID,
        "redirect_uri": redirect_uri,
        "code_verifier": verifier,
    });

    let agent = http_agent();
    let mut resp = agent
        .post(CLAUDE_TOKEN_URL)
        .header("Content-Type", "application/json")
        .send(payload.to_string())
        .map_err(|_| "Error intercambiando código".to_string())?;

    if resp.status().as_u16() >= 400 {
        return Err("Anthropic rechazó el código".into());
    }
    let body = resp
        .body_mut()
        .read_to_string()
        .map_err(|_| "Error leyendo token".to_string())?;
    let tok: OAuthTokenResp =
        serde_json::from_str(&body).map_err(|_| "Token inválido".to_string())?;

    let path = app_claude_creds_path().ok_or_else(|| "Sin ruta de credenciales".to_string())?;
    save_claude_tokens(&path, &tok)
}

/// Interactive login for Google / Gemini via Antigravity CLI (`agy`).
pub fn login_agy_browser() -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        let _ = Command::new("cmd")
            .args([
                "/C",
                "start",
                "StatusNotch Login",
                "powershell",
                "-NoProfile",
                "-Command",
                "agy",
            ])
            .spawn();
    }
    Ok(())
}

// ── Minimal PKCE / SHA-256 / Base64URL Helpers (Zero Extra Crates) ───────────

fn make_pkce_verifier() -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let pid = std::process::id() as u128;
    let seed = format!("{nanos:032x}-{pid:08x}-statusnotch-pkce-v1");
    let h1 = sha256(seed.as_bytes());
    let h2 = sha256(&h1);
    let mut bytes = [0u8; 48];
    bytes[..32].copy_from_slice(&h1);
    bytes[32..].copy_from_slice(&h2[..16]);
    base64url(&bytes)
}

fn url_encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char);
            }
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

fn extract_query_param(http_req: &str, name: &str) -> Option<String> {
    let line = http_req.lines().next()?;
    let path = line.split_whitespace().nth(1)?;
    let query = path.split('?').nth(1)?;
    for pair in query.split('&') {
        let mut parts = pair.splitn(2, '=');
        if parts.next()? == name {
            return parts.next().map(|v| v.to_string());
        }
    }
    None
}

fn base64url(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut out = String::with_capacity((input.len() * 4).div_ceil(3));
    for chunk in input.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = *chunk.get(1).unwrap_or(&0) as u32;
        let b2 = *chunk.get(2).unwrap_or(&0) as u32;
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((n >> 18) & 63) as usize] as char);
        out.push(TABLE[((n >> 12) & 63) as usize] as char);
        if chunk.len() > 1 {
            out.push(TABLE[((n >> 6) & 63) as usize] as char);
        }
        if chunk.len() > 2 {
            out.push(TABLE[(n & 63) as usize] as char);
        }
    }
    out
}

fn sha256(msg: &[u8]) -> [u8; 32] {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];
    let bit_len = (msg.len() as u64) * 8;
    let mut data = msg.to_vec();
    data.push(0x80);
    while (data.len() % 64) != 56 {
        data.push(0);
    }
    data.extend_from_slice(&bit_len.to_be_bytes());

    for chunk in data.chunks_exact(64) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                chunk[i * 4],
                chunk[i * 4 + 1],
                chunk[i * 4 + 2],
                chunk[i * 4 + 3],
            ]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let t1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        for (dst, v) in h.iter_mut().zip([a, b, c, d, e, f, g, hh]) {
            *dst = dst.wrapping_add(v);
        }
    }
    let mut out = [0u8; 32];
    for (i, word) in h.iter().enumerate() {
        out[i * 4..i * 4 + 4].copy_from_slice(&word.to_be_bytes());
    }
    out
}
