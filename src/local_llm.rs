use serde::Deserialize;
use std::process::Command;
use std::time::{Duration, Instant};

#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;

#[cfg(target_os = "windows")]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;
#[cfg(target_os = "windows")]
const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LocalLlmPhase {
    #[default]
    Offline,
    Starting,
    Stopping,
    Idle,
    Prefill,
    Generating,
}

#[derive(Debug, Clone, Default)]
pub struct GpuStats {
    pub name: String,
    pub vram_used_mb: f32,
    pub vram_total_mb: f32,
    pub util_pct: u32,
    pub temp_c: u32,
    pub power_w: f32,
}

#[derive(Debug, Clone, Default)]
pub struct LocalLlmStatus {
    pub active: bool,
    pub can_control: bool,
    pub backend: String,
    pub model_name: String,
    pub quant: String,
    pub model_size_gb: Option<f32>,
    pub phase: LocalLlmPhase,
    pub gen_tps: Option<f32>,
    pub prompt_tps: Option<f32>,
    pub ctx_used: u64,
    pub ctx_max: u64,
    pub decoded_tokens: u64,
    pub gpu: Option<GpuStats>,
    pub status_note: Option<String>,
}

impl LocalLlmStatus {
    pub fn is_busy_transition(&self) -> bool {
        matches!(self.phase, LocalLlmPhase::Starting | LocalLlmPhase::Stopping)
    }

    pub fn needs_animation(&self) -> bool {
        matches!(
            self.phase,
            LocalLlmPhase::Starting
                | LocalLlmPhase::Stopping
                | LocalLlmPhase::Prefill
                | LocalLlmPhase::Generating
        )
    }

    pub fn is_visible(&self) -> bool {
        self.active || self.is_busy_transition() || self.can_control
    }

    pub fn short_model(&self) -> String {
        let mut s = self.model_name.clone();
        if s.is_empty() {
            return "Qwen4".into();
        }
        if let Some(idx) = s.rfind('/') {
            s = s[idx + 1..].to_string();
        }
        if let Some(stripped) = s.strip_suffix(".gguf") {
            s = stripped.to_string();
        }
        if s.chars().count() > 15 {
            let mut out: String = s.chars().take(14).collect();
            out.push('…');
            out
        } else {
            s
        }
    }

    pub fn bar_label(&self) -> String {
        self.bar_label_animated(0.0)
    }

    pub fn bar_label_animated(&self, anim_phase: f32) -> String {
        let name = self.short_model();
        let dots = match ((anim_phase * 2.5) as usize) % 4 {
            0 => "",
            1 => ".",
            2 => "..",
            _ => "...",
        };
        match self.phase {
            LocalLlmPhase::Offline => "Qwen · Off".into(),
            LocalLlmPhase::Starting => format!("Cargando{dots}"),
            LocalLlmPhase::Stopping => format!("Apagando{dots}"),
            LocalLlmPhase::Generating => {
                if let Some(tps) = self.gen_tps {
                    format!("{name} · {tps:.1} t/s")
                } else {
                    format!("{name} · gen…")
                }
            }
            LocalLlmPhase::Prefill => {
                if let Some(pp) = self.prompt_tps {
                    format!("{name} · PP {pp:.0} t/s")
                } else {
                    format!("{name} · prefill…")
                }
            }
            LocalLlmPhase::Idle => {
                if let Some(tps) = self.gen_tps {
                    format!("{name} · {tps:.1} t/s")
                } else {
                    name
                }
            }
        }
    }
}

pub fn resolve_start_script(configured: Option<&str>) -> Option<String> {
    if let Some(path) = configured {
        let trimmed = path.trim();
        if !trimmed.is_empty() && std::path::Path::new(trimmed).is_file() {
            return Some(trimmed.to_string());
        }
    }
    if let Ok(userprofile) = std::env::var("USERPROFILE") {
        let candidates = [
            format!(r"{userprofile}\Desktop\Projects\Personales\qwen\start-qwen4-polystrata.ps1"),
            format!(r"{userprofile}\Desktop\Projects\Personales\qwen\start-qwen4.ps1"),
        ];
        for c in candidates {
            if std::path::Path::new(&c).is_file() {
                return Some(c);
            }
        }
    }
    None
}

