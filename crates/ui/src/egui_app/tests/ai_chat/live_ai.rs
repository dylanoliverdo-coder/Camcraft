//! #3803: the live-ai lane - ignored smoke tests against the real Anthropic, OpenAI,
//! Gemini and Ollama endpoints. Each test skips (prints why, and passes) without
//! its key or its local server. A key is never printed: `ApiKey` has no `Display`,
//! and `http.rs` removes the key from each error text.
//! Run: `cargo test -p camcraft-ui --lib live_ai -- --ignored --nocapture`.
//! Provenance: our own provider APIs (`camcraft_app::ai`) and the public Anthropic
//! Messages, OpenAI Chat Completions, Gemini and Ollama API documentation.
//! Gate map (M4.4): covers ui::egui_app::ai_chat::settings_native,
//! ui::egui_app::ai_chat::settings_text, ui::egui_app::ai_chat::transport.

use std::net::{SocketAddr, TcpStream};
use std::sync::atomic::AtomicBool;
use std::time::Duration;

use camcraft_app::ai::http::{Client, Timeouts, discover_ollama_cancellable, send_chat};
use camcraft_app::ai::presets::default_model;
use camcraft_app::ai::{ApiKey, ChatMessage, ChatRequest, Endpoint, KeySource, by_id, keychain, secret};
use camcraft_app::mcp::Server;
use camcraft_app::mcp::provider::{Provider, ToolSet, parse_calls, tools_in};
use serde_json::{Value, json};

use crate::egui_app::ai_chat::extract_assistant_text;
use crate::egui_app::ai_chat::settings::{SettingsAction, SettingsBackend, SettingsRequest};
use crate::egui_app::ai_chat::settings_native::{NativeSettings, cloud_test};

const LANE: &str = "live-ai";
/// The small committed project of the ai_chat suite.
const FIXTURE: &str = include_str!("fixtures/q08-start.camproj");
/// A syntactically valid key that no provider accepts.
const WRONG_KEY: &str = "camcraft-live-ai-wrong-key-0000000000000000";

fn skip(test: &str, why: &str) {
    println!("SKIPPED ({LANE}): {test}: {why}");
}

fn client() -> Client {
    Client {
        offline_only: false,
        timeouts: Timeouts {
            connect: Duration::from_secs(10),
            total: Duration::from_secs(90),
        },
    }
}

/// The model of one provider: `CAMCRAFT_LIVE_AI_MODEL_<PRESET>` when it is set,
/// else the cheapest model that this repository names for it.
fn model_for(preset_id: &str, provider: Provider) -> String {
    let var = format!(
        "CAMCRAFT_LIVE_AI_MODEL_{}",
        preset_id.to_ascii_uppercase().replace('-', "_")
    );
    if let Some(m) = std::env::var(&var).ok().filter(|m| !m.trim().is_empty()) {
        return m.trim().to_owned();
    }
    match provider {
        Provider::Anthropic => "claude-haiku-5-5".to_owned(),
        other => default_model(other).to_owned(),
    }
}

fn user(text: &str) -> ChatMessage {
    ChatMessage {
        role: "user".into(),
        text: text.into(),
        image: None,
        raw: None,
    }
}

/// Step 3: one short chat turn returns text.
fn chat_turn(client: &Client, ep: &Endpoint, provider: Provider, model: &str, key: Option<&ApiKey>) {
    let messages = [user("Reply with the single word PONG.")];
    let request = ChatRequest {
        provider,
        model,
        system: Some("This is an automated smoke test. Do not call tools.".into()),
        messages: &messages,
        tools: &[],
        max_tokens: 256,
    };
    let reply = send_chat(client, ep, &request, key, &AtomicBool::new(false))
        .unwrap_or_else(|e| panic!("{model}: the chat turn failed: {e}"));
    let text = extract_assistant_text(provider, &reply, "");
    assert!(!text.trim().is_empty(), "{model}: the chat turn returned no text: {reply}");
    println!("{LANE}: {model}: chat turn returned {} characters", text.len());
}

/// One MCP tool call on `server`; returns the structured result or the error text.
fn call(server: &mut Server, id: i64, name: &str, arguments: Value) -> Result<Value, String> {
    let msg = json!({
        "jsonrpc": "2.0",
        "id": id,
        "method": "tools/call",
        "params": { "name": name, "arguments": arguments }
    });
    let reply = server.handle(&msg).ok_or("the MCP server gave no reply")?;
    let result = &reply["result"];
    if result["isError"] == json!(true) || result.is_null() {
        return Err(format!("{name} failed: {reply}"));
    }
    Ok(result["structuredContent"].clone())
}

