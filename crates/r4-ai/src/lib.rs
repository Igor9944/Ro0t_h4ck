//! Backend-only NVIDIA model discovery and chat client.
//!
//! No model identifier is hardcoded: available models are discovered from the
//! provider's `/models` endpoint at connection time and selected dynamically.

use r4_common::normalize_ai_endpoint;
use r4_domain::console::ScanOutcome;
use serde::{Deserialize, Serialize};
use std::time::Duration;
use thiserror::Error;

pub mod vault;
pub use vault::{SecretVault, VaultError};

/// Maximum number of model identifiers kept from a catalog response.
const MAX_CATALOG_MODELS: usize = 500;
/// Maximum characters of scan context sent per scan.
pub const MAX_CONTEXT_PER_SCAN: usize = 12_000;
/// Maximum total scan context characters sent per request.
pub const MAX_CONTEXT_TOTAL: usize = 32_000;
/// Maximum recent chat turns forwarded to the provider.
pub const MAX_HISTORY_TURNS: usize = 12;

/// Errors returned by AI provider operations. Messages never contain API keys.
#[derive(Debug, Error)]
pub enum AiError {
    /// Endpoint URL is invalid or unsafe.
    #[error("point de terminaison IA invalide: {0}")]
    InvalidEndpoint(String),
    /// No API key is configured.
    #[error("aucune clé API NVIDIA n'est configurée côté backend")]
    MissingKey,
    /// Network transport failed.
    #[error("requête vers le fournisseur IA impossible: {0}")]
    Transport(String),
    /// Provider returned a non-success HTTP status.
    #[error("le fournisseur IA a répondu HTTP {status}: {message}")]
    Api { status: u16, message: String },
    /// Provider response could not be interpreted.
    #[error("réponse du fournisseur IA invalide: {0}")]
    Protocol(String),
    /// No usable chat model was found in the catalog.
    #[error("aucun modèle de chat disponible dans le catalogue: {0}")]
    NoModel(String),
    /// Vault or secret I/O failure.
    #[error("coffre de secrets: {0}")]
    Vault(String),
    /// Invalid request input.
    #[error("requête IA invalide: {0}")]
    InvalidRequest(String),
}

/// Dynamically discovered model catalog.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ModelCatalog {
    pub models: Vec<String>,
    pub source_url: String,
    pub fetched_at_unix_ms: i64,
}

/// One chat message.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ChatMessage {
    pub role: String,
    pub content: String,
}

/// Provider chat result.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ChatCompletion {
    pub content: String,
    pub model: String,
    pub prompt_tokens: Option<u64>,
    pub completion_tokens: Option<u64>,
}

/// Remove a secret from any text before returning or logging it.
pub fn redact_secret(text: &str, secret: &str) -> String {
    if secret.is_empty() {
        return text.to_owned();
    }
    text.replace(secret, "[clé masquée]")
}

/// Build a non-reversible display hint for an API key.
pub fn mask_key(secret: &str) -> String {
    let trimmed = secret.trim();
    if trimmed.chars().count() < 12 {
        "••••".to_owned()
    } else {
        let chars: Vec<char> = trimmed.chars().collect();
        let prefix: String = chars.iter().take(4).collect();
        let suffix: String = chars[chars.len() - 4..].iter().collect();
        format!("{prefix}…{suffix}")
    }
}

/// Derive the models listing URL from a chat completions endpoint.
pub fn models_url_from_endpoint(endpoint: &str) -> Result<String, AiError> {
    let normalized = normalize_ai_endpoint(endpoint).map_err(AiError::InvalidEndpoint)?;
    let base = normalized
        .strip_suffix("/chat/completions")
        .unwrap_or(&normalized);
    Ok(format!("{base}/models"))
}

/// Pick the best model from a discovered catalog, without any hardcoded model ID.
///
/// Preference order:
/// 1. Nemotron 3.5 Bolt variants actually listed by the provider;
/// 2. Nemotron 3.5 variants;
/// 3. any Nemotron chat model;
/// 4. any remaining chat-capable model.
pub fn select_auto_model(models: &[String]) -> Option<(String, String)> {
    let mut scored: Vec<(u32, &String)> = models
        .iter()
        .filter_map(|model| score_model(model).map(|score| (score, model)))
        .collect();
    scored.sort_by(|left, right| right.0.cmp(&left.0).then_with(|| left.1.cmp(right.1)));
    scored.first().map(|(score, model)| {
        let reason = if *score >= 100 {
            "sélection automatique: variante Nemotron 3.5 Bolt listée par le fournisseur".to_owned()
        } else if *score >= 60 {
            "sélection automatique: modèle Nemotron 3.5 listé par le fournisseur".to_owned()
        } else if *score >= 30 {
            "sélection automatique: modèle Nemotron listé par le fournisseur".to_owned()
        } else {
            "sélection automatique: premier modèle de chat disponible du catalogue".to_owned()
        };
        ((*model).clone(), reason)
    })
}