pub fn start_local_server(script_path: &str) -> Result<(), String> {
    if !std::path::Path::new(script_path).is_file() {
        return Err(format!("Script no encontrado: {script_path}"));
    }
    let log_path = std::env::temp_dir().join("quotabar-llm.log");
    let log_out = std::fs::File::create(&log_path).ok();
    let log_err = log_out.as_ref().and_then(|f| f.try_clone().ok());

    let mut cmd = Command::new("powershell.exe");
    cmd.args([
        "-NoProfile",
        "-ExecutionPolicy",
        "Bypass",
        "-WindowStyle",
        "Hidden",
        "-File",
        script_path,
    ]);
    cmd.stdin(std::process::Stdio::null());
    if let Some(f) = log_out {
        cmd.stdout(std::process::Stdio::from(f));
    } else {
        cmd.stdout(std::process::Stdio::null());
    }
    if let Some(f) = log_err {
        cmd.stderr(std::process::Stdio::from(f));
    } else {
        cmd.stderr(std::process::Stdio::null());
    }
    #[cfg(target_os = "windows")]
    cmd.creation_flags(CREATE_NO_WINDOW | CREATE_NEW_PROCESS_GROUP);
    cmd.spawn()
        .map(|_| ())
        .map_err(|e| format!("No se pudo iniciar: {e}"))
}

pub fn stop_local_server() -> Result<(), String> {
    let ps = concat!(
        "Stop-Process -Name 'strata-poly','strata-vision','llama-server' -Force -ErrorAction SilentlyContinue; ",
        "Get-CimInstance Win32_Process -Filter \"Name='python.exe'\" -ErrorAction SilentlyContinue | ",
        "Where-Object { $_.CommandLine -like '*serve.server*' } | ",
        "ForEach-Object { Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue }"
    );
    let mut cmd = Command::new("powershell.exe");
    cmd.args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", ps]);
    #[cfg(target_os = "windows")]
    cmd.creation_flags(CREATE_NO_WINDOW);
    let out = cmd
        .output()
        .map_err(|e| format!("No se pudo detener: {e}"))?;
    if out.status.success() {
        Ok(())
    } else {
        let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
        Err(if err.is_empty() {
            "Error deteniendo el servidor local".into()
        } else {
            err
        })
    }
}

pub struct LocalLlmTracker {
    last_task_id: Option<i64>,
    last_decoded: u64,
    last_prompt_proc: u64,
    last_sample_at: Option<Instant>,
    ema_gen_tps: Option<f32>,
    ema_prompt_tps: Option<f32>,
    last_gpu_at: Option<Instant>,
    cached_gpu: Option<GpuStats>,
    last_model_meta_at: Option<Instant>,
    cached_meta: Option<(String, String, Option<f32>, u64)>,
}

impl Default for LocalLlmTracker {
    fn default() -> Self {
        Self {
            last_task_id: None,
            last_decoded: 0,
            last_prompt_proc: 0,
            last_sample_at: None,
            ema_gen_tps: None,
            ema_prompt_tps: None,
            last_gpu_at: None,
            cached_gpu: None,
            last_model_meta_at: None,
            cached_meta: None,
        }
    }
}

#[derive(Deserialize)]
struct StrataMetricsResp {
    engine: StrataEngine,
    live: StrataLive,
    #[serde(default)]
    requests: Vec<StrataRequest>,
}

#[derive(Deserialize)]
struct StrataEngine {
    #[serde(default)]
    model: String,
    #[serde(default)]
    max_context: u64,
    #[serde(default)]
    context: u64,
}

#[derive(Deserialize)]
struct StrataLive {
    #[serde(default)]
    state: String,
    #[serde(default)]
    prompt_tokens: Option<u64>,
    #[serde(default)]
    prompt_read: Option<u64>,
    #[serde(default)]
    generated: Option<u64>,
    #[serde(default)]
    tok_s: Option<f32>,
    #[serde(default)]
    tok_s_mean: Option<f32>,
    #[serde(default)]
    prefill_tok_s_mean: Option<f32>,
}

#[derive(Deserialize)]
struct StrataRequest {
    #[serde(default)]
    prompt_tokens: Option<u64>,
    #[serde(default)]
    generated: Option<u64>,
    #[serde(default)]
    decode_tok_s: Option<f32>,
    #[serde(default)]
    prefill_tok_s: Option<f32>,
}

#[derive(Deserialize)]
struct LlamaModelsResp {
    #[serde(default)]
    data: Vec<LlamaModelData>,
}

#[derive(Deserialize)]
struct LlamaModelData {
    #[serde(default)]
    id: String,
    #[serde(default)]
    meta: Option<LlamaModelMeta>,
}

#[derive(Deserialize)]
struct LlamaModelMeta {
    #[serde(default)]
    n_ctx: u64,
    #[serde(default)]
    size: u64,
    #[serde(default)]
    ftype: String,
}

