//! The Report door (#1696): one place to file a bug or ask for a feature.
//! It opens the repository's issue form in the browser with the title,
//! the body and the label filled in, and it puts a picture of the whole
//! application window on the clipboard so the user can paste it in.
//!
//! Provenance: our own. GitHub's prefill query (`issues/new?title=…&body=
//! …&labels=…`) is its documented new-issue URL form; it applies only to a
//! blank issue template, so the repository also gained `blank-issue.md`.
//! The picture is the whole window, not only the 3D view: egui's viewport
//! screenshot command (`ViewportCommand::Screenshot`), answered by the
//! native shell's capture module (shell_window/capture.rs), specced from
//! egui's public capture contract and the shape of the report dialog the
//! maintainer pointed at (SolidCraft, #1696; his GUI finding: a model-area
//! picture is not what a triage needs). Their code was not read; the
//! mechanism is egui's public API. No vendor material consulted.

use std::sync::Arc;

use egui::mutex::Mutex;
use egui::{Button, ColorImage, Context, Id, Image, Response, ScreenshotCallback, TextEdit, Ui, Vec2};

use super::icons::{Icon, IconSet};
use crate::state::State;

/// The repository's blank-issue page: prefill only works on the blank
/// template, not on an issue form.
const ISSUE_NEW_URL: &str = "https://github.com/NeoTech/Camcraft/issues/new";

type ShotMailbox = Arc<Mutex<Option<Arc<ColorImage>>>>;

fn shot_key() -> Id {
    Id::unique("camcraft-report-shot")
}

/// The callback owns only the mailbox, so it can also answer after the
/// dialog closes without holding the context alive.
pub(super) fn screenshot_callback(ctx: &Context) -> ScreenshotCallback {
    ctx.data_mut(|data| {
        let mailbox = Arc::clone(data.get_temp_mut_or_default::<ShotMailbox>(shot_key()));
        let callback = ScreenshotCallback::new(move |image| {
            // Like the old event reader, use the first report picture in a frame.
            mailbox.lock().get_or_insert(image);
        });
        data.get_temp_mut_or_default::<Vec<ScreenshotCallback>>(shot_key())
            .push(callback.clone());
        callback
    })
}

/// A screenshot callback carries only success. The native shell takes these
/// identities with the frame output to distinguish report failures.
#[cfg(any(test, not(target_arch = "wasm32")))]
pub(super) fn take_screenshot_callbacks(ctx: &Context) -> Vec<ScreenshotCallback> {
    ctx.data_mut(|data| data.remove_temp::<Vec<ScreenshotCallback>>(shot_key()))
        .unwrap_or_default()
}

/// A failed report read-back still answers the door if it closed.
#[cfg(not(target_arch = "wasm32"))]
pub(super) fn capture_failed(state: &mut State) {
    *state.status = "Screenshot: picture was not copied - the text report is complete".to_owned();
}

/// What the user files: a defect, or an enhancement. The two GitHub
/// labels are the repository's existing `bug` and `enhancement`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ReportKind {
    Bug,
    Feature,
    MachineSupport,
}

impl ReportKind {
    /// The window's button for this kind.
    #[must_use]
    pub(crate) fn button(self) -> &'static str {
        match self {
            Self::Bug => "Report a bug",
            Self::Feature => "Request a feature",
            Self::MachineSupport => "Report machine support",
        }
    }

    /// The label GitHub puts on the new issue.
    #[must_use]
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Bug => "bug",
            Self::Feature => "enhancement",
            Self::MachineSupport => "area:post",
        }
    }
}

/// Percent-encode one query value. Only ASCII unreserved bytes pass
/// through; a space takes `+`, as GitHub's own query forms read.
pub(crate) fn url_encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => out.push(b as char),
            b' ' => out.push('+'),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

/// #5160: prefill fields for `.github/ISSUE_TEMPLATE/machine-support.yml`:
/// `(release, post_name, machine_name, control_model, nc_software)`.
/// User posts are named as a file name only, with no directory.
pub(crate) fn support_prefill(state: &State) -> (String, String, String, String, String) {
    let release = env!("CARGO_PKG_VERSION").to_owned();
    let post_name = match camcraft_app::posting::post_of(&state.world) {
        camcraft_app::schema::PostRef::Builtin => "Built-in".to_owned(),
        camcraft_app::schema::PostRef::Named(n) => n,
        camcraft_app::schema::PostRef::File(p) => std::path::Path::new(&p)
            .file_name()
            .and_then(|s| s.to_str())
            .filter(|s| !s.is_empty())
            .unwrap_or("custom.cps")
            .to_owned(),
    };
    let (mpath, machine) = camcraft_app::machine::of(&state.world);
    let machine_name = machine
        .as_ref()
        .map(|m| m.model.trim())
        .filter(|n| !n.is_empty())
        .map(str::to_owned)
        .or_else(|| {
            std::path::Path::new(&mpath)
                .file_name()
                .and_then(|s| s.to_str())
                .filter(|s| !s.is_empty())
                .map(str::to_owned)
        })
        .unwrap_or_else(|| "none".to_owned());
    let (control_model, nc_software) = machine
        .as_ref()
        .and_then(|m| m.controller_identity.as_ref())
        .map(|id| (id.model.clone(), id.nc_software.clone()))
        .unwrap_or_default();
    (release, post_name, machine_name, control_model, nc_software)
}

