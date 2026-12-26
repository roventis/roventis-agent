//! OpenAI-compatible local LLM client: streaming SSE, native tool_calls.
//! Backends: LM Studio / KoboldCpp / custom endpoint. Built-in GGUF: interface only —
//! llama-cpp-2/mistral.rs would compile llama.cpp C++ into the exe (tens of MB, CUDA
//! variants, breaks cargo-xwin cross-build), defeating "lightweight". The same .gguf
//! file loads in LM Studio; gguf backend returns exact setup steps instead of faking it.
use futures_util::StreamExt;
use serde_json::{json, Value};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

#[derive(Clone, Debug, Default)]
pub struct ToolCall {
    pub id: String,
    pub name: String,
    pub arguments: Value,
}

#[derive(Clone, Debug, Default)]
pub struct ChatResult {
    pub content: String,
    pub tool_calls: Vec<ToolCall>,
}

#[derive(Clone)]
pub struct LlmClient {
    pub endpoint: String,
    pub model: String,
    pub api_key: String,
    pub backend: String,
    pub gguf_path: String,
    http: reqwest::Client,
}

impl LlmClient {
    pub fn new(cfg: &crate::config::Config) -> Self {
        Self {
            endpoint: cfg.endpoint.trim_end_matches('/').to_string(),
            model: cfg.model.clone(),
            api_key: cfg.api_key.clone(),
            backend: cfg.backend.clone(),
            gguf_path: cfg.gguf_path.clone(),
            http: reqwest::Client::new(),
        }
    }
    fn gguf_error(&self) -> String {
        format!(
            "Built-in GGUF engine is not bundled (lightweight build). Your file: {}. \
                 Load that exact .gguf in LM Studio, start its server, set Backend=LM Studio — \
                 same model, same app. No Ollama needed.",
            self.gguf_path
        )
    }
    fn req(&self, r: reqwest::RequestBuilder) -> reqwest::RequestBuilder {
        if self.api_key.is_empty() {
            r
        } else {
            r.bearer_auth(&self.api_key)
        }
    }
    pub async fn list_models(&self) -> Result<Vec<String>, String> {
        if self.backend == "gguf" {
            return Err(self.gguf_error());
        }
        let resp = self.req(self.http.get(format!("{}/models", self.endpoint)))
            .timeout(std::time::Duration::from_secs(10)).send().await
            .map_err(|e| format!("Cannot reach {}/models — is LM Studio/KoboldCpp running with the model loaded? ({e})", self.endpoint))?;
        let v: Value = resp.json().await.map_err(|e| e.to_string())?;
        Ok(v["data"]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|m| m["id"].as_str().map(String::from))
                    .collect()
            })
            .unwrap_or_default())
    }
    pub async fn test_connection(&self) -> (bool, String) {
        match self.list_models().await {
            Ok(m) if !m.is_empty() => (
                true,
                format!("Connected. Models: {}", m[..m.len().min(8)].join(", ")),
            ),
            Ok(_) => (
                true,
                "Connected, but no model loaded. Load the Qwen3 GGUF first.".into(),
            ),
            Err(e) => (false, e),
        }
    }

    pub async fn chat<F: FnMut(&str)>(
        &self,
        messages: &[Value],
        tools: Option<&[Value]>,
        temperature: f32,
        max_tokens: Option<u32>,
        cancel: &Arc<AtomicBool>,
        mut on_token: F,
    ) -> Result<ChatResult, String> {
        if self.backend == "gguf" {
            return Err(self.gguf_error());
        }
        let mut payload = json!({"model": self.model, "messages": messages,
                                 "temperature": temperature, "stream": true});
        if let Some(mt) = max_tokens {
            payload["max_tokens"] = json!(mt);
        }
        if let Some(t) = tools {
            if !t.is_empty() {
                payload["tools"] = json!(t);
                payload["tool_choice"] = json!("auto");
            }
        }
        let resp = self
            .req(
                self.http
                    .post(format!("{}/chat/completions", self.endpoint)),
            )
            .json(&payload)
            .send()
            .await
            .map_err(|e| {
                format!(
                    "Cannot reach {} — start the local server and load the model. ({e})",
                    self.endpoint
                )
            })?;
        if !resp.status().is_success() {
            let code = resp.status();
            let body = resp.text().await.unwrap_or_default();
            return Err(format!(
                "Server HTTP {code}: {}",
                &body[..body.len().min(500)]
            ));
        }
        let mut result = ChatResult::default();
        let mut tc_parts: std::collections::BTreeMap<i64, (String, String, String)> =
            Default::default();
        let mut stream = resp.bytes_stream();
        let mut buf = String::new();
        while let Some(chunk) = stream.next().await {
            if cancel.load(Ordering::Relaxed) {
                break;
            }
            let chunk = chunk.map_err(|e| e.to_string())?;
            buf.push_str(&String::from_utf8_lossy(&chunk));
            while let Some(pos) = buf.find('\n') {
                let line: String = buf.drain(..=pos).collect();
                let line = line.trim();
                let Some(data) = line.strip_prefix("data:") else {
                    continue;
                };
                let data = data.trim();
                if data == "[DONE]" {
                    continue;
                }
                let Ok(v) = serde_json::from_str::<Value>(data) else {
                    continue;
                }; // skip malformed chunk
                let delta = &v["choices"][0]["delta"];
                if let Some(text) = delta["content"].as_str() {
                    if !text.is_empty() {
                        result.content.push_str(text);
                        on_token(text);
                    }
                }
                if let Some(tcs) = delta["tool_calls"].as_array() {
                    for tc in tcs {
                        let idx = tc["index"].as_i64().unwrap_or(0);
                        let slot = tc_parts.entry(idx).or_default();
                        if let Some(id) = tc["id"].as_str() {
                            slot.0 = id.into();
                        }
                        if let Some(n) = tc["function"]["name"].as_str() {
                            slot.1.push_str(n);
                        }
                        if let Some(a) = tc["function"]["arguments"].as_str() {
                            slot.2.push_str(a);
                        }
                    }
                }
            }
        }
        for (idx, (id, name, args)) in tc_parts {
            if name.is_empty() {
                continue;
            }
            let arguments =
                serde_json::from_str::<Value>(&args).unwrap_or_else(|_| json!({"_raw": args}));
            result.tool_calls.push(ToolCall {
                id: if id.is_empty() {
                    format!("call_{idx}")
                } else {
                    id
                },
                name,
                arguments,
            });
        }
        Ok(result)
    }

    /// What's-on-my-screen: sends screenshot to the configured endpoint as image_url.
    /// Only works if the loaded model is vision-capable; caller labels unavailable otherwise.
    pub async fn chat_vision(&self, prompt: &str, png_base64: &str) -> Result<String, String> {
        let messages = vec![json!({"role":"user","content":[
            {"type":"text","text":prompt},
            {"type":"image_url","image_url":{"url":format!("data:image/png;base64,{png_base64}")}}]})];
        let cancel = Arc::new(AtomicBool::new(false));
        Ok(self
            .chat(&messages, None, 0.3, Some(1024), &cancel, |_| {})
            .await?
            .content)
    }
}

pub fn base64_encode(data: &[u8]) -> String {
    const T: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(data.len() * 4 / 3 + 4);
    for c in data.chunks(3) {
        let b = [c[0], *c.get(1).unwrap_or(&0), *c.get(2).unwrap_or(&0)];
        out.push(T[(b[0] >> 2) as usize] as char);
        out.push(T[(((b[0] & 3) << 4) | (b[1] >> 4)) as usize] as char);
        out.push(if c.len() > 1 {
            T[(((b[1] & 15) << 2) | (b[2] >> 6)) as usize] as char
        } else {
            '='
        });
        out.push(if c.len() > 2 {
            T[(b[2] & 63) as usize] as char
        } else {
            '='
        });
    }
    out
}