#[derive(Deserialize)]
struct LlamaSlot {
    #[serde(default)]
    n_ctx: u64,
    #[serde(default)]
    is_processing: bool,
    #[serde(default)]
    id_task: i64,
    #[serde(default)]
    n_prompt_tokens: u64,
    #[serde(default)]
    n_prompt_tokens_processed: u64,
    #[serde(default)]
    next_token: Vec<LlamaNextToken>,
}

#[derive(Deserialize)]
struct LlamaNextToken {
    #[serde(default)]
    n_decoded: u64,
}

#[derive(Deserialize)]
struct OllamaPsResp {
    #[serde(default)]
    models: Vec<OllamaModel>,
}

#[derive(Deserialize)]
struct OllamaModel {
    #[serde(default)]
    name: String,
    #[serde(default)]
    size: u64,
    #[serde(default)]
    context_length: u64,
    #[serde(default)]
    details: Option<OllamaDetails>,
}

#[derive(Deserialize)]
struct OllamaDetails {
    #[serde(default)]
    quantization_level: String,
}

#[derive(Deserialize)]
struct LmStudioResp {
    #[serde(default)]
    data: Vec<LmStudioModel>,
}

#[derive(Deserialize)]
struct LmStudioModel {
    #[serde(default)]
    id: String,
    #[serde(default)]
    state: String,
    #[serde(default)]
    quantization: String,
    #[serde(default)]
    max_context_length: u64,
}

fn short_quant(raw: &str) -> String {
    raw.split_whitespace().next().unwrap_or("").trim().to_string()
}

fn make_agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_connect(Some(Duration::from_millis(250)))
        .timeout_global(Some(Duration::from_millis(900)))
        .http_status_as_error(false)
        .build()
        .into()
}

fn fetch_nvidia_gpu() -> Option<GpuStats> {
    let mut cmd = Command::new("nvidia-smi");
    cmd.args([
        "--query-gpu=name,memory.used,memory.total,utilization.gpu,temperature.gpu,power.draw",
        "--format=csv,noheader,nounits",
    ]);
    #[cfg(target_os = "windows")]
    cmd.creation_flags(CREATE_NO_WINDOW);
    let out = cmd.output().ok()?;
    if !out.status.success() {
        return None;
    }
    let line = String::from_utf8_lossy(&out.stdout)
        .lines()
        .next()?
        .trim()
        .to_string();
    let parts: Vec<&str> = line.split(',').map(|p| p.trim()).collect();
    if parts.len() < 6 {
        return None;
    }
    let name = parts[0]
        .replace("NVIDIA GeForce ", "")
        .replace(" Laptop GPU", "")
        .trim()
        .to_string();
    Some(GpuStats {
        name,
        vram_used_mb: parts[1].parse().unwrap_or(0.0),
        vram_total_mb: parts[2].parse().unwrap_or(0.0),
        util_pct: parts[3].parse::<f32>().unwrap_or(0.0).round() as u32,
        temp_c: parts[4].parse::<f32>().unwrap_or(0.0).round() as u32,
        power_w: parts[5].parse().unwrap_or(0.0),
    })
}

impl LocalLlmTracker {
    fn gpu_stats(&mut self) -> Option<GpuStats> {
        let should_refresh = self
            .last_gpu_at
            .map(|t| t.elapsed() >= Duration::from_secs(3))
            .unwrap_or(true);
        if should_refresh {
            self.last_gpu_at = Some(Instant::now());
            self.cached_gpu = fetch_nvidia_gpu();
        }
        self.cached_gpu.clone()
    }

    pub fn poll(&mut self) -> LocalLlmStatus {
        let agent = make_agent();

        if let Some(mut st) = self.poll_polystrata(&agent) {
            st.gpu = self.gpu_stats();
            return st;
        }
        if let Some(mut st) = self.poll_llama_server(&agent) {
            st.gpu = self.gpu_stats();
            return st;
        }
        if let Some(mut st) = self.poll_ollama(&agent) {
            st.gpu = self.gpu_stats();
            return st;
        }
        if let Some(mut st) = self.poll_lmstudio(&agent) {
            st.gpu = self.gpu_stats();
            return st;
        }

        // Reset cached metadata when server stops
        self.cached_meta = None;
        self.last_model_meta_at = None;
        self.last_task_id = None;
        self.last_sample_at = None;
        LocalLlmStatus::default()
    }

