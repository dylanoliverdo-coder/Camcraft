//! The model lists of the AI providers (#3783): what the AI Chat panel
//! offers in its model list. A list error names the host and the HTTP
//! status only; it holds no key and no response body.
//!
//! Provenance: the public "list models" documentation of the Anthropic,
//! OpenAI and Gemini APIs, and Ollama's `GET /api/tags` and `POST /api/show`.

use serde_json::Value;

use crate::mcp::provider::{FallbackMode, Provider};

use super::wire::check_model;

/// One model of a provider. `mode` is what an Ollama probe found;
/// `None` when it is not known.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModelRow {
    pub id: String,
    pub mode: Option<FallbackMode>,
}

/// Parts of OpenAI model ids that are not chat models.
const NOT_CHAT: &[&str] = &[
    "embedding", "whisper", "tts", "dall-e", "image", "moderation", "realtime", "transcribe", "audio", "sora",
];

/// Read the model ids from a provider's list answer. A name that cannot go
/// into a request (`wire::check_model`) is left out, and so is a model that
/// the answer shows is not for chat.
pub fn parse_list(provider: Provider, answer: &Value) -> Result<Vec<String>, String> {
    let (field, name) = match provider {
        Provider::Gemini => ("models", "name"),
        _ => ("data", "id"),
    };
    let entries = answer
        .get(field)
        .and_then(Value::as_array)
        .ok_or("the provider did not answer a model list")?;
    let mut ids = Vec::new();
    for entry in entries {
        let Some(id) = entry.get(name).and_then(Value::as_str) else { continue };
        let id = match provider {
            Provider::Gemini => id.strip_prefix("models/").unwrap_or(id),
            _ => id,
        };
        let chat = match provider {
            Provider::Gemini => entry
                .get("supportedGenerationMethods")
                .and_then(Value::as_array)
                .is_some_and(|all| all.iter().any(|m| m.as_str() == Some("generateContent"))),
            Provider::OpenAiChat | Provider::OpenAiResponses => !NOT_CHAT.iter().any(|part| id.contains(part)),
            Provider::Anthropic => true,
        };
        if chat && check_model(id).is_ok() {
            ids.push(id.to_owned());
        }
    }
    ids.sort();
    ids.dedup();
    Ok(ids)
}

/// The host and the status of a transport error, without the response body.
#[cfg(not(target_arch = "wasm32"))]
fn without_body(error: String) -> String {
    match error.split_once("answered HTTP ") {
        Some((host, rest)) => {
            let code: String = rest.chars().take_while(char::is_ascii_digit).collect();
            format!("{host}answered HTTP {code}")
        }
        None => error,
    }
}

/// Ask a cloud provider for its models.
#[cfg(not(target_arch = "wasm32"))]
pub fn list_cloud(
    client: &super::http::Client,
    ep: &super::Endpoint,
    provider: Provider,
    key: &super::ApiKey,
    cancel: &std::sync::atomic::AtomicBool,
) -> Result<Vec<ModelRow>, String> {
    let (path, headers) = match provider {
        Provider::Anthropic => (
            "/models?limit=1000",
            vec![("anthropic-version".to_owned(), "2023-06-01".to_owned())],
        ),
        Provider::Gemini => ("/models?pageSize=1000", Vec::new()),
        Provider::OpenAiChat | Provider::OpenAiResponses => ("/models", Vec::new()),
    };
    let auth = super::http::auth_header(provider, key);
    let answer = client
        .request_json_cancellable(ep, path, &headers, Some(auth), None, cancel)
        .map_err(without_body)?;
    let ids = parse_list(provider, &answer)?;
    Ok(ids.into_iter().map(|id| ModelRow { id, mode: None }).collect())
}

