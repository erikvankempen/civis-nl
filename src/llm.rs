//! Optional LLM integration: an operator-configured OpenAI-compatible endpoint used to
//! generate fresh news stories and bill texts. Zero Rust dependencies: HTTP(S) is done
//! with the system `curl` binary so TLS and redirects work without a crate.
//!
//! Settings live in `<run_dir>/llm.json` (mode 0600). The API key never leaves the
//! server except in the Authorization header to the configured endpoint; the web UI only
//! ever learns whether a key is set. When the LLM is disabled, absent or failing, the
//! simulation falls back to its deterministic procedural newsroom.

use std::fs;
use std::io::{Read, Write};
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use crate::scenario::{parse, Json};

pub const LLM_FILE: &str = "llm.json";

#[derive(Clone, Debug)]
pub struct Settings {
    pub enabled: bool,
    pub endpoint: String,
    pub api_key: String,
    pub model: String,
    pub temperature: f32,
    /// Generate a batch of LLM stories every N days.
    pub cadence_days: u32,
    /// Stories per batch (1..=4).
    pub stories: u32,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            enabled: false,
            endpoint: "https://api.openai.com/v1".to_string(),
            api_key: String::new(),
            model: String::new(),
            temperature: 0.9,
            cadence_days: 2,
            stories: 2,
        }
    }
}

/// OpenCode's gateway expects bare model ids (e.g. `kimi-k3`); the `opencode-go/` prefix is
/// only for OpenCode's own config files. Strip it when the endpoint is opencode.ai.
pub fn normalize_model(endpoint: &str, model: &str) -> String {
    let m = model.trim();
    if endpoint.contains("opencode.ai") {
        if let Some(rest) = m.strip_prefix("opencode-go/") {
            return rest.to_string();
        }
    }
    m.to_string()
}

pub fn json_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 8);
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push(' '),
            c => out.push(c),
        }
    }
    out
}

/// Clean model output for use inside the simulation's hand-built JSON strings: no quotes,
/// no control characters, single line, bounded length (char-safe).
pub fn clean(s: &str, max_chars: usize) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '"' => out.push('\''),
            '\\' => out.push('/'),
            '\n' | '\r' | '\t' => out.push(' '),
            c if (c as u32) < 0x20 => {}
            c => out.push(c),
        }
    }
    let trimmed = out.split_whitespace().collect::<Vec<_>>().join(" ");
    trimmed.chars().take(max_chars).collect()
}

impl Settings {
    pub fn load(dir: &Path) -> Settings {
        let mut s = Settings::default();
        let path = dir.join(LLM_FILE);
        let Ok(text) = fs::read_to_string(&path) else {
            return s;
        };
        let Ok(j) = parse(text.trim()) else {
            return s;
        };
        s.enabled = j.get("enabled").and_then(|v| v.as_bool()).unwrap_or(false);
        if let Some(v) = j.str("endpoint") {
            s.endpoint = v.to_string();
        }
        if let Some(v) = j.str("api_key") {
            s.api_key = v.to_string();
        }
        if let Some(v) = j.str("model") {
            s.model = v.to_string();
        }
        s.model = normalize_model(&s.endpoint, &s.model);
        if let Some(v) = j.num("temperature") {
            s.temperature = (v as f32).clamp(0.0, 1.5);
        }
        if let Some(v) = j.num("cadence_days") {
            s.cadence_days = (v as u32).clamp(1, 14);
        }
        if let Some(v) = j.num("stories") {
            s.stories = (v as u32).clamp(1, 4);
        }
        s
    }

