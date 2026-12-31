//! What a provider and its model can do, in plain words, and the mode that a
//! local model's capabilities pick for one turn (#3783).
//! Provenance: issue #3783 wording; Ollama's public `/api/show` documentation through `camcraft_app::ai::probe`.

use camcraft_app::mcp::provider::FallbackMode;

use super::model_picker::ModelList;

pub(crate) const UNKNOWN: &str = "CamCraft checks what this model can do when you send.";
pub(crate) const CANNOT_CHAT: &str = "This model cannot chat. Choose another model.";

/// Where a provider runs, what it costs, and whether it can change the project.
#[must_use]
pub(crate) fn provider_sentence(preset_id: &str) -> &'static str {
    match preset_id {
        "anthropic" => {
            "Runs on Anthropic's servers. Each message costs API credits. It can change the project."
        }
        "openai-responses" => {
            "Runs on OpenAI's servers. Each message costs API credits; a ChatGPT subscription does not pay for them. It can change the project."
        }
        "gemini" => {
            "Runs on Google's servers. Each message uses your Gemini API quota or credits. It can change the project."
        }
        "local-prompt-json" => {
            "Runs on this computer with Ollama and costs nothing per message. It can change the project only after you confirm each change."
        }
        "local-readonly" => {
            "Runs on this computer with Ollama and costs nothing per message. It cannot change the project."
        }
        _ => {
            "Runs on this computer with Ollama and costs nothing per message. The model decides if it can change the project."
        }
    }
}

/// The mode in plain words.
#[must_use]
pub(crate) fn mode_text(mode: FallbackMode) -> &'static str {
    match mode {
        FallbackMode::Native => "This model can read and change the project.",
        FallbackMode::PromptJson => {
            "This model can propose changes. You confirm each change before it runs."
        }
        FallbackMode::ReadOnly => {
            "This model can answer questions but cannot change the project."
        }
    }
}

/// The panel's mode line. It is display only: the worker asks again on Send.
/// `chosen` is the mode of the provider row; only Native follows the list.
#[must_use]
pub(crate) fn mode_line(chosen: FallbackMode, local: bool, model: &str, list: &ModelList) -> &'static str {
    if !local {
        return mode_text(chosen);
    }
    match list.mode_of(model) {
        // No tools and no completion: an embedding model, for example.
        Some(FallbackMode::ReadOnly) => CANNOT_CHAT,
        _ if chosen != FallbackMode::Native => mode_text(chosen),
        Some(mode) => mode_text(mode),
        None => UNKNOWN,
    }
}