/// Ask an Ollama server for its installed models and what each one can do.
/// The same time limits as the automatic selection apply. A model whose
/// probe failed, or that the time did not reach, has no mode.
#[cfg(not(target_arch = "wasm32"))]
pub fn list_ollama(
    client: &super::http::Client,
    ep: &super::Endpoint,
    cancel: &std::sync::atomic::AtomicBool,
) -> Result<Vec<ModelRow>, String> {
    use super::http::{Client, DISCOVERY_STEP, DISCOVERY_TOTAL, Timeouts, probe_ollama_cancellable};

    let start = crate::clock::Instant::now();
    let step = Client {
        offline_only: client.offline_only,
        timeouts: Timeouts {
            connect: client.timeouts.connect.min(DISCOVERY_STEP),
            total: client.timeouts.total.min(DISCOVERY_STEP),
        },
    };
    let answer = step
        .get_json_cancellable(&ep.with_base_path(""), "/api/tags", cancel)
        .map_err(without_body)?;
    let entries = answer
        .get("models")
        .and_then(Value::as_array)
        .ok_or("Ollama did not answer a model list")?;
    let mut rows: Vec<ModelRow> = Vec::new();
    for entry in entries {
        let Some(id) = entry.get("name").and_then(Value::as_str) else { continue };
        if check_model(id).is_err() || rows.iter().any(|row| row.id == id) {
            continue;
        }
        let mode = if start.elapsed() < DISCOVERY_TOTAL {
            probe_ollama_cancellable(&step, ep, id, cancel).ok().map(|caps| caps.mode)
        } else {
            None
        };
        rows.push(ModelRow { id: id.to_owned(), mode });
    }
    Ok(rows)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai::http::Client;
    use crate::ai::{ApiKey, Endpoint};
    use serde_json::json;
    use std::io::{Read, Write};
    use std::sync::atomic::AtomicBool;

    const PLACEHOLDER: &str = "placeholder-not-a-real-key";

    /// Answer each connection with (status, body); gives back the requests.
    fn serve(replies: Vec<(u16, String)>) -> (Endpoint, std::thread::JoinHandle<Vec<String>>) {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("loopback");
        let url = format!("http://{}/v1", listener.local_addr().expect("addr"));
        let server = std::thread::spawn(move || {
            let mut seen = Vec::new();
            for (status, body) in replies {
                let (mut s, _) = listener.accept().expect("accept");
                let mut got = Vec::new();
                let mut chunk = [0; 4096];
                loop {
                    let n = s.read(&mut chunk).expect("request");
                    got.extend_from_slice(&chunk[..n]);
                    let text = String::from_utf8_lossy(&got).to_string();
                    let Some((head, rest)) = text.split_once("\r\n\r\n") else { continue };
                    let length = head
                        .lines()
                        .find_map(|l| l.to_ascii_lowercase().strip_prefix("content-length: ")?.parse().ok())
                        .unwrap_or(0);
                    if rest.len() >= length {
                        break;
                    }
                }
                write!(s, "HTTP/1.1 {status} X\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len())
                    .expect("answer");
                seen.push(String::from_utf8_lossy(&got).to_string());
            }
            seen
        });
        (Endpoint::parse(&url).expect("endpoint"), server)
    }

    #[test]
    fn each_provider_list_shape_gives_chat_models() {
        let data = json!({"data":[{"id":"b-model"},{"id":"a-model"},{"id":"a-model"},{"id":"bad name?"},{}]});
        assert_eq!(parse_list(Provider::Anthropic, &data), Ok(vec!["a-model".into(), "b-model".into()]));
        let openai = json!({"data":[{"id":"gpt-x"},{"id":"text-embedding-3"},{"id":"whisper-1"}]});
        assert_eq!(parse_list(Provider::OpenAiResponses, &openai), Ok(vec!["gpt-x".into()]));
        let gemini = json!({"models":[
            {"name":"models/gemini-x","supportedGenerationMethods":["generateContent"]},
            {"name":"models/embed-x","supportedGenerationMethods":["embedContent"]}]});
        assert_eq!(parse_list(Provider::Gemini, &gemini), Ok(vec!["gemini-x".into()]));
        for provider in [Provider::Anthropic, Provider::OpenAiResponses, Provider::Gemini] {
            for bad in [Value::Null, json!([]), json!({"data":"x","models":1})] {
                assert!(parse_list(provider, &bad).is_err(), "{provider:?} {bad}");
            }
        }
    }

    #[test]
    fn cloud_list_sends_the_key_header_and_errors_hold_no_key_and_no_body() {
        let key = ApiKey::new(PLACEHOLDER).expect("key");
        let (ep, server) = serve(vec![
            (200, json!({"data":[{"id":"gpt-x"}]}).to_string()),
            (401, json!({"error":{"message":format!("body-text {PLACEHOLDER}")}}).to_string()),
        ]);
        let list = || list_cloud(&Client::new(true), &ep, Provider::OpenAiResponses, &key, &AtomicBool::new(false));
        assert_eq!(list().expect("list")[0].id, "gpt-x");
        let error = list().expect_err("401");
        let seen = server.join().expect("server");
        assert!(seen[0].starts_with("GET /v1/models HTTP/1.1"), "{}", seen[0]);
        assert!(seen[0].contains(&format!("authorization: Bearer {PLACEHOLDER}")));
        assert_eq!(error, "127.0.0.1 answered HTTP 401");
    }

    #[test]
    fn cloud_list_is_refused_offline_before_a_socket() {
        let key = ApiKey::new(PLACEHOLDER).expect("key");
        let ep = Endpoint::parse("https://api.openai.com/v1").expect("endpoint");
        let result =
            list_cloud(&Client::new(true), &ep, Provider::OpenAiResponses, &key, &AtomicBool::new(false));
        assert!(result.expect_err("offline").contains("offline-only"));
    }

    #[test]
    fn ollama_list_gives_each_mode_and_keeps_a_model_whose_probe_failed() {
        let (ep, server) = serve(vec![
            (200, json!({"models":[{"name":"tools:1"},{"name":"plain:1"},{"name":"embed:1"},{"name":"broken:1"},{"name":"bad name"}]}).to_string()),
            (200, json!({"capabilities":["completion","tools"]}).to_string()),
            (200, json!({"capabilities":["completion"]}).to_string()),
            (200, json!({"capabilities":["embedding"]}).to_string()),
            (500, "{}".to_owned()),
        ]);
        let rows = list_ollama(&Client::new(true), &ep, &AtomicBool::new(false)).expect("list");
        server.join().expect("server");
        let got: Vec<_> = rows.iter().map(|r| (r.id.as_str(), r.mode)).collect();
        assert_eq!(
            got,
            [
                ("tools:1", Some(FallbackMode::Native)),
                ("plain:1", Some(FallbackMode::PromptJson)),
                // No tools and no completion: the panel hides it (it cannot chat).
                ("embed:1", Some(FallbackMode::ReadOnly)),
                ("broken:1", None),
            ]
        );
    }
}
