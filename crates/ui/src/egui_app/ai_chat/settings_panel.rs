//! Provenance: issue #3781 setup workflow and public provider account pages.

use camcraft_app::ai::{KeyName, by_id};
use egui::Ui;
use solidcraft_ui_kit::Action;

use super::settings::{Settings, SettingsAction, SettingsRequest};
use super::settings_text::OLLAMA_SERVER;

pub(crate) fn draw(ui: &mut Ui, settings: &mut Settings, preset: &str, model: &str, offline: bool) {
    let _span = crate::frame_cost::span("ui/ai_chat.settings");
    settings.sync(SettingsRequest {
        preset_id: preset.into(),
        model: model.into(),
        offline_only: offline,
    });
    if let Some(wake) = settings.next_wake(camcraft_app::clock::Instant::now()) {
        ui.ctx().request_repaint_after(wake);
    }
    if settings.status_failed() {
        // #6300: the word here; the reason is a row of the Issues card.
        ui.label(crate::status_reasons::word_line("Provider check failed"));
    } else {
        ui.label(&settings.status);
    }
    let name = by_id(preset).and_then(|p| p.key);
    ui.horizontal_wrapped(|ui| {
        if name.is_some() && ui.button("Set API key...").clicked() {
            settings.close_editor();
            settings.editing = true;
        }
        let test = ui
            .add_enabled(
                !settings.busy() && !settings.no_key,
                egui::Button::new("Test"),
            )
            .on_disabled_hover_text(if settings.no_key {
                "Set an API key first. Test needs a key."
            } else {
                "A check is in progress."
            });
        if test.clicked() {
            settings.start(SettingsAction::Test);
        }
        if name.is_some()
            && ui
                .add_enabled(!settings.busy(), egui::Button::new("Remove"))
                .clicked()
        {
            settings.close_editor();
            settings.start(SettingsAction::Remove);
        }
    });
    if let Some(name) = name {
        egui::CollapsingHeader::new("API key help").show(ui, |ui| {
            ui.label(
                "An API key is a secret password that lets CamCraft use your provider account.",
            );
            ui.label(
                "Ready means a key was found. Test sends a small request and can cost credits.",
            );
            provider_help(ui, name);
            keychain_help(ui);
        });
        draw_editor(ui, settings, name);
    } else {
        ui.label(format!(
            "CamCraft does not start Ollama. It connects to Ollama at {OLLAMA_SERVER}. \
             Start the Ollama app or run ollama serve first."
        ));
        egui::CollapsingHeader::new("Ollama setup").show(ui, |ui| {
            ui.hyperlink_to("Download Ollama", "https://ollama.com/download");
            ui.label("Install and start Ollama. In Terminal, run ollama pull followed by the Model name above. Then click Test.");
            ui.label("If the app is not running, start the server with ollama serve. It listens at http://localhost:11434.");
            ui.label("If the Ollama app is in your menu bar, the server is already running. Do not start a second one.");
            ui.label("Check the server with curl http://localhost:11434/api/version or ollama list. Model must match an installed name exactly.");
            ui.label("Set these environment variables before ollama serve:");
            ui.label("OLLAMA_HOST=127.0.0.1:11500 changes the port. This panel uses http://localhost:11434/v1 and has no endpoint field yet.");
            ui.label("OLLAMA_HOST=0.0.0.0:11434 exposes the server to the network. Anyone on that network can use it. This panel connects only to loopback.");
            ui.label("OLLAMA_CONTEXT_LENGTH=32768 gives the tools more context, if memory permits.");
            ui.label("OLLAMA_KEEP_ALIVE=30m keeps the model loaded between messages.");
            ui.hyperlink_to("Install a model", "https://docs.ollama.com/quickstart");
        });
    }
}