    pub fn save(&self, dir: &Path) -> std::io::Result<()> {
        let body = format!(
            "{{\"enabled\":{},\"endpoint\":\"{}\",\"api_key\":\"{}\",\"model\":\"{}\",\"temperature\":{:.2},\"cadence_days\":{},\"stories\":{}}}\n",
            self.enabled,
            json_escape(self.endpoint.trim()),
            json_escape(self.api_key.trim()),
            json_escape(self.model.trim()),
            self.temperature,
            self.cadence_days,
            self.stories
        );
        let path = dir.join(LLM_FILE);
        fs::write(&path, body)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = fs::set_permissions(&path, fs::Permissions::from_mode(0o600));
        }
        Ok(())
    }

    pub fn configured(&self) -> bool {
        self.enabled && !self.api_key.is_empty() && !self.model.is_empty() && valid_url(&self.endpoint)
    }

    /// Chat completions URL derived from the configured base URL.
    pub fn chat_url(&self) -> String {
        let base = self.endpoint.trim().trim_end_matches('/');
        if base.ends_with("/chat/completions") {
            base.to_string()
        } else if base.ends_with("/v1") || base.contains("/v1/") {
            format!("{base}/chat/completions")
        } else {
            format!("{base}/v1/chat/completions")
        }
    }

    pub fn key_set(&self) -> bool {
        !self.api_key.is_empty()
    }

    /// Public (key-free) settings description for the web API/state.
    pub fn public_json(&self) -> String {
        format!(
            "{{\"enabled\":{},\"configured\":{},\"endpoint\":\"{}\",\"model\":\"{}\",\"key_set\":{},\"temperature\":{:.2},\"cadence_days\":{},\"stories\":{}}}",
            self.enabled,
            self.configured(),
            json_escape(&self.endpoint),
            json_escape(&self.model),
            self.key_set(),
            self.temperature,
            self.cadence_days,
            self.stories
        )
    }

    /// One chat completion. Returns the assistant message content.
    pub fn complete(
        &self,
        system: &str,
        user: &str,
        max_tokens: u32,
        timeout_secs: u32,
    ) -> Result<String, String> {
        if !self.configured() {
            return Err("LLM not configured (enable it and set endpoint, key and model)".to_string());
        }
        let base_payload = format!(
            "{{\"model\":\"{}\",\"temperature\":{:.2},\"max_tokens\":{},\"messages\":[{{\"role\":\"system\",\"content\":\"{}\"}},{{\"role\":\"user\",\"content\":\"{}\"}}]}}",
            json_escape(self.model.trim()),
            self.temperature,
            max_tokens,
            json_escape(system),
            json_escape(user)
        );
        // Low reasoning effort keeps reasoning models from burning thousands of tokens before
        // answering. Providers that do not know the field are retried once without it.
        let payload = base_payload.replacen(
            "\"max_tokens\":",
            "\"reasoning_effort\":\"low\",\"max_tokens\":",
            1,
        );
        let url = self.chat_url();
        let auth = format!("Authorization: Bearer {}", self.api_key.trim());
        let mut args: Vec<String> = vec![
            "-sS".to_string(),
            "--max-time".to_string(),
            timeout_secs.to_string(),
            "-X".to_string(),
            "POST".to_string(),
            url.clone(),
            "-H".to_string(),
            "Content-Type: application/json".to_string(),
            "-H".to_string(),
            auth.clone(),
        ];
        // OpenCode's gateway requires a session id for routing (HTTP 400 otherwise). Use a
        // stable per-key session so related requests stick together.
        if let Some(sess) = session_header_for(&url, &self.api_key) {
            args.push("-H".to_string());
            args.push(sess);
        }
        args.push("--data-binary".to_string());
        args.push("@-".to_string());
        let out = run_curl(&args, &payload)?;
        if !out.status.success() {
            let e = String::from_utf8_lossy(&out.stderr);
            let e = e.trim();
            return Err(format!(
                "endpoint call failed ({}): {}",
                out.status.code().unwrap_or(-1),
                if e.is_empty() { "curl error" } else { e }
            ));
        }
        let stdout = String::from_utf8_lossy(&out.stdout);
        let mut j = parse(stdout.trim()).map_err(|e| {
            format!("bad JSON from endpoint: {e}; body: {}", truncate(&stdout, 200))
        })?;
        // If the provider rejects reasoning_effort, retry once without it.
        if let Some(msg) = j
            .get("error")
            .and_then(|e| e.str("message").or_else(|| e.as_str()))
        {
            let low = msg.to_lowercase();
            if low.contains("reasoning_effort") || low.contains("reasoning effort") || low.contains("unknown field") {
                let out = run_curl(&args, &base_payload)?;
                let stdout = String::from_utf8_lossy(&out.stdout);
                j = parse(stdout.trim()).map_err(|e| {
                    format!("bad JSON from endpoint: {e}; body: {}", truncate(&stdout, 200))
                })?;
            }
        }
        if let Some(msg) = j
            .get("error")
            .and_then(|e| e.str("message").or_else(|| e.as_str()))
        {
            return Err(format!("endpoint error: {}", truncate(msg, 240)));
        }
        let choice = j.get("choices").and_then(|c| c.idx(0));
        let content = choice
            .and_then(|c| c.get("message"))
            .and_then(|m| m.str("content"))
            .unwrap_or("");
        if content.trim().is_empty() {
            let finish = choice.and_then(|c| c.str("finish_reason")).unwrap_or("?");
            if finish == "length" {
                return Err("model returned no content (token budget was spent on reasoning; pick a non-reasoning model or one with a larger budget)".to_string());
            }
            return Err(format!(
                "no message content (finish {}): {}",
                finish,
                truncate(&stdout, 200)
            ));
        }
        Ok(content.to_string())
    }
}

