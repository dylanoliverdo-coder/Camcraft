//! #3783: the provider list, the model list and the plain mode text of the AI Chat panel.
//! Provenance: our own structural UI tests over the issue's "Done means".
//! Gate map (M4.4): covers ui::egui_app::ai_chat::model_mode, ui::egui_app::ai_chat::model_picker, ui::egui_app::ai_chat::transport.

use egui::accesskit::Role;
use egui_kittest::kittest::Queryable;

use super::*;

const PROVIDERS: [&str; 6] = [
    "Anthropic (Cloud)",
    "OpenAI (ChatGPT models)",
    "Gemini (Cloud)",
    "Offline local (Ollama)",
    "Local Prompt-JSON",
    "Local Q&A (Read-Only)",
];

fn panel() -> Harness<'static, ShellUi> {
    let mut h = blank_harness();
    h.run_steps(2);
    toggle_ai_chat_via_view_door(&mut h);
    h
}

/// Pick a provider row. A missing row is a failed assertion, not a missing widget.
fn pick(h: &mut Harness<'static, ShellUi>, label: &str) {
    h.get_by_role_and_label(Role::ComboBox, "Provider").click();
    h.run_steps(2);
    let row = h.query_by_role_and_label(Role::Button, label).map(|row| row.click());
    assert!(row.is_some(), "the Provider list has no row '{label}'");
    h.run_steps(2);
}

#[test]
fn provider_list_has_one_openai_row_and_keeps_the_local_modes() {
    let mut h = panel();
    h.get_by_role_and_label(Role::ComboBox, "Provider").click();
    h.run_steps(2);
    for label in PROVIDERS {
        assert!(
            h.query_by_role_and_label(Role::Button, label).is_some(),
            "the Provider list must offer '{label}'"
        );
    }
    for label in ["OpenAI Responses (Cloud)", "OpenAI Chat (Cloud)"] {
        assert!(
            h.query_by_role_and_label(Role::Button, label).is_none(),
            "'{label}' is a wire format, not a provider"
        );
    }
}

#[test]
fn every_provider_offers_a_model_list_and_keeps_the_text_field() {
    let mut h = panel();
    for label in PROVIDERS {
        pick(&mut h, label);
        assert!(
            h.query_by_role_and_label(Role::ComboBox, "Choose model").is_some(),
            "{label} must offer a model list"
        );
        assert!(
            h.query_by_role_and_label(Role::TextInput, "Model").is_some(),
            "{label} must keep the typed model"
        );
    }
}

#[test]
fn panel_names_the_mode_in_plain_words() {
    let mut h = panel();
    for (label, model, sentence) in [
        ("Anthropic (Cloud)", "", "This model can read and change the project."),
        (
            "Offline local (Ollama)",
            "some-model:latest",
            "CamCraft checks what this model can do when you send.",
        ),
        (
            "Local Prompt-JSON",
            "some-model:latest",
            "This model can propose changes. You confirm each change before it runs.",
        ),
        (
            "Local Q&A (Read-Only)",
            "some-model:latest",
            "This model can answer questions but cannot change the project.",
        ),
    ] {
        pick(&mut h, label);
        h.state_mut().state.ai_chat.model_input = model.to_owned();
        h.run_steps(2);
        assert!(h.query_by_label(sentence).is_some(), "{label} must say: {sentence}");
        for jargon in ["Mode:", "Endpoint:"] {
            assert!(
                h.query_by_label_contains(jargon).is_none(),
                "{label} must not show the jargon '{jargon}'"
            );
        }
    }
}

#[test]
fn each_provider_has_one_plain_sentence() {
    let mut h = panel();
    for (label, place) in PROVIDERS.into_iter().zip([
        "Runs on Anthropic's servers.",
        "Runs on OpenAI's servers.",
        "Runs on Google's servers.",
        "Runs on this computer with Ollama and costs nothing per message. The model decides",
        "Runs on this computer with Ollama and costs nothing per message. It can change",
        "Runs on this computer with Ollama and costs nothing per message. It cannot change",
    ]) {
        pick(&mut h, label);
        assert_eq!(
            h.query_all_by_label_contains(place).count(),
            1,
            "{label} must say one time where it runs"
        );
    }
}