fn score_model(model: &str) -> Option<u32> {
    let lower = model.to_ascii_lowercase();
    if lower.is_empty() || lower.len() > 160 {
        return None;
    }
    const EXCLUDED: &[&str] = &[
        "embed",
        "embedding",
        "rerank",
        "reranker",
        "moderation",
        "guard",
        "whisper",
        "audio",
        "speech",
        "tts",
        "asr",
        "ocr",
        "diffusion",
        "image",
        "video",
        "parse",
        "reward",
        "nemoretriever",
        "clip",
        "deplot",
        "kosmos",
    ];
    if EXCLUDED.iter().any(|token| lower.contains(token)) {
        return None;
    }
    let nemotron = lower.contains("nemotron");
    let bolt = lower.contains("bolt");
    let v35 = lower.contains("3.5")
        || lower.contains("3-5")
        || lower.contains("3_5")
        || lower.contains("35b")
        || lower.contains("35");
    if nemotron && bolt && v35 {
        Some(100)
    } else if nemotron && v35 {
        Some(70)
    } else if nemotron && bolt {
        Some(60)
    } else if nemotron {
        Some(40)
    } else if lower.contains("instruct") || lower.contains("chat") {
        Some(20)
    } else {
        Some(10)
    }
}

/// Resolve the effective model from mode (`auto`/`manual`), manual selection, and catalog.
pub fn resolve_model(
    mode: &str,
    selected: Option<&str>,
    catalog: &[String],
) -> Result<(String, String), AiError> {
    match mode {
        "manual" => {
            let selected = selected
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .ok_or_else(|| AiError::InvalidRequest("modèle manuel requis".to_owned()))?;
            if !catalog.iter().any(|model| model == selected) {
                return Err(AiError::NoModel(format!(
                    "le modèle sélectionné « {selected} » n'est pas présent dans le catalogue découvert"
                )));
            }
            Ok((
                selected.to_owned(),
                "modèle sélectionné manuellement (présent dans le catalogue)".to_owned(),
            ))
        }
        "auto" | "" => select_auto_model(catalog).ok_or_else(|| {
            AiError::NoModel("catalogue vide ou modèles non-chat uniquement".to_owned())
        }),
        other => Err(AiError::InvalidRequest(format!(
            "mode de sélection inconnu: {other} (auto ou manual)"
        ))),
    }
}

/// Build a bounded, honest text representation of scans for explicit AI context sharing.
///
/// Callers must pass `explicit_activation = true` only after the user explicitly
/// confirmed sending scan data to the provider.
pub fn build_scan_context(
    outcomes: &[ScanOutcome],
    explicit_activation: bool,
) -> Result<Option<(String, Vec<String>)>, AiError> {
    if !explicit_activation {
        return Ok(None);
    }
    if outcomes.len() > 5 {
        return Err(AiError::InvalidRequest(
            "au plus 5 scans peuvent être joints au contexte".to_owned(),
        ));
    }
    let mut sections = Vec::new();
    let mut scan_ids = Vec::new();
    let mut total = 0usize;
    for outcome in outcomes {
        let remaining = MAX_CONTEXT_TOTAL.saturating_sub(total);
        if remaining < 200 {
            break;
        }
        let limit = MAX_CONTEXT_PER_SCAN.min(remaining);
        let compact = summarize_outcome(outcome);
        let bounded = truncate_chars(&compact, limit);
        total += bounded.chars().count();
        scan_ids.push(outcome.scan_id.to_string());
        sections.push(format!("Scan {}:\n{}", outcome.scan_id, bounded));
    }
    Ok(Some((sections.join("\n\n"), scan_ids)))
}