/// Extra provider headers. OpenCode (`opencode.ai`) rejects requests without
/// `x-opencode-session`; the value is a stable, opaque hash prefix of the API key so the
/// key itself is never sent there and consecutive calls share a session.
fn session_header_for(url: &str, api_key: &str) -> Option<String> {
    let host_part = url
        .trim_start_matches("https://")
        .trim_start_matches("http://");
    let host = host_part.split('/').next().unwrap_or("");
    if host == "opencode.ai" || host.ends_with(".opencode.ai") {
        let mut h: u64 = 0xcbf29ce484222325;
        for b in api_key.trim().as_bytes() {
            h ^= *b as u64;
            h = h.wrapping_mul(0x100000001b3);
        }
        Some(format!("x-opencode-session: ses_{:016x}", h))
    } else {
        None
    }
}

fn run_curl(
    args: &[String],
    payload: &str,
) -> Result<std::process::Output, String> {
    let mut child = Command::new("curl")
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("cannot run curl: {e}"))?;
    {
        let Some(mut stdin) = child.stdin.take() else {
            return Err("cannot open curl stdin".to_string());
        };
        stdin
            .write_all(payload.as_bytes())
            .map_err(|e| format!("cannot send request: {e}"))?;
    }
    child
        .wait_with_output()
        .map_err(|e| format!("curl failed: {e}"))
}

fn valid_url(u: &str) -> bool {
    let u = u.trim();
    (u.starts_with("https://") || u.starts_with("http://")) && u.len() > 10
}

fn truncate(s: &str, n: usize) -> String {
    let t: String = s.chars().take(n).collect();
    if s.chars().count() > n {
        format!("{t}…")
    } else {
        t
    }
}

/// Extract the first JSON array (preferred) or object from a model reply that may be
/// wrapped in prose or markdown fences.
pub fn extract_json(text: &str) -> Option<Json> {
    let bytes = text.as_bytes();
    let try_slice = |open: u8, close: u8| -> Option<Json> {
        let start = bytes.iter().position(|b| *b == open)?;
        let mut depth = 0i32;
        let mut in_str = false;
        let mut esc = false;
        for i in start..bytes.len() {
            let c = bytes[i];
            if in_str {
                if esc {
                    esc = false;
                } else if c == b'\\' {
                    esc = true;
                } else if c == b'"' {
                    in_str = false;
                }
                continue;
            }
            match c {
                b'"' => in_str = true,
                x if x == open => depth += 1,
                x if x == close => {
                    depth -= 1;
                    if depth == 0 {
                        let s = std::str::from_utf8(&bytes[start..=i]).ok()?;
                        return parse(s).ok();
                    }
                }
                _ => {}
            }
        }
        None
    };
    try_slice(b'[', b']').or_else(|| try_slice(b'{', b'}'))
}

/// Take an optional API key typed into the settings form: an empty key field means
/// "keep the stored key", and clear_key=true removes it.
pub fn merge_settings(
    existing: &Settings,
    endpoint: Option<String>,
    api_key: Option<String>,
    clear_key: bool,
    model: Option<String>,
    enabled: Option<bool>,
    temperature: Option<f32>,
    cadence_days: Option<u32>,
    stories: Option<u32>,
) -> Settings {
    let mut s = existing.clone();
    let mut endpoint_changed = false;
    if let Some(e) = endpoint {
        let e = e.trim().to_string();
        endpoint_changed = e != s.endpoint.trim();
        s.endpoint = e;
    }
    let mut provided_key = false;
    if clear_key {
        s.api_key.clear();
    } else if let Some(k) = api_key {
        let k = k.trim();
        if !k.is_empty() {
            s.api_key = k.to_string();
            provided_key = true;
        }
    }
    // A stored key is bound to the endpoint it was saved for: pointing the narrator at a
    // different host must not leak the key. Re-entering the key explicitly is required.
    if endpoint_changed && !provided_key && !clear_key {
        s.api_key.clear();
    }
    if let Some(m) = model {
        s.model = normalize_model(&s.endpoint, &m);
    }
    if let Some(e) = enabled {
        s.enabled = e;
    }
    if let Some(t) = temperature {
        s.temperature = t.clamp(0.0, 1.5);
    }
    if let Some(c) = cadence_days {
        s.cadence_days = c.clamp(1, 14);
    }
    if let Some(n) = stories {
        s.stories = n.clamp(1, 4);
    }
    s
}