/// Step 4: the model calls `get_job`, and the call succeeds on the fixture project.
fn get_job_turn(client: &Client, ep: &Endpoint, provider: Provider, model: &str, key: Option<&ApiKey>) {
    let dir = std::env::temp_dir().join(format!("camcraft-live-ai-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temp dir");
    let path = dir.join(format!("{}-q08-start.camproj", model.replace(['/', ':'], "_")));
    std::fs::write(&path, FIXTURE).expect("write fixture");
    let mut server = Server::new();
    call(&mut server, 1, "open_project", json!({ "path": path.display().to_string() }))
        .unwrap_or_else(|e| panic!("the fixture project does not open: {e}"));

    let tools = tools_in(provider, ToolSet::Core);
    let messages = [user("Call the get_job tool one time, with no arguments. Do not answer in text.")];
    let request = ChatRequest {
        provider,
        model,
        system: Some("You drive a CAM application through its tools.".into()),
        messages: &messages,
        tools: &tools,
        max_tokens: 1024,
    };
    let reply = send_chat(client, ep, &request, key, &AtomicBool::new(false))
        .unwrap_or_else(|e| panic!("{model}: the tool turn failed: {e}"));
    let calls = parse_calls(provider, &reply)
        .unwrap_or_else(|e| panic!("{model}: the tool call does not parse: {e}"));
    let job_call = calls
        .iter()
        .find(|c| c.name == "get_job")
        .unwrap_or_else(|| panic!("{model}: no get_job call in the reply: {reply}"));
    let job = call(&mut server, 2, &job_call.name, job_call.arguments.clone())
        .unwrap_or_else(|e| panic!("{model}: {e}"));
    assert!(
        job.as_object().is_some_and(|o| !o.is_empty()),
        "{model}: get_job returned no document: {job}"
    );
    println!("{LANE}: {model}: get_job succeeded on the fixture project");
    let _ = std::fs::remove_file(&path);
}

/// The four steps for one cloud provider, or a skip without its key.
fn run_cloud(test: &str, preset_id: &str) {
    let endpoint = by_id(preset_id).expect("preset");
    let name = endpoint.key.expect("cloud preset has a key name");
    // Step 1: the environment, then the OS keychain (the lookup of the app).
    let found = match secret::lookup(name, |v| std::env::var(v).ok(), keychain::load) {
        Ok(found) => found,
        Err(_) => {
            skip(test, &format!("{} is not set and the OS keychain cannot be read", name.env_var()));
            return;
        }
    };
    let Some((key, source)) = found else {
        skip(test, &format!("no key: set {} to run this test", name.env_var()));
        return;
    };
    let source = match source {
        KeySource::Environment => "environment",
        KeySource::Keychain => "keychain",
    };
    println!("{LANE}: {test}: key found in the {source}");

    let provider = endpoint.provider;
    let model = model_for(preset_id, provider);
    let ep = Endpoint::parse(endpoint.base_url).expect("endpoint");
    let client = client();

    // Step 2: the status reaches Ready, with the Test request of the panel.
    let request = SettingsRequest {
        preset_id: preset_id.into(),
        model: model.clone(),
        offline_only: false,
    };
    let status = NativeSettings
        .run(&request, SettingsAction::Test)
        .unwrap_or_else(|e| panic!("{test}: the status is not Ready: {e}"));
    assert!(status.starts_with("Ready (key from "), "{test}: {status}");
    assert!(status.contains("Test passed"), "{test}: {status}");
    println!("{LANE}: {test}: status: {status}");

    chat_turn(&client, &ep, provider, &model, Some(&key));
    get_job_turn(&client, &ep, provider, &model, Some(&key));

    // Step 5: a wrong key gives the key-rejected status.
    let wrong = ApiKey::new(WRONG_KEY).expect("wrong key is well formed");
    let error = cloud_test(&client, &ep, provider, &model, &wrong)
        .expect_err("a wrong key must not pass the Test");
    assert!(
        error.contains("the provider rejected the key"),
        "{test}: a wrong key did not give the key-rejected status: {error}"
    );
    assert!(!error.contains(WRONG_KEY), "{test}: the error text holds the key");
    println!("{LANE}: {test}: wrong key rejected");
}

#[test]
#[ignore = "live-ai lane: needs ANTHROPIC_API_KEY (or the keychain) and the network"]
fn live_ai_anthropic() {
    run_cloud("live_ai_anthropic", "anthropic");
}

#[test]
#[ignore = "live-ai lane: needs OPENAI_API_KEY (or the keychain) and the network"]
fn live_ai_openai() {
    run_cloud("live_ai_openai", "openai-chat");
}

#[test]
#[ignore = "live-ai lane: needs GEMINI_API_KEY (or the keychain) and the network"]
fn live_ai_gemini() {
    run_cloud("live_ai_gemini", "gemini");
}

#[test]
#[ignore = "live-ai lane: needs a local Ollama server with a tool-capable model"]
fn live_ai_ollama() {
    let test = "live_ai_ollama";
    let endpoint = by_id("ollama").expect("ollama preset");
    let ep = Endpoint::parse(endpoint.base_url).expect("endpoint");
    let addr = SocketAddr::from(([127, 0, 0, 1], 11434));
    if TcpStream::connect_timeout(&addr, Duration::from_secs(1)).is_err() {
        skip(test, "the local Ollama server does not answer on port 11434");
        return;
    }
    let client = client();
    // Step 1 for Ollama: no key; the model is set or found on the server.
    let model = match std::env::var("CAMCRAFT_LIVE_AI_MODEL_OLLAMA")
        .ok()
        .filter(|m| !m.trim().is_empty())
    {
        Some(m) => m.trim().to_owned(),
        None => match discover_ollama_cancellable(&client, &ep, &AtomicBool::new(false)) {
            Ok(m) => m,
            Err(why) => {
                skip(test, &format!("no usable local model: {why}"));
                return;
            }
        },
    };
    let request = SettingsRequest {
        preset_id: "ollama".into(),
        model: model.clone(),
        offline_only: true,
    };
    let status = NativeSettings
        .run(&request, SettingsAction::Test)
        .unwrap_or_else(|e| panic!("{test}: the status is not Ready: {e}"));
    assert!(status.starts_with("Ready (local model "), "{test}: {status}");
    println!("{LANE}: {test}: status: {status}");

    chat_turn(&client, &ep, endpoint.provider, &model, None);
    get_job_turn(&client, &ep, endpoint.provider, &model, None);
    println!("{LANE}: {test}: wrong key step not applicable: Ollama takes no key");
}
