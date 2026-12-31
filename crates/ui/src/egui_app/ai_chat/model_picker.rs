//! The model list of the AI Chat panel (#3783): one background request, and the list that fills the Model field.
//! Provenance: our own egui layout and state over `camcraft_app::ai::models`.

use std::sync::{Arc, mpsc};
use std::time::Duration;

use camcraft_app::ai::models::ModelRow;
use camcraft_app::mcp::provider::FallbackMode;
use egui::Ui;

use super::settings::{Settings, SettingsBackend, SettingsRequest};

type Answer = Result<Vec<ModelRow>, String>;

/// The models of the selected provider.
#[derive(Default)]
pub(crate) struct ModelList {
    provider: Option<(String, bool)>,
    rows: Vec<ModelRow>,
    /// Why there is no list, or that it loads.
    note: String,
    pending: Option<mpsc::Receiver<Answer>>,
    open: bool,
}

impl ModelList {
    /// What the list knows about `model`. An empty name is the automatic
    /// choice: the first model that can call tools.
    pub fn mode_of(&self, model: &str) -> Option<FallbackMode> {
        let model = model.trim();
        if model.is_empty() {
            let native = self.rows.iter().any(|row| row.mode == Some(FallbackMode::Native));
            return native.then_some(FallbackMode::Native);
        }
        // Ollama reads a name without a tag as ":latest".
        let same = |row: &&ModelRow| row.id == model || row.id.strip_suffix(":latest") == Some(model);
        self.rows.iter().find(same).and_then(|row| row.mode)
    }

    /// The models to offer: not those that a probe shows cannot chat.
    fn choices(&self) -> impl Iterator<Item = &ModelRow> {
        self.rows.iter().filter(|row| row.mode != Some(FallbackMode::ReadOnly))
    }

    /// Drop another provider's list and take a finished answer. A local list
    /// starts at once (loopback only); a cloud list waits for the user.
    fn sync(&mut self, backend: &Arc<dyn SettingsBackend>, request: &SettingsRequest) {
        let provider = (request.preset_id.clone(), request.offline_only);
        if self.provider.as_ref() != Some(&provider) {
            *self = Self { provider: Some(provider), ..Self::default() };
            if request.preset_id.starts_with("local-") {
                self.fetch(backend, request);
            }
        }
        let Some(rx) = &self.pending else { return };
        let answer = match rx.try_recv() {
            Err(mpsc::TryRecvError::Empty) => return,
            Err(mpsc::TryRecvError::Disconnected) => Err("The model list stopped.".to_owned()),
            Ok(answer) => answer,
        };
        self.pending = None;
        match answer {
            Ok(rows) => {
                self.rows = rows;
                self.note.clear();
                if self.choices().next().is_none() {
                    self.note = "The provider lists no chat model. Type a model name.".into();
                }
            }
            Err(why) => self.note = format!("No model list: {why} Type a model name."),
        }
    }

    fn fetch(&mut self, backend: &Arc<dyn SettingsBackend>, request: &SettingsRequest) {
        if self.pending.is_some() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        let (backend, request) = (Arc::clone(backend), request.clone());
        let job = move || {
            let _ = tx.send(backend.models(&request));
        };
        match std::thread::Builder::new().name("ai-model-list".into()).spawn(job) {
            Ok(_) => {
                self.pending = Some(rx);
                self.note = "Loading the model list...".into();
            }
            Err(_) => self.note = "The model list could not start. Type a model name.".into(),
        }
    }
}