    fn poll_polystrata(&mut self, agent: &ureq::Agent) -> Option<LocalLlmStatus> {
        let mut resp = agent.get("http://127.0.0.1:8080/metrics").call().ok()?;
        if resp.status().as_u16() >= 400 {
            return None;
        }
        let body = resp.body_mut().read_to_string().ok()?;
        let parsed: StrataMetricsResp = serde_json::from_str(&body).ok()?;
        if parsed.engine.model.is_empty() || parsed.live.state == "unloaded" {
            return None;
        }

        let phase = match parsed.live.state.as_str() {
            "generating" => LocalLlmPhase::Generating,
            "reading" => LocalLlmPhase::Prefill,
            _ => LocalLlmPhase::Idle,
        };
        let last_req = parsed.requests.first();

        if let Some(t) = parsed.live.tok_s.or(parsed.live.tok_s_mean) {
            self.ema_gen_tps = Some(t);
        } else if let Some(t) = last_req.and_then(|r| r.decode_tok_s) {
            self.ema_gen_tps = Some(t);
        }

        if let Some(pp) = parsed.live.prefill_tok_s_mean {
            self.ema_prompt_tps = Some(pp);
        } else if let Some(pp) = last_req.and_then(|r| r.prefill_tok_s) {
            self.ema_prompt_tps = Some(pp);
        }

        let decoded_tokens = parsed
            .live
            .generated
            .or_else(|| last_req.and_then(|r| r.generated))
            .unwrap_or(0);
        let prompt_used = parsed
            .live
            .prompt_tokens
            .or(parsed.live.prompt_read)
            .or_else(|| last_req.and_then(|r| r.prompt_tokens))
            .unwrap_or(0);
        let ctx_used = prompt_used + decoded_tokens;
        let ctx_max = if parsed.engine.max_context > 0 {
            parsed.engine.max_context
        } else {
            parsed.engine.context
        };

        Some(LocalLlmStatus {
            active: true,
            backend: "PolyStrata".into(),
            model_name: parsed.engine.model,
            quant: String::new(),
            model_size_gb: None,
            phase,
            gen_tps: self.ema_gen_tps,
            prompt_tps: self.ema_prompt_tps,
            ctx_used,
            ctx_max,
            decoded_tokens,
            gpu: None,
            ..Default::default()
        })
    }