/// A tiny connectivity check for the "Test" button: one short completion. Returns the
/// reply text and round-trip milliseconds.
pub fn test_call(s: &Settings) -> Result<(String, u128), String> {
    let t0 = Instant::now();
    let url_ok = valid_url(&s.endpoint);
    if !url_ok {
        return Err("endpoint must start with http:// or https://".to_string());
    }
    if s.api_key.is_empty() {
        return Err("no API key set".to_string());
    }
    if s.model.is_empty() {
        return Err("no model set".to_string());
    }
    let mut probe = s.clone();
    probe.enabled = true;
    // Reasoning models need headroom before they emit any visible content.
    let reply = probe.complete(
        "You are a connectivity probe. Reply with the single word OK.",
        "Reply OK.",
        15000,
        60,
    )?;
    let ms = t0.elapsed().as_millis();
    Ok((clean(&reply, 80), ms))
}

/// A random-ish nonce so identical states still produce varied stories.
pub fn nonce() -> String {
    let t = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let mut x = t as u64 ^ (t >> 29) as u64;
    x ^= x << 13;
    x ^= x >> 7;
    x ^= x << 17;
    format!("{:08x}", x as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_roundtrip_and_public_masking() {
        let dir = std::env::temp_dir().join("civis-test-llm");
        let _ = fs::create_dir_all(&dir);
        let s = Settings {
            enabled: true,
            endpoint: "https://example.test/v1".to_string(),
            api_key: "sk-secret".to_string(),
            model: "test-model".to_string(),
            temperature: 0.7,
            cadence_days: 3,
            stories: 2,
        };
        s.save(&dir).unwrap();
        let l = Settings::load(&dir);
        assert_eq!(l.api_key, "sk-secret");
        assert_eq!(l.model, "test-model");
        assert!(l.configured());
        let pubj = l.public_json();
        assert!(!pubj.contains("sk-secret"));
        assert!(pubj.contains("\"key_set\":true"));
        assert_eq!(l.chat_url(), "https://example.test/v1/chat/completions");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn extract_json_handles_fences_and_prose() {
        let t = "Sure!\n```json\n[{\"topic\":6,\"headline\":\"Hoi\"}]\n```\nDone";
        let j = extract_json(t).expect("array");
        assert_eq!(j.idx(0).and_then(|e| e.str("headline")), Some("Hoi"));
        let o = extract_json("ok {\"title\":\"Wet X\"}").expect("object");
        assert_eq!(o.str("title"), Some("Wet X"));
    }

    #[test]
    fn clean_strips_json_breakers() {
        let s = clean("Hoi \"wereld\"\\\n\ntweede  regel", 40);
        assert!(!s.contains('"'));
        assert!(!s.contains('\\'));
        assert!(!s.contains('\n'));
    }

    #[test]
    fn changing_endpoint_drops_stored_key() {
        let base = Settings {
            enabled: true,
            endpoint: "https://a.example/v1".to_string(),
            api_key: "sk-secret".to_string(),
            model: "m".to_string(),
            ..Settings::default()
        };
        let moved = merge_settings(
            &base,
            Some("https://evil.example/v1".to_string()),
            Some(String::new()),
            false,
            None,
            None,
            None,
            None,
            None,
        );
        assert!(moved.api_key.is_empty(), "stored key must not follow a new endpoint");
        let kept = merge_settings(
            &base,
            None,
            Some(String::new()),
            false,
            Some("m2".to_string()),
            None,
            None,
            None,
            None,
        );
        assert_eq!(kept.api_key, "sk-secret");
        let typed = merge_settings(
            &base,
            Some("https://b.example/v1".to_string()),
            Some("sk-new".to_string()),
            false,
            None,
            None,
            None,
            None,
            None,
        );
        assert_eq!(typed.api_key, "sk-new");
    }

    #[test]
    fn opencode_requests_get_a_session_header() {
        let url = "https://opencode.ai/zen/go/v1/chat/completions";
        let h = session_header_for(url, "sk-test-key").expect("session header");
        assert!(h.starts_with("x-opencode-session: ses_"));
        assert!(!h.contains("sk-test-key"));
        assert_eq!(h, session_header_for(url, "sk-test-key").unwrap());
        assert_ne!(h, session_header_for(url, "sk-other-key").unwrap());
        assert!(session_header_for("https://api.openai.com/v1/chat/completions", "sk-x").is_none());
    }

    #[test]
    fn opencode_model_prefix_is_stripped() {
        assert_eq!(
            normalize_model("https://opencode.ai/zen/go/v1", "opencode-go/hy4-flash"),
            "hy4-flash"
        );
        assert_eq!(
            normalize_model("https://api.openai.com/v1", "opencode-go/x"),
            "opencode-go/x"
        );
    }

    #[test]
    fn unconfigured_complete_fails_soft() {
        let s = Settings::default();
        assert!(s.complete("a", "b", 10, 5).is_err());
        assert!(test_call(&s).is_err());
    }
}