/// #5160: prefilled URL for `.github/ISSUE_TEMPLATE/machine-support.yml`.
#[must_use]
pub(crate) fn machine_support_url(state: &State, title: &str) -> String {
    let (release, post_name, machine_name, control_model, nc_software) = support_prefill(state);
    format!(
        "{ISSUE_NEW_URL}?template=machine-support.yml&title={}&labels={}&release={}&post-name={}&machine-model={}&control-model={}&nc-software={}",
        url_encode(title),
        url_encode(ReportKind::MachineSupport.label()),
        url_encode(&release),
        url_encode(&post_name),
        url_encode(&machine_name),
        url_encode(&control_model),
        url_encode(&nc_software),
    )
}

/// The prefilled new-issue URL for one kind of report. GitHub opens the
/// blank template with the title and body already typed and the right
/// label ticked; the user adds the story and pastes the picture.
#[must_use]
pub(crate) fn issue_url(kind: ReportKind, title: &str, body: &str) -> String {
    format!(
        "{ISSUE_NEW_URL}?title={}&body={}&labels={}",
        url_encode(title),
        url_encode(body),
        url_encode(kind.label()),
    )
}

/// The body: the two questions a triage needs answered, then the plain
/// text the Debug info window reports (#157) - same fields, one source.
/// The body travels to GitHub in the URL, so it takes the shared form of
/// that report: file names only, never a directory of the user (#2744).
#[must_use]
pub(crate) fn report_body(state: &State) -> String {
    let mut out = String::new();
    out.push_str("<!-- CamCraft filled in the title, this text and the label. -->\n\n");
    out.push_str("**What happened**\n\n\n\n**Steps to reproduce**\n\n1. \n\n");
    out.push_str("---\n\n");
    out.push_str(&super::debug_info::shared_report(state));
    if cfg!(not(target_arch = "wasm32")) {
        out.push_str("\n\nScreenshot: CamCraft is copying the whole window to the clipboard - paste it into this description.");
    } else {
        out.push_str("\n\nScreenshot: paste a picture of the window into this description.");
    }
    out
}

/// Ask the shell for a picture of the whole window (#1696). The native
/// shell answers one frame later, with the dialog on screen; the browser
/// shell cannot serve a window capture, so there the report stays text.
pub(crate) fn request_screenshot(ctx: &Context) {
    if cfg!(target_arch = "wasm32") {
        let _ = ctx;
        return;
    }
    ctx.send_viewport_cmd_to(
        egui::ViewportId::ROOT,
        egui::ViewportCommand::Screenshot(screenshot_callback(ctx)),
    );
}

/// A picture that answers our request, if one arrived this frame.
fn taken_shot(ctx: &Context) -> Option<Arc<ColorImage>> {
    let mailbox = ctx.data(|data| data.get_temp::<ShotMailbox>(shot_key()))?;
    mailbox.lock().take()
}

/// The status strip's door: the glyph when the icon set is up, the words
/// when it is not (the Debug info door's degrade law). Both answer to
/// "Report an issue" - the name the issue forms promise.
pub(super) fn button(ui: &mut Ui, icons: Option<&IconSet>) -> Response {
    let resp = match icons.and_then(|s| s.texture(Icon::Report)) {
        Some(tex) => {
            let ink = ui.visuals().text_color();
            let glyph = Image::new(tex).fit_to_exact_size(Vec2::splat(16.0)).tint(ink);
            ui.add(Button::image(glyph).frame(false)).on_hover_text("Report an issue")
        }
        None => ui.small_button("Report an issue"),
    };
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Report an issue"));
    resp
}