fn summarize_outcome(outcome: &ScanOutcome) -> String {
    let hosts: Vec<serde_json::Value> = outcome
        .hosts
        .iter()
        .map(|host| {
            let ports: Vec<serde_json::Value> = host
                .tcp_ports
                .iter()
                .chain(host.udp_ports.iter())
                .map(|port| {
                    serde_json::json!({
                        "port": port.port,
                        "protocol": port.protocol,
                        "state": port.state.as_str(),
                        "reason": port.reason,
                    })
                })
                .collect();
            let services: Vec<serde_json::Value> = host
                .services
                .iter()
                .map(|service| {
                    serde_json::json!({
                        "port": service.port,
                        "protocol": service.protocol,
                        "name": service.name,
                        "product": service.product,
                        "version": service.version,
                        "confidence": service.confidence,
                        "method": service.method,
                        "banner": service.banner,
                    })
                })
                .collect();
            let scripts: Vec<serde_json::Value> = host
                .scripts
                .iter()
                .map(|script| {
                    serde_json::json!({
                        "id": script.id,
                        "port": script.port,
                        "output": script.output,
                        "error": script.error,
                    })
                })
                .collect();
            serde_json::json!({
                "ip": host.ip.to_string(),
                "hostname": host.hostname,
                "availability": format!("{:?}", host.availability),
                "ports": ports,
                "services": services,
                "os": host.os,
                "scripts": scripts,
                "errors": host.errors,
            })
        })
        .collect();
    let value = serde_json::json!({
        "scan_id": outcome.scan_id.to_string(),
        "kind": outcome.kind.as_str(),
        "state": outcome.state.as_str(),
        "target_spec": outcome.target_spec,
        "policy": outcome.policy.as_str(),
        "elapsed_ms": outcome.elapsed_ms,
        "hosts": hosts,
        "warnings": outcome.warnings,
        "errors": outcome.errors,
    });
    serde_json::to_string(&value).unwrap_or_else(|_| "{}".to_owned())
}

fn truncate_chars(text: &str, limit: usize) -> String {
    if text.chars().count() <= limit {
        return text.to_owned();
    }
    let mut output: String = text.chars().take(limit.saturating_sub(16)).collect();
    output.push_str("…[tronqué]");
    output
}

/// HTTP client for an OpenAI-compatible provider (NVIDIA integrate API).
#[derive(Clone)]
pub struct AiClient {
    http: reqwest::Client,
}

impl Default for AiClient {
    fn default() -> Self {
        Self::new()
    }
}