/// The "Choose model" list. A click fills the Model field, which stays editable.
pub(crate) fn draw(ui: &mut Ui, settings: &mut Settings, model_input: &mut String, request: &SettingsRequest) {
    let backend = Arc::clone(&settings.backend);
    let list = &mut settings.models;
    list.sync(&backend, request);
    let combo = egui::ComboBox::from_label("Choose model")
        .selected_text(if model_input.trim().is_empty() { "Default" } else { model_input.trim() })
        .width(185.0)
        .show_ui(ui, |ui| {
            let mut picked = None;
            for row in list.choices() {
                if ui.selectable_label(row.id == *model_input, &row.id).clicked() {
                    picked = Some(row.id.clone());
                }
            }
            if !list.note.is_empty() {
                ui.label(&list.note);
            }
            picked
        });
    let open = combo.inner.is_some();
    if let Some(model) = combo.inner.flatten() {
        *model_input = model;
    } else if open && !list.open {
        list.fetch(&backend, request);
    }
    list.open = open;
    if list.pending.is_some() {
        ui.ctx().request_repaint_after(Duration::from_millis(50));
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use std::sync::Mutex;

    use camcraft_app::clock::Instant;
    use egui::accesskit::Role;
    use egui_kittest::{Harness, kittest::Queryable};

    use super::super::model_mode::{CANNOT_CHAT, UNKNOWN, mode_line, mode_text};
    use super::super::settings::SettingsAction;
    use super::*;

    /// Answers each list request and records its provider.
    struct Lists(Answer, Mutex<Vec<String>>);

    impl SettingsBackend for Lists {
        fn run(&self, _: &SettingsRequest, _: SettingsAction) -> Result<String, String> {
            Ok("Ready".into())
        }

        fn models(&self, request: &SettingsRequest) -> Answer {
            self.1.lock().expect("lock").push(request.preset_id.clone());
            self.0.clone()
        }
    }

    struct Panel {
        settings: Settings,
        model: String,
        request: SettingsRequest,
    }

    fn row(id: &str, mode: Option<FallbackMode>) -> ModelRow {
        ModelRow { id: id.into(), mode }
    }

    fn panel(provider: &str, answer: Answer) -> (Harness<'static, Panel>, Arc<Lists>) {
        let backend = Arc::new(Lists(answer, Mutex::default()));
        let mut settings = Settings::default();
        settings.backend = backend.clone();
        let request =
            SettingsRequest { preset_id: provider.into(), model: String::new(), offline_only: false };
        let state = Panel { settings, model: String::new(), request };
        let h = Harness::new_ui_state(
            |ui, p: &mut Panel| draw(ui, &mut p.settings, &mut p.model, &p.request),
            state,
        );
        (h, backend)
    }

    fn wait(h: &mut Harness<'static, Panel>) {
        let deadline = Instant::now() + Duration::from_secs(120);
        while h.state().settings.models.pending.is_some() {
            assert!(Instant::now() < deadline, "hang guard: the list never arrived");
            std::thread::sleep(Duration::from_millis(5));
            h.step();
        }
        h.run_steps(2);
    }

    fn open(h: &mut Harness<'static, Panel>) {
        h.get_by_role_and_label(Role::ComboBox, "Choose model").click();
        h.run_steps(2);
        wait(h);
    }

    #[test]
    fn picking_a_listed_model_fills_the_model_field() {
        let (mut h, _) = panel("anthropic", Ok(vec![row("model-a", None), row("model-b", None)]));
        h.run_steps(2);
        open(&mut h);
        h.get_by_role_and_label(Role::Button, "model-b").click();
        h.run_steps(2);
        assert_eq!(h.state().model, "model-b");
    }

    #[test]
    fn selecting_a_cloud_provider_fetches_no_list_and_opening_fetches_one() {
        let (mut h, backend) = panel("anthropic", Ok(vec![row("model-a", None)]));
        h.run_steps(5);
        assert!(backend.1.lock().expect("lock").is_empty(), "nothing is sent on selection");
        open(&mut h);
        h.run_steps(5);
        assert_eq!(*backend.1.lock().expect("lock"), ["anthropic"]);
    }

    #[test]
    fn a_list_for_another_provider_is_dropped() {
        let (mut h, _) = panel("anthropic", Ok(vec![row("model-a", None)]));
        h.run_steps(2);
        // A slow answer for the first provider arrives after the switch.
        let (tx, rx) = mpsc::channel();
        h.state_mut().settings.models.pending = Some(rx);
        h.state_mut().request.preset_id = "gemini".into();
        h.run_steps(2);
        assert!(tx.send(Ok(vec![row("stale", None)])).is_err(), "the old request is dropped");
        assert!(h.state().settings.models.rows.is_empty());
    }

    #[test]
    fn a_failed_list_shows_its_reason_and_keeps_typing() {
        let (mut h, _) = panel("anthropic", Err("the key is missing.".into()));
        h.run_steps(2);
        open(&mut h);
        assert!(h.query_by_label("No model list: the key is missing. Type a model name.").is_some());
        assert_eq!(h.state().model, "");
    }

    #[test]
    fn the_mode_line_follows_the_local_list_and_hides_models_that_cannot_chat() {
        let rows = vec![
            row("tools:latest", Some(FallbackMode::Native)),
            row("plain:1", Some(FallbackMode::PromptJson)),
            row("embed:1", Some(FallbackMode::ReadOnly)),
            row("unprobed:1", None),
        ];
        let (mut h, backend) = panel("local-ollama", Ok(rows));
        h.run_steps(2);
        wait(&mut h);
        assert_eq!(backend.1.lock().expect("lock").len(), 1, "a local list loads on selection");
        let list = &h.state().settings.models;
        for (model, text) in [
            ("", mode_text(FallbackMode::Native)),
            ("tools", mode_text(FallbackMode::Native)),
            ("plain:1", mode_text(FallbackMode::PromptJson)),
            ("embed:1", CANNOT_CHAT),
            ("unprobed:1", UNKNOWN),
            ("other", UNKNOWN),
        ] {
            assert_eq!(mode_line(FallbackMode::Native, true, model, list), text, "{model}");
        }
        // A mode that the user chose stays, also for a model with tools.
        for mode in [FallbackMode::PromptJson, FallbackMode::ReadOnly] {
            for model in ["", "tools", "unprobed:1"] {
                assert_eq!(mode_line(mode, true, model, list), mode_text(mode), "{model}");
            }
            assert_eq!(mode_line(mode, true, "embed:1", list), CANNOT_CHAT);
        }
        open(&mut h);
        assert!(h.query_by_role_and_label(Role::Button, "plain:1").is_some());
        assert!(h.query_by_role_and_label(Role::Button, "embed:1").is_none());
    }
}