/// The window: a title field and the two kinds. One press opens the
/// prefilled GitHub form and asks the shell for the window picture; when
/// the picture arrives the window puts it on the clipboard and answers
/// with the status strip's word.
/// Allocates nothing while closed; closed by default on a fresh State,
/// the shell's window law.
pub(crate) fn window(ctx: &Context, state: &mut State) {
    // The picture is taken with this window up and lands a frame later,
    // so read it even when the dialog has been closed since: a user who
    // clicks and closes still gets the clipboard picture they were told
    // was coming.
    if let Some(image) = taken_shot(ctx) {
        ctx.output_mut(|o| {
            o.commands.push(egui::OutputCommand::CopyImage((*image).clone()));
        });
        *state.status = "Screenshot: CamCraft copied the whole window to the clipboard".to_owned();
    }
    if !state.report_open {
        return;
    }
    let id = Id::unique("report-issue");
    let folded = ctx.data(|d| d.get_temp::<bool>(id.with("collapsed"))).unwrap_or(false);
    let mut open = true;
    let mut filed: Option<ReportKind> = None;
    super::window_chrome::window(ctx, "Report an issue")
        .id(id)
        .title_bar(false)
        .resizable(!folded)
        .default_size([440.0, 180.0])
        .show(ctx, |ui| {
            if super::window_chrome::title_row(ui, id, "Report an issue", &mut open) {
                return;
            }
            ui.separator();
            ui.label("CamCraft fills the title, the description and the label into GitHub, and copies the whole window to the clipboard. Type a short title:");
            let r = ui.add_sized(
                [ui.available_width(), 0.0],
                TextEdit::singleline(&mut state.report_title).hint_text("e.g. Contour leaves a witness line"),
            );
            // #1119: the prompt above is long; the field takes a short name.
            let _ = super::fields::named(r, "Issue title");
            ui.horizontal(|ui| {
                for kind in [ReportKind::Bug, ReportKind::Feature, ReportKind::MachineSupport] {
                    if ui.button(kind.button()).clicked() {
                        filed = Some(kind);
                    }
                }
            });
            ui.label("Before you file: check the open issues. A duplicate wastes both our times.");
        });
    if let Some(kind) = filed {
        // The shell answers the request a frame later, once the window
        // has repainted with the dialog up: the shot shows the whole
        // app - panels, tabs, status strip, 3D view - the picture the
        // triage needs (the maintainer's GUI finding, #1696).
        request_screenshot(ctx);
        let url = match kind {
            ReportKind::MachineSupport => machine_support_url(state, &state.report_title),
            _ => {
                let body = report_body(state);
                issue_url(kind, &state.report_title, &body)
            }
        };
        ctx.open_url(egui::OpenUrl::new_tab(&url));
        *state.status = format!(
            "{}: camcraft filled the new issue and is copying the window to the clipboard - add the story and paste the picture",
            kind.button()
        );
    }
    state.report_open = open;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_screenshot_callback_matches_only_itself() {
        let ctx = Context::default();
        let first = screenshot_callback(&ctx);
        let second = screenshot_callback(&ctx);
        assert_eq!(first, first.clone());
        assert_ne!(first, second);
        assert_eq!(take_screenshot_callbacks(&ctx), [first, second]);
        assert!(take_screenshot_callbacks(&ctx).is_empty());
    }

    #[test]
    fn machine_support_prefill_names_release_post_file_only_machine_and_identity() {
        let mut state = State::default();
        let mut m = camcraft_app::machine::parse_mch(r#"{"general":{"kind":"mill"}}"#).expect("mill");
        m.model = "Haas VF-2".to_owned();
        m.controller_identity = Some(camcraft_app::machine::ControllerIdentity {
            model: "NGC".to_owned(),
            nc_software: "100.22.000.1000".to_owned(),
            installed_options: None,
        });
        let load = camcraft_app::commands::LoadMachine::new(&state.world, "vf2.mch".into(), Some(m)).expect("load");
        state.history.execute(&state.world, load);
        let dir = std::env::temp_dir().join(format!("camcraft-5160-secret-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("temp dir");
        let cps_path = dir.join("my_custom.cps");
        std::fs::write(&cps_path, "description = \"custom\";\n").expect("write cps");
        let post = camcraft_app::commands::SelectPost::new(
            &state.world,
            camcraft_app::schema::PostRef::File(cps_path.to_string_lossy().into_owned()),
        )
        .expect("select post");
        state.history.execute(&state.world, post);
        let _ = std::fs::remove_dir_all(&dir);

        let (rel, post_name, machine_name, ctrl, nc) = support_prefill(&state);
        assert_eq!(rel, env!("CARGO_PKG_VERSION"));
        assert_eq!(post_name, "my_custom.cps");
        assert_eq!(machine_name, "Haas VF-2");
        assert_eq!(ctrl, "NGC");
        assert_eq!(nc, "100.22.000.1000");

        let url = machine_support_url(&state, "VF-2 test");
        assert!(url.contains("template=machine-support.yml"), "{url}");
        assert!(url.contains("post-name=my_custom.cps"), "{url}");
        assert!(!url.contains("secret"), "{url}");
        assert_eq!(ReportKind::MachineSupport.button(), "Report machine support");
    }
}