impl AiClient {
    /// Build a client with bounded connect and request timeouts.
    pub fn new() -> Self {
        let http = reqwest::Client::builder()
            .connect_timeout(Duration::from_secs(6))
            .timeout(Duration::from_secs(45))
            .user_agent("ro0t-security-console/0.1")
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());
        Self { http }
    }

    /// Fetch the model catalog from the provider using the backend API key.
    pub async fn list_models(
        &self,
        endpoint: &str,
        api_key: &str,
        now_unix_ms: i64,
    ) -> Result<ModelCatalog, AiError> {
        if api_key.trim().is_empty() {
            return Err(AiError::MissingKey);
        }
        let url = models_url_from_endpoint(endpoint)?;
        let response = self
            .http
            .get(&url)
            .bearer_auth(api_key)
            .header("Accept", "application/json")
            .send()
            .await
            .map_err(|error| AiError::Transport(redact_secret(&error.to_string(), api_key)))?;
        let status = response.status();
        let text = response
            .text()
            .await
            .map_err(|error| AiError::Transport(redact_secret(&error.to_string(), api_key)))?;
        if !status.is_success() {
            return Err(AiError::Api {
                status: status.as_u16(),
                message: redact_secret(&summarize_error_body(&text), api_key),
            });
        }
        let payload: serde_json::Value = serde_json::from_str(&text).map_err(|error| {
            AiError::Protocol(redact_secret(
                &format!("catalogue JSON illisible: {error}"),
                api_key,
            ))
        })?;
        let mut models: Vec<String> = payload
            .get("data")
            .and_then(serde_json::Value::as_array)
            .or_else(|| payload.get("models").and_then(serde_json::Value::as_array))
            .map(|items| {
                items
                    .iter()
                    .filter_map(|item| {
                        item.get("id")
                            .and_then(serde_json::Value::as_str)
                            .or_else(|| item.get("name").and_then(serde_json::Value::as_str))
                            .map(str::trim)
                            .filter(|id| {
                                !id.is_empty()
                                    && id.len() <= 160
                                    && !id.chars().any(char::is_control)
                            })
                            .map(str::to_owned)
                    })
                    .collect()
            })
            .unwrap_or_default();
        models.sort();
        models.dedup();
        models.truncate(MAX_CATALOG_MODELS);
        if models.is_empty() {
            return Err(AiError::Protocol(
                "le catalogue du fournisseur ne contient aucun modèle".to_owned(),
            ));
        }
        Ok(ModelCatalog {
            models,
            source_url: url,
            fetched_at_unix_ms: now_unix_ms,
        })
    }

    /// Send a non-streaming chat completion request.
    pub async fn chat(
        &self,
        endpoint: &str,
        api_key: &str,
        model: &str,
        messages: &[ChatMessage],
    ) -> Result<ChatCompletion, AiError> {
        if api_key.trim().is_empty() {
            return Err(AiError::MissingKey);
        }
        let url = normalize_ai_endpoint(endpoint).map_err(AiError::InvalidEndpoint)?;
        let body = serde_json::json!({
            "model": model,
            "messages": messages,
            "temperature": 0.2,
            "top_p": 0.9,
            "max_tokens": 1024,
            "stream": false,
        });
        let response = self
            .http
            .post(&url)
            .bearer_auth(api_key)
            .header("Accept", "application/json")
            .json(&body)
            .send()
            .await
            .map_err(|error| AiError::Transport(redact_secret(&error.to_string(), api_key)))?;
        let status = response.status();
        let text = response
            .text()
            .await
            .map_err(|error| AiError::Transport(redact_secret(&error.to_string(), api_key)))?;
        if !status.is_success() {
            return Err(AiError::Api {
                status: status.as_u16(),
                message: redact_secret(&summarize_error_body(&text), api_key),
            });
        }
        let payload: serde_json::Value = serde_json::from_str(&text).map_err(|error| {
            AiError::Protocol(redact_secret(
                &format!("réponse de chat JSON illisible: {error}"),
                api_key,
            ))
        })?;
        let content = payload
            .pointer("/choices/0/message/content")
            .and_then(serde_json::Value::as_str)
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .ok_or_else(|| {
                AiError::Protocol("le fournisseur n'a renvoyé aucun contenu de réponse".to_owned())
            })?
            .chars()
            .take(40_000)
            .collect::<String>();
        let response_model = payload
            .get("model")
            .and_then(serde_json::Value::as_str)
            .unwrap_or(model)
            .to_owned();
        Ok(ChatCompletion {
            content,
            model: response_model,
            prompt_tokens: payload
                .pointer("/usage/prompt_tokens")
                .and_then(serde_json::Value::as_u64),
            completion_tokens: payload
                .pointer("/usage/completion_tokens")
                .and_then(serde_json::Value::as_u64),
        })
    }
}