    fn poll_llama_server(&mut self, agent: &ureq::Agent) -> Option<LocalLlmStatus> {
        let need_meta = self.cached_meta.is_none()
            || self
                .last_model_meta_at
                .map(|t| t.elapsed() >= Duration::from_secs(20))
                .unwrap_or(true);

        if need_meta {
            let mut resp = agent.get("http://127.0.0.1:8080/v1/models").call().ok()?;
            if resp.status().as_u16() >= 400 {
                return None;
            }
            let body = resp.body_mut().read_to_string().ok()?;
            let parsed: LlamaModelsResp = serde_json::from_str(&body).ok()?;
            let m = parsed.data.into_iter().next()?;
            let (quant, size_gb, n_ctx) = if let Some(meta) = m.meta {
                let sz = if meta.size > 0 {
                    Some(meta.size as f32 / (1024.0 * 1024.0 * 1024.0))
                } else {
                    None
                };
                (short_quant(&meta.ftype), sz, meta.n_ctx)
            } else {
                (String::new(), None, 0)
            };
            self.cached_meta = Some((m.id, quant, size_gb, n_ctx));
            self.last_model_meta_at = Some(Instant::now());
        }

        let (model_name, quant, model_size_gb, meta_ctx) = self.cached_meta.clone()?;

        // Query /slots for live processing + token throughput
        let mut resp = match agent.get("http://127.0.0.1:8080/slots").call() {
            Ok(r) if r.status().as_u16() < 400 => r,
            _ => {
                // Server might have stopped since last meta fetch
                self.cached_meta = None;
                return None;
            }
        };
        let slots_body = resp.body_mut().read_to_string().ok()?;
        let slots: Vec<LlamaSlot> = serde_json::from_str(&slots_body).unwrap_or_default();

        // Pick active processing slot, or slot 0
        let slot = slots
            .iter()
            .find(|s| s.is_processing)
            .or_else(|| slots.first());

        let now = Instant::now();
        let mut phase = LocalLlmPhase::Idle;
        let mut ctx_used = 0u64;
        let mut ctx_max = meta_ctx;
        let mut decoded_tokens = 0u64;

        if let Some(s) = slot {
            if s.n_ctx > 0 {
                ctx_max = s.n_ctx;
            }
            let n_decoded = s.next_token.first().map(|nt| nt.n_decoded).unwrap_or(0);
            decoded_tokens = n_decoded;
            ctx_used = s.n_prompt_tokens.max(s.n_prompt_tokens_processed) + n_decoded;

            if s.is_processing {
                let same_task = self.last_task_id == Some(s.id_task);
                if let (true, Some(prev_at)) = (same_task, self.last_sample_at) {
                    let dt = now.duration_since(prev_at).as_secs_f32();
                    if dt >= 0.2 {
                        if n_decoded > self.last_decoded {
                            let inst = (n_decoded - self.last_decoded) as f32 / dt;
                            self.ema_gen_tps = Some(match self.ema_gen_tps {
                                Some(prev) => prev * 0.55 + inst * 0.45,
                                None => inst,
                            });
                            phase = LocalLlmPhase::Generating;
                        } else if n_decoded == 0 && s.n_prompt_tokens_processed > self.last_prompt_proc {
                            let inst = (s.n_prompt_tokens_processed - self.last_prompt_proc) as f32 / dt;
                            self.ema_prompt_tps = Some(match self.ema_prompt_tps {
                                Some(prev) => prev * 0.5 + inst * 0.5,
                                None => inst,
                            });
                            phase = LocalLlmPhase::Prefill;
                        } else {
                            phase = if n_decoded > 0 {
                                LocalLlmPhase::Generating
                            } else {
                                LocalLlmPhase::Prefill
                            };
                        }
                    } else {
                        phase = if n_decoded > 0 {
                            LocalLlmPhase::Generating
                        } else {
                            LocalLlmPhase::Prefill
                        };
                    }
                } else {
                    phase = if n_decoded > 0 {
                        LocalLlmPhase::Generating
                    } else {
                        LocalLlmPhase::Prefill
                    };
                }
                self.last_task_id = Some(s.id_task);
                self.last_decoded = n_decoded;
                self.last_prompt_proc = s.n_prompt_tokens_processed;
                self.last_sample_at = Some(now);
            } else {
                self.last_sample_at = None;
            }
        }

        Some(LocalLlmStatus {
            active: true,
            backend: "llama.cpp".into(),
            model_name,
            quant,
            model_size_gb,
            phase,
            gen_tps: self.ema_gen_tps,
            prompt_tps: self.ema_prompt_tps,
            ctx_used,
            ctx_max,
            decoded_tokens,
            gpu: None,
            ..Default::default()
        })
    }

    fn poll_ollama(&mut self, agent: &ureq::Agent) -> Option<LocalLlmStatus> {
        let mut resp = agent.get("http://127.0.0.1:11434/api/ps").call().ok()?;
        if resp.status().as_u16() >= 400 {
            return None;
        }
        let body = resp.body_mut().read_to_string().ok()?;
        let parsed: OllamaPsResp = serde_json::from_str(&body).ok()?;
        let m = parsed.models.into_iter().next()?;
        let quant = m
            .details
            .map(|d| d.quantization_level)
            .unwrap_or_default();
        let size_gb = if m.size > 0 {
            Some(m.size as f32 / (1024.0 * 1024.0 * 1024.0))
        } else {
            None
        };
        Some(LocalLlmStatus {
            active: true,
            backend: "Ollama".into(),
            model_name: m.name,
            quant,
            model_size_gb: size_gb,
            phase: LocalLlmPhase::Idle,
            gen_tps: None,
            prompt_tps: None,
            ctx_used: 0,
            ctx_max: m.context_length,
            decoded_tokens: 0,
            gpu: None,
            ..Default::default()
        })
    }

    fn poll_lmstudio(&mut self, agent: &ureq::Agent) -> Option<LocalLlmStatus> {
        let mut resp = agent.get("http://127.0.0.1:1234/api/v0/models").call().ok()?;
        if resp.status().as_u16() >= 400 {
            return None;
        }
        let body = resp.body_mut().read_to_string().ok()?;
        let parsed: LmStudioResp = serde_json::from_str(&body).ok()?;
        let m = parsed
            .data
            .into_iter()
            .find(|m| m.state.eq_ignore_ascii_case("loaded"))?;
        Some(LocalLlmStatus {
            active: true,
            backend: "LM Studio".into(),
            model_name: m.id,
            quant: m.quantization,
            model_size_gb: None,
            phase: LocalLlmPhase::Idle,
            gen_tps: None,
            prompt_tps: None,
            ctx_used: 0,
            ctx_max: m.max_context_length,
            decoded_tokens: 0,
            gpu: None,
            ..Default::default()
        })
    }
}