/// Ask Ollama what `model` can do. A model that cannot chat is refused by name,
/// and a failed probe is an error: there is no guess at a mode.
#[cfg(not(target_arch = "wasm32"))]
pub(super) fn ollama_mode(
    client: &camcraft_app::ai::http::Client,
    ep: &camcraft_app::ai::Endpoint,
    model: &str,
    cancel: &std::sync::atomic::AtomicBool,
) -> Result<FallbackMode, String> {
    let caps = camcraft_app::ai::http::probe_ollama_cancellable(client, ep, model, cancel)?;
    if caps.mode == FallbackMode::ReadOnly {
        return Err(format!(
            "model '{model}' cannot chat (Ollama lists no 'completion' capability). Choose another model."
        ));
    }
    Ok(caps.mode)
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use std::io::Write;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Arc, Mutex, mpsc};
    use std::time::Duration;

    use camcraft_app::ai::{Endpoint, http::Client};
    use camcraft_app::mcp::provider::CORE_TOOLS;
    use serde_json::{Value, json};

    use super::super::transport::{
        ChatTransport, ProviderPreset, TransportOutput, TransportRequest, default_presets,
    };
    use super::super::transport_http::HttpTransport;
    use super::super::transport_http_tests::{listener, read_request, recorded_ollama};
    use super::super::worker::{TurnFinish, TurnInput, WorkerEvent, WorkerHandle, spawn_turn};
    use super::*;

    /// Hang guard only: a broken worker must not hang the suite.
    const HANG_GUARD: Duration = Duration::from_secs(120);

    fn ollama_preset() -> ProviderPreset {
        let all = default_presets();
        all.into_iter().find(|p| p.id == "local-ollama").expect("Ollama preset")
    }

    fn turn(transport: Arc<dyn ChatTransport>) -> (WorkerHandle, mpsc::Receiver<camcraft_app::mcp::Request>) {
        turn_with("local-ollama", transport)
    }

    fn turn_with(id: &str, transport: Arc<dyn ChatTransport>) -> (WorkerHandle, mpsc::Receiver<camcraft_app::mcp::Request>) {
        let (mcp_tx, mcp_rx) = mpsc::channel();
        let worker = spawn_turn(TurnInput {
            turn_id: 1,
            preset: default_presets().into_iter().find(|p| p.id == id).expect("preset"),
            model: "chosen:latest".into(),
            offline_only: true,
            initial_messages: vec![],
            project_snapshot: json!({"operations":[]}),
            transport,
            mcp_tx,
            wake: None,
        });
        (worker, mcp_rx)
    }

    /// The events of a turn to its end, and its result.
    fn finish(worker: &WorkerHandle) -> (Vec<WorkerEvent>, TurnFinish) {
        let mut events = Vec::new();
        loop {
            match worker.rx.recv_timeout(HANG_GUARD).expect("the turn must end") {
                WorkerEvent::Finished { status, .. } => return (events, status),
                event => events.push(event),
            }
        }
    }

    /// Resolves to one mode and records the requests; each answer is `text`.
    struct FixedMode(FallbackMode, &'static str, Mutex<Vec<TransportRequest>>);

    impl ChatTransport for FixedMode {
        fn mode_for(&self, _: &ProviderPreset, _: &str, _: bool, _: &AtomicBool) -> Result<FallbackMode, String> {
            Ok(self.0)
        }

        fn complete(&self, req: &TransportRequest, _: &AtomicBool) -> Result<TransportOutput, String> {
            self.2.lock().expect("lock").push(req.clone());
            Ok(TransportOutput::AssistantResponse {
                text: self.1.to_owned(),
                envelope: Value::Null,
                fallback_override: None,
            })
        }
    }

    /// The live transport against a fixture endpoint.
    struct At(Endpoint);

    impl ChatTransport for At {
        fn mode_for(&self, p: &ProviderPreset, m: &str, offline: bool, c: &AtomicBool) -> Result<FallbackMode, String> {
            HttpTransport.mode_at(p, m, offline, c, &self.0)
        }

        fn complete(&self, req: &TransportRequest, cancel: &AtomicBool) -> Result<TransportOutput, String> {
            HttpTransport.complete_at(req, cancel, &self.0, None)
        }
    }

    fn show(capabilities: Value) -> (&'static str, Option<&'static str>, Value) {
        ("POST /api/show HTTP/1.1", Some("chosen:latest"), json!({"capabilities":capabilities}))
    }

    #[test]
    fn ollama_model_mode_follows_its_capabilities() {
        for (capabilities, mode) in [
            (json!(["completion", "tools"]), FallbackMode::Native),
            (json!(["completion"]), FallbackMode::PromptJson),
        ] {
            let (ep, server) = recorded_ollama(vec![show(capabilities)]);
            let got = HttpTransport.mode_at(&ollama_preset(), "chosen:latest", true, &AtomicBool::new(false), &ep);
            server.join().expect("server");
            assert_eq!(got, Ok(mode));
        }
    }

    #[test]
    fn an_automatic_model_and_a_cloud_model_need_no_probe() {
        let (_listener, ep) = listener();
        let cloud = default_presets().into_iter().find(|p| p.id == "anthropic").expect("cloud");
        for (preset, model) in [(ollama_preset(), " "), (cloud, "claude")] {
            let got = HttpTransport.mode_at(&preset, model, true, &AtomicBool::new(false), &ep);
            assert_eq!(got, Ok(FallbackMode::Native));
        }
    }

    #[test]
    fn a_mode_that_the_user_chose_is_kept_and_not_probed() {
        let (listener, ep) = listener();
        listener.set_nonblocking(true).expect("nonblocking");
        // Without the guard the set cancel flag ends the probe with an error.
        let cancelled = AtomicBool::new(true);
        for (id, mode) in
            [("local-prompt-json", FallbackMode::PromptJson), ("local-readonly", FallbackMode::ReadOnly)]
        {
            let preset = default_presets().into_iter().find(|p| p.id == id).expect("preset");
            let got = HttpTransport.mode_at(&preset, "chosen:latest", true, &cancelled, &ep);
            assert_eq!(got, Ok(mode), "{id}");
        }
        assert!(listener.accept().is_err(), "no probe may be sent");
    }

    #[test]
    fn a_read_only_choice_stays_read_only_for_a_model_with_tools() {
        // Any probe is answered "has tools": only the guard keeps the turn read-only.
        let (listener, ep) = listener();
        let server = std::thread::spawn(move || {
            let (mut socket, _) = listener.accept().expect("accept");
            let request = read_request(&mut socket);
            let proposal = r#"{"tool":"delete_operation","arguments":{"index":0}}"#;
            let body = json!({"capabilities":["completion","tools"],
                "choices":[{"message":{"content":proposal}}]}).to_string();
            write!(socket, "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len())
                .expect("reply");
            request
        });
        let (worker, mcp) = turn_with("local-readonly", Arc::new(At(ep)));
        let (events, status) = finish(&worker);
        let request = server.join().expect("server");
        assert!(request.starts_with("POST /v1/chat/completions "), "the first request must be the chat: {request}");
        assert!(matches!(status, TurnFinish::Completed));
        assert!(events.iter().all(|e| matches!(e, WorkerEvent::AssistantText { .. })));
        assert!(mcp.try_recv().is_err(), "read-only runs no tool");
    }

    #[test]
    fn a_model_that_cannot_chat_is_refused_by_name() {
        let (ep, server) = recorded_ollama(vec![show(json!(["embedding"]))]);
        let (worker, _mcp) = turn(Arc::new(At(ep)));
        let (_, status) = finish(&worker);
        let requests = server.join().expect("server");
        let TurnFinish::Failed(error) = status else { panic!("the turn must be refused") };
        assert!(error.contains("model 'chosen:latest' cannot chat"), "{error}");
        assert_eq!(requests.len(), 1, "no chat request may follow");
    }

    #[test]
    fn mode_probe_failure_stops_the_turn_before_chat() {
        let (ep, server) =
            recorded_ollama(vec![("POST /api/show HTTP/1.1", None, json!({"error":"no such model"}))]);
        let (worker, _mcp) = turn(Arc::new(At(ep)));
        let (_, status) = finish(&worker);
        assert!(matches!(status, TurnFinish::Failed(e) if e.contains("no such model")));
        assert_eq!(server.join().expect("server").len(), 1);
    }

    #[test]
    fn cancel_ends_a_turn_that_waits_for_the_mode() {
        // The listener never answers, so only the cancel flag can end the probe.
        let (listener, ep) = listener();
        let (worker, _mcp) = turn(Arc::new(At(ep)));
        let (socket, _) = listener.accept().expect("the probe connects");
        worker.cancel.store(true, Ordering::Relaxed);
        let (_, status) = finish(&worker);
        assert!(matches!(status, TurnFinish::Cancelled));
        drop(socket);
    }

    #[test]
    fn a_prompt_json_turn_sends_exactly_the_core_tools() {
        let transport = Arc::new(FixedMode(FallbackMode::PromptJson, "Done.", Mutex::default()));
        let (worker, _mcp) = turn(transport.clone());
        assert!(matches!(finish(&worker).1, TurnFinish::Completed));
        let reqs = transport.2.lock().expect("lock");
        assert_eq!(reqs[0].fallback_mode, FallbackMode::PromptJson);
        let fallback = &reqs[0].tools_payload;
        let tools = fallback["tools"].as_array().expect("tools");
        let mut names: Vec<_> = tools.iter().map(|t| t["name"].as_str().expect("tool name")).collect();
        names.sort_unstable();
        let mut expected = CORE_TOOLS.to_vec();
        expected.sort_unstable();
        assert_eq!(names, expected, "the Prompt-JSON payload contains exactly the core tools");
        for name in ["rename_operation", "edit_tool", "set_work_material"] {
            assert!(names.contains(&name), "local payload lacks {name}");
        }
        assert!(fallback["project"].is_object(), "fallback retains the project context");
        assert!(fallback["instructions"].as_str().expect("instructions")
            .contains("Mutating edits require user confirmation before execution."));
        assert!(tools.iter().all(|tool| tool["inputSchema"].is_object()), "fallback retains the raw MCP schemas");
        let (wire_tools, system_prompt) = camcraft_app::ai::wire::split_payload(fallback);
        assert!(wire_tools.is_empty(), "Prompt-JSON sends its tools in the system prompt");
        assert!(system_prompt.expect("fallback system prompt")
            .contains("Mutating edits require user confirmation before execution."));
    }

    #[test]
    fn a_prompt_json_change_waits_for_the_user() {
        let proposal = r#"{"tool":"set_stock","arguments":{"box":{"dx":50.0,"dy":50.0,"dz":10.0}}}"#;
        let transport = Arc::new(FixedMode(FallbackMode::PromptJson, proposal, Mutex::default()));
        let (worker, mcp) = turn(transport);
        loop {
            match worker.rx.recv_timeout(HANG_GUARD).expect("a confirmation request") {
                WorkerEvent::ConfirmNeeded(_) => break,
                WorkerEvent::Finished { .. } => panic!("the change ran without a confirmation"),
                _ => {}
            }
        }
        assert!(mcp.try_recv().is_err(), "nothing may run before Allow");
    }

    #[test]
    fn a_read_only_turn_sends_no_tools_and_dispatches_none() {
        let proposal = r#"{"tool":"post","arguments":{"output":"/tmp/should-not-run.nc"}}"#;
        let transport = Arc::new(FixedMode(FallbackMode::ReadOnly, proposal, Mutex::default()));
        let (worker, mcp) = turn(transport.clone());
        let (events, status) = finish(&worker);
        assert!(matches!(status, TurnFinish::Completed));
        assert!(events.iter().all(|e| matches!(e, WorkerEvent::AssistantText { .. })));
        assert!(mcp.try_recv().is_err());
        let reqs = transport.2.lock().expect("lock");
        assert_eq!(reqs.len(), 1);
        assert_eq!(reqs[0].tools_payload["tools"], json!([]));
    }

    #[test]
    fn mode_texts_are_plain_words() {
        assert_eq!(
            mode_text(FallbackMode::ReadOnly),
            "This model can answer questions but cannot change the project."
        );
        assert!(mode_text(FallbackMode::PromptJson).contains("You confirm each change"));
        for preset in default_presets() {
            let sentence = provider_sentence(&preset.id);
            assert!(sentence.starts_with("Runs on "), "{}", preset.id);
            assert!(sentence.contains("change the project"), "{}", preset.id);
        }
    }

    #[test]
    fn the_mode_probe_obeys_offline_only() {
        let remote = Endpoint::parse("https://example.com/v1").expect("url");
        let error = ollama_mode(&Client::new(true), &remote, "m", &AtomicBool::new(false)).expect_err("offline");
        assert!(error.contains("offline-only"), "{error}");
    }
}