/// Summarize a provider error body without leaking secrets or excessive content.
fn summarize_error_body(body: &str) -> String {
    let parsed = serde_json::from_str::<serde_json::Value>(body).ok();
    let message = parsed
        .as_ref()
        .and_then(|value| {
            value
                .pointer("/error/message")
                .and_then(serde_json::Value::as_str)
                .or_else(|| value.get("message").and_then(serde_json::Value::as_str))
                .or_else(|| value.get("detail").and_then(serde_json::Value::as_str))
        })
        .map(str::to_owned)
        .unwrap_or_else(|| body.lines().next().unwrap_or("").to_owned());
    let cleaned: String = message
        .chars()
        .filter(|ch| !ch.is_control())
        .take(300)
        .collect();
    if cleaned.trim().is_empty() {
        "erreur fournisseur sans détail".to_owned()
    } else {
        cleaned.trim().to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        io::{Read, Write},
        net::TcpListener as StdTcpListener,
        sync::{Arc, Mutex},
        thread,
        time::SystemTime,
    };

    fn sample_catalog() -> Vec<String> {
        vec![
            "nvidia/llama-3.3-70b-instruct".to_owned(),
            "nvidia/nemotron-3.5-bolt-instruct".to_owned(),
            "nvidia/nemotron-3.5-bolt-reasoning".to_owned(),
            "nvidia/nv-embed-v1".to_owned(),
            "nvidia/llama-3.1-nemotron-70b-instruct".to_owned(),
            "meta/llama-3.1-8b-instruct".to_owned(),
        ]
    }

    #[test]
    fn auto_selection_prefers_listed_nemotron_3_5_bolt_and_skips_embeddings() {
        let catalog = sample_catalog();
        let (model, reason) = select_auto_model(&catalog).unwrap();
        assert!(model.contains("nemotron-3.5-bolt"));
        assert!(reason.contains("Nemotron 3.5 Bolt"));

        let fallback = vec![
            "nvidia/nv-embed-v1".to_owned(),
            "meta/llama-3.1-8b-instruct".to_owned(),
        ];
        let (model, reason) = select_auto_model(&fallback).unwrap();
        assert_eq!(model, "meta/llama-3.1-8b-instruct");
        assert!(reason.contains("premier modèle de chat"));

        let generic = vec![
            "nvidia/nemotron-4-340b".to_owned(),
            "meta/llama-3.1-8b-instruct".to_owned(),
        ];
        let (model, _) = select_auto_model(&generic).unwrap();
        assert_eq!(model, "nvidia/nemotron-4-340b");
        assert_eq!(select_auto_model(&["nvidia/nv-embed-v1".to_owned()]), None);
    }

    #[test]
    fn manual_model_must_exist_in_discovered_catalog() {
        let catalog = sample_catalog();
        let (model, _) =
            resolve_model("manual", Some("meta/llama-3.1-8b-instruct"), &catalog).unwrap();
        assert_eq!(model, "meta/llama-3.1-8b-instruct");
        assert!(resolve_model("manual", Some("made/up-model"), &catalog).is_err());
        assert!(resolve_model("manual", None, &catalog).is_err());
        let (auto, _) = resolve_model("auto", None, &catalog).unwrap();
        assert!(auto.contains("nemotron-3.5-bolt"));
    }

    #[test]
    fn models_url_is_derived_from_chat_endpoint() {
        assert_eq!(
            models_url_from_endpoint("https://integrate.api.nvidia.com/v1/chat/completions/")
                .unwrap(),
            "https://integrate.api.nvidia.com/v1/models"
        );
        assert_eq!(
            models_url_from_endpoint("https://integrate.api.nvidia.com/v1").unwrap(),
            "https://integrate.api.nvidia.com/v1/models"
        );
        assert!(models_url_from_endpoint("http://example.com/v1").is_err());
    }

    #[test]
    fn context_is_only_built_after_activation_and_is_bounded() {
        let mut outcome = sample_outcome();
        assert_eq!(build_scan_context(&[outcome.clone()], false).unwrap(), None);
        let (context, ids) = build_scan_context(&[outcome.clone()], true)
            .unwrap()
            .unwrap();
        assert!(context.contains(&outcome.scan_id.to_string()));
        assert_eq!(ids, vec![outcome.scan_id.to_string()]);
        assert!(context.len() <= MAX_CONTEXT_PER_SCAN + 100);

        outcome.warnings = vec!["x".repeat(40_000)];
        let (bounded, _) = build_scan_context(&[outcome], true).unwrap().unwrap();
        assert!(bounded.chars().count() <= MAX_CONTEXT_PER_SCAN + 100);
        assert!(bounded.contains("tronqué"));
    }

    #[test]
    fn key_masking_and_redaction_never_expose_the_secret() {
        let secret = "nvapi-super-secret-1234567890";
        let masked = mask_key(secret);
        assert!(!masked.contains("super-secret"));
        assert!(masked.contains('…'));
        assert_eq!(mask_key("short"), "••••");
        assert_eq!(
            redact_secret(&format!("auth failed for {secret}"), secret),
            "auth failed for [clé masquée]"
        );
    }

    fn sample_outcome() -> ScanOutcome {
        use r4_domain::console::{
            ConsoleJobKind, HostScan, ObservedPortState, PortObservation, ScanJobConfig,
            ScanOutcomeState, ScanProtocol, TargetPolicy,
        };
        let ip = "127.0.0.1".parse().unwrap();
        let mut host = HostScan::new(ip);
        host.tcp_ports.push(PortObservation {
            port: 8080,
            protocol: "tcp".to_owned(),
            state: ObservedPortState::Open,
            reason: Some("connexion TCP établie".to_owned()),
            elapsed_ms: 2,
        });
        ScanOutcome {
            scan_id: uuid::Uuid::new_v4(),
            job_id: None,
            kind: ConsoleJobKind::TcpScan,
            state: ScanOutcomeState::Completed,
            cancelled: false,
            target_spec: "127.0.0.1".to_owned(),
            targets: vec![ip],
            policy: TargetPolicy::LoopbackOnly,
            config: ScanJobConfig {
                kind: ConsoleJobKind::TcpScan,
                target_spec: "127.0.0.1".to_owned(),
                targets: vec![ip],
                exclude_targets: String::new(),
                policy: TargetPolicy::LoopbackOnly,
                profile: "quick".to_owned(),
                ports: vec![8080],
                port_spec: "8080".to_owned(),
                exclude_ports: String::new(),
                protocol: ScanProtocol::Tcp,
                timeout_ms: 500,
                max_concurrency: 2,
                retries: 0,
                delay_ms: 0,
                resolve_dns: false,
                service_detection: false,
                os_detection: false,
                scan_method: "connect".to_owned(),
                scripts: Vec::new(),
                script_categories: Vec::new(),
                script_args: String::new(),
                intensity: 3,
                source_ip: None,
            },
            started_at_unix_ms: 1,
            finished_at_unix_ms: 2,
            elapsed_ms: 1,
            hosts: vec![host],
            warnings: Vec::new(),
            errors: Vec::new(),
        }
    }

    /// Minimal single-request loopback HTTP mock to verify key handling without external network.
    fn mock_server(
        status_line: &'static str,
        body: impl Into<String>,
    ) -> (String, Arc<Mutex<Vec<String>>>) {
        let body: String = body.into();
        let listener = StdTcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let captured = Arc::new(Mutex::new(Vec::new()));
        let captured_clone = captured.clone();
        thread::spawn(move || {
            if let Ok((mut stream, _)) = listener.accept() {
                let mut buffer = [0u8; 8192];
                let read = stream.read(&mut buffer).unwrap_or(0);
                captured_clone
                    .lock()
                    .unwrap()
                    .push(String::from_utf8_lossy(&buffer[..read]).into_owned());
                let response = format!(
                    "HTTP/1.1 {status_line}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = stream.write_all(response.as_bytes());
            }
        });
        (
            format!("http://127.0.0.1:{port}/v1/chat/completions"),
            captured,
        )
    }

    #[test]
    fn mocked_provider_discovery_chat_and_redaction_work() {
        let unique = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let _ = unique;
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let secret = "nvapi-test-secret-abcdef123456";

        let (endpoint, captured) = mock_server(
            "200 OK",
            r#"{"data":[{"id":"nvidia/nv-embed-v1"},{"id":"nvidia/nemotron-3.5-bolt-instruct"},{"id":"meta/llama-3.1-8b-instruct"}]}"#,
        );
        let client = AiClient::new();
        let catalog = runtime
            .block_on(client.list_models(&endpoint, secret, 42))
            .unwrap();
        assert_eq!(catalog.models.len(), 3);
        assert!(catalog.source_url.ends_with("/v1/models"));
        {
            let requests = captured.lock().unwrap();
            assert!(requests[0].contains(&format!("Bearer {secret}")));
            assert!(requests[0].starts_with("GET /v1/models"));
        }

        let (endpoint, captured) = mock_server(
            "200 OK",
            r#"{"model":"nvidia/nemotron-3.5-bolt-instruct","choices":[{"message":{"role":"assistant","content":"Résumé du scan"}}],"usage":{"prompt_tokens":10,"completion_tokens":4}}"#,
        );
        let completion = runtime
            .block_on(client.chat(
                &endpoint,
                secret,
                "nvidia/nemotron-3.5-bolt-instruct",
                &[ChatMessage {
                    role: "user".to_owned(),
                    content: "Analyse".to_owned(),
                }],
            ))
            .unwrap();
        assert_eq!(completion.content, "Résumé du scan");
        assert_eq!(completion.prompt_tokens, Some(10));
        {
            let requests = captured.lock().unwrap();
            assert!(requests[0].contains("POST /v1/chat/completions"));
            assert!(requests[0].contains(&format!("Bearer {secret}")));
        }

        let (endpoint, _) = mock_server(
            "401 Unauthorized",
            format!(r#"{{"error":{{"message":"Invalid key {secret}"}}}}"#),
        );
        let error = runtime
            .block_on(client.list_models(&endpoint, secret, 42))
            .unwrap_err();
        let rendered = error.to_string();
        assert!(!rendered.contains(secret));
        assert!(rendered.contains("clé masquée"));
    }
}