fn draw_editor(ui: &mut Ui, settings: &mut Settings, name: KeyName) {
    if !settings.editing {
        return;
    }
    let ctx = ui.ctx().clone();
    crate::egui_app::icons::ensure_kit_icons();
    // The AI pane draws inside a surface whose labels are already
    // translated; the kit window reads its own words (the title row's
    // close) from the catalog again.
    let _labels = solidcraft_ui_text::catalog_labels();
    let busy = settings.busy();
    // #5958: the kit's window. `fields`: Enter belongs to the key field and
    // never saves. Escape, the title row's close and Cancel key entry drop
    // the draft; only Save key stores it.
    // Escape closes only the top kit window (`kit_window`).
    settings.editor_drawn = true;
    let id = egui::Id::unique("ai_key_editor");
    let window = solidcraft_ui_kit::Window::new(id, "settings", "Set API key")
        .fields()
        .cards(crate::egui_app::kit_window::cards(440.0))
        .actions("Save key", "Cancel key entry", None);
    let (closed, answer) = crate::egui_app::kit_window::under_escape_rule(&ctx, id, || {
        window.show(&ctx, !busy, |ui| {
            crate::egui_app::kit_window::wrap_text(ui);
            ui.label(format!("{} API key", name.label()));
            ui.label(
                "Paste a new key. Save replaces the stored key. CamCraft never shows a saved key.",
            );
            let label = ui.label("API key");
            ui.add(egui::TextEdit::singleline(&mut settings.draft).password(true))
                .labelled_by(label.id);
            if settings.status_failed() {
                ui.label(crate::status_reasons::word_line("Provider check failed"));
            } else {
                ui.label(&settings.status);
            }
            provider_help(ui, name);
            keychain_help(ui);
        })
    });
    if answer == Action::Ok && !busy {
        settings.save();
    } else if closed || answer == Action::Cancel {
        settings.close_editor();
    }
}

fn provider_help(ui: &mut Ui, name: KeyName) {
    let (keys, billing, limits) = match name {
        KeyName::Anthropic => (
            "https://platform.claude.com/settings/keys",
            "https://platform.claude.com/settings/billing",
            "https://platform.claude.com/settings/spend-limits",
        ),
        KeyName::OpenAi => (
            "https://platform.openai.com/api-keys",
            "https://platform.openai.com/settings/organization/billing/overview",
            "https://platform.openai.com/settings/organization/limits",
        ),
        KeyName::Gemini => (
            "https://aistudio.google.com/api-keys",
            "https://ai.google.dev/gemini-api/docs/billing",
            "https://aistudio.google.com/usage",
        ),
    };
    ui.hyperlink_to("Get or manage an API key", keys);
    match name {
        KeyName::Anthropic => {
            ui.label("1. Sign in to the Anthropic console. Open Settings > API keys.");
            ui.label("2. Click Create key. Name it, for example CamCraft on my Mac.");
            ui.label("If the console asks \"Where does your code run?\", choose Somewhere else - Use an API key. The other choices do not give a key.");
            ui.label("3. Copy the key now. It starts with sk-ant- and appears only once.");
        }
        KeyName::OpenAi => {
            ui.label("A ChatGPT subscription does not include API access. The key needs its own billing at platform.openai.com.");
            ui.label("1. Sign in to the OpenAI platform. Open API keys.");
            ui.label("2. Create a new secret key. Name it CamCraft on my Mac.");
            ui.label("3. Copy the secret key now. You cannot view it again.");
        }
        KeyName::Gemini => {
            ui.label("A Gemini app subscription does not include an API key. Get the key from Google AI Studio.");
            ui.label("1. Sign in to Google AI Studio. Open API keys.");
            ui.label("2. Create an API key and choose a project. Name the key for this computer.");
            ui.label("3. Copy the key from AI Studio.");
        }
    }
    ui.label("4. Paste the key above and click Save key.");
    ui.label(
        "5. Keep it secret, like a password. To revoke it, delete it on the provider's key page.",
    );
    ui.label("6. Cloud use can cost credits. Check billing and spending controls before Send.");
    ui.horizontal_wrapped(|ui| {
        ui.hyperlink_to("Billing / credits", billing);
        ui.hyperlink_to("Usage / spending controls", limits);
    });
}

fn keychain_help(ui: &mut Ui) {
    ui.label("The key stays in the OS keychain, outside the project. An environment key takes priority. Remove deletes only the stored key.");
    ui.label("On macOS, the first key read can ask for the login keychain password. This is normally your Mac login password.");
    ui.label("Choose Always Allow for CamCraft. Allow permits one read and asks again on the next Send. Never enter this password in CamCraft.");
    ui.label("CamCraft is not code-signed. macOS can ask again after an update; this is expected.");
    ui.label("Windows uses Credential Manager and may ask for access. Linux uses Secret Service and may ask you to unlock the keyring. These systems can also work without a prompt.");
}
