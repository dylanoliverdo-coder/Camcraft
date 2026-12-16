//! The NC editor window. A CAM system starts it with the posted file's path as
//! its only argument (Mastercam: Start/Exit > Editor > Other). Ctrl+S keeps a
//! draft; "Write to file" writes over the post only while the post on disk is
//! still the one opened. Provenance: our own tool over eframe's native runner,
//! the ui-kit's theme and G-code colours, and camcraft-gcode's reader.

mod hub_pane;

use std::path::{Path, PathBuf};

use camcraft_nc_editor::hub::{origin, sheet_request};
use camcraft_nc_editor::{EditError, Posted, Summary, default_drafts_root, line_start, summary};
use camcraft_ui_kit::{gcode_highlight, theme};

const APP: &str = "JourneymanNC";

/// What the CAM system passed: the posted file, and optionally the Hub and the
/// post's context (`--hub URL --job J --mcam PATH --group G`).
#[derive(Default)]
struct Args {
    path: Option<PathBuf>,
    hub: Option<String>,
    job: Option<String>,
    mcam: Option<String>,
    group: Option<String>,
}

fn args(raw: Vec<std::ffi::OsString>) -> Args {
    let mut a = Args::default();
    let mut it = raw.into_iter();
    let text = |v: Option<std::ffi::OsString>| v.and_then(|v| v.into_string().ok());
    while let Some(x) = it.next() {
        match x.to_str() {
            Some("--hub") => a.hub = text(it.next()),
            Some("--job") => a.job = text(it.next()),
            Some("--mcam") => a.mcam = text(it.next()),
            Some("--group") => a.group = text(it.next()),
            _ if a.path.is_none() => a.path = Some(PathBuf::from(x)),
            _ => {}
        }
    }
    a
}

/// The Hub: `--hub`, else `hub_address.txt` beside the program (as the Mastercam
/// add-in reads it); the shop's CA from `hub-ca.pem` beside the program.
fn hub_from(arg: Option<&str>) -> (Option<String>, Option<Vec<u8>>) {
    let dir = std::env::current_exe().ok().and_then(|e| e.parent().map(Path::to_path_buf));
    let file = dir.as_ref().and_then(|d| std::fs::read_to_string(d.join("hub_address.txt")).ok());
    let url = arg.map(str::to_owned).or(file).and_then(|u| origin(&u));
    let ca = dir.and_then(|d| std::fs::read(d.join("hub-ca.pem")).ok());
    (url, ca)
}

struct Editor {
    hub: Option<hub_pane::HubPane>,
    job: Option<String>,
    mcam: Option<String>,
    group: Option<String>,
    posted: Option<Posted>,
    error: Option<String>,
    note: String,
    drafts: PathBuf,
    summary: Option<Summary>,
    /// The text changed since the summary was read; when it last changed.
    stale: Option<std::time::Instant>,
    jump: Option<usize>,
    /// A close was refused because the draft could not be kept; the next close goes through.
    close_refused: bool,
}

/// The group a posted name ends with, e.g. `OP1` in `14-001-OP1.NC`: the last
/// `-` or `_` part of the file stem, when it has a letter and a digit.
fn group_tail(path: &std::path::Path) -> Option<String> {
    let stem = path.file_stem()?.to_str()?;
    let tail = stem.rsplit(['-', '_']).next()?.trim();
    let ok = tail.len() <= 40
        && tail.chars().any(|c| c.is_ascii_alphabetic())
        && tail.chars().any(|c| c.is_ascii_digit())
        && tail.chars().all(|c| c.is_ascii_alphanumeric());
    (ok && tail != stem).then(|| tail.to_owned())
}

/// The summary is read again once typing pauses this long.
const SUMMARY_PAUSE: std::time::Duration = std::time::Duration::from_millis(400);

impl Editor {
    fn new(a: Args, ctx: &egui::Context) -> Editor {
        let drafts = default_drafts_root(APP);
        let (url, ca) = hub_from(a.hub.as_deref());
        let mut note = String::new();
        let hub = url.and_then(|u| match hub_pane::HubPane::start(u, ca, ctx.clone()) {
            Ok(mut h) => {
                h.job = a.job.clone().unwrap_or_default();
                h.operation = a.group.clone().or_else(|| a.path.as_deref().and_then(group_tail)).unwrap_or_default();
                Some(h)
            }
            Err(e) => {
                note = e.to_string();
                None
            }
        });
        let (posted, error) = match a.path {
            None => (None, Some("Start the editor with a posted program's path.".to_owned())),
            Some(p) => match Posted::open(&p) {
                Ok(x) => (Some(x), None),
                Err(e) => (None, Some(format!("{}: {e}", p.display()))),
            },
        };
        Editor {
            hub,
            job: a.job,
            mcam: a.mcam,
            group: a.group,
            posted,
            error,
            note,
            drafts,
            summary: None,
            stale: None,
            close_refused: false,
            jump: None,
        }
    }

    /// Keep the text as a draft; false (with the reason shown) when it was not kept.
    fn save_draft(&mut self) -> bool {
        let Some(p) = &self.posted else { return false };
        let (kept, note) = match p.save_draft(&self.drafts) {
            Ok(path) => (true, format!("Draft kept: {}", path.display())),
            Err(e) => (false, format!("Draft not kept: {e}")),
        };
        self.note = note;
        kept
    }

    fn write_back(&mut self) {
        let Some(p) = &mut self.posted else { return };
        self.note = match p.write_back() {
            Ok(()) => "Written to the posted file.".to_owned(),
            Err(EditError::ChangedOnDisk) => {
                "Not written: the posted file changed since it opened. Your text is kept; save a draft and reopen the post."
                    .to_owned()
            }
            Err(e) => format!("Not written: {e}"),
        };
    }
}

impl eframe::App for Editor {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let save = egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, egui::Key::S);
        if ui.ctx().input_mut(|i| i.consume_shortcut(&save)) {
            self.save_draft();
        }
        let Some(posted) = self.posted.as_ref() else {
            egui::CentralPanel::default().show(ui, |ui| {
                ui.heading("Journeyman NC");
                ui.label(self.error.as_deref().unwrap_or(""));
            });
            return;
        };
        let name = posted.path.file_name().and_then(|n| n.to_str()).unwrap_or("program").to_owned();
        let modified = posted.modified();
        let paused = self.stale.is_none_or(|t| t.elapsed() >= SUMMARY_PAUSE);
        if self.summary.is_none() || (self.stale.is_some() && paused) {
            self.summary = Some(summary(&posted.text));
            self.stale = None;
        } else if let Some(t) = self.stale {
            ui.ctx().request_repaint_after(SUMMARY_PAUSE.saturating_sub(t.elapsed()));
        }
        // Closing with unsaved edits keeps them as a draft first.
        // If the draft cannot be kept, the first close is refused with the reason shown;
        // closing again closes without keeping them (never a window that cannot close).
        if ui.ctx().input(|i| i.viewport().close_requested()) && modified && !self.close_refused && !self.save_draft() {
            self.close_refused = true;
            self.note = format!("{} Close again to close without keeping these edits.", self.note);
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::CancelClose);
        }
        let mut save_clicked = false;
        let mut write_clicked = false;
        egui::Panel::top("bar").show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.strong(&name);
                if modified {
                    ui.label("edited");
                }
                ui.separator();
                save_clicked = ui.button("Save draft (Ctrl+S)").clicked();
                write_clicked = ui.add_enabled(modified, egui::Button::new("Write to file")).clicked();
            });
        });
        egui::Panel::bottom("status").show(ui, |ui| {
            ui.horizontal(|ui| {
                if let Some(s) = &self.summary {
                    ui.label(format!("{} lines", s.lines));
                    if !s.tools.is_empty() {
                        let t: Vec<String> = s.tools.iter().map(|t| format!("T{t}")).collect();
                        ui.label(format!("tools {}", t.join(" ")));
                    }
                    match &s.error {
                        None => {
                            ui.label(format!("{} sections read", s.sections));
                        }
                        Some((line, msg)) => {
                            if *line > 0 && ui.link(format!("line {line}")).clicked() {
                                self.jump = Some(*line);
                            }
                            ui.label(msg.as_str());
                        }
                    }
                }
                if !self.note.is_empty() {
                    ui.separator();
                    ui.label(self.note.as_str());
                }
            });
        });
        if let Some(hub) = self.hub.as_mut() {
            let posted = self.posted.as_ref().expect("checked above");
            let (job, mcam, group) = (self.job.as_deref(), self.mcam.as_deref(), self.group.as_deref());
            egui::Panel::right("hub").default_size(340.0).show(ui, |ui| {
                // The Hub checks the post as the CAM system wrote it, and only while
                // the file on disk is still those bytes.
                hub.ui(ui, || {
                    let now = camcraft_nc_editor::read_post(&posted.path).map_err(|e| e.to_string())?;
                    if now != posted.original {
                        return Err("The posted file changed on disk. Reopen the new post.".to_owned());
                    }
                    let name = posted.path.file_name().and_then(|n| n.to_str()).unwrap_or_default();
                    sheet_request(name, &posted.original, job, mcam, group)
                });
            });
        }
        let jump = self.jump.take();
        let posted = self.posted.as_mut().expect("checked above");
        egui::CentralPanel::default().show(ui, |ui| {
            egui::ScrollArea::both().auto_shrink([false, false]).show(ui, |ui| {
                ui.horizontal_top(|ui| {
                    let lines = posted.text.split_inclusive('\n').count().max(1);
                    let gutter: String = (1..=lines).map(|n| format!("{n:>5}\n")).collect();
                    ui.add(
                        egui::Label::new(egui::RichText::new(gutter).monospace().weak()).selectable(false),
                    );
                    let mut layouter = |ui: &egui::Ui, text: &dyn egui::TextBuffer, wrap: f32| {
                        let job = gcode_highlight::text_job(ui, text.as_str(), wrap);
                        ui.fonts_mut(|f| f.layout_job(job))
                    };
                    let out = egui::TextEdit::multiline(&mut posted.text)
                        .id_salt("nc_text")
                        .code_editor()
                        .desired_width(f32::INFINITY)
                        .desired_rows(lines)
                        .layouter(&mut layouter)
                        .show(ui);
                    if out.response.changed() {
                        self.stale = Some(std::time::Instant::now());
                        // New edits: the next close tries to keep them again.
                        self.close_refused = false;
                    }
                    if let Some(line) = jump {
                        let at = line_start(&posted.text, line);
                        let chars = posted.text[..at].chars().count();
                        let cursor = egui::text::CCursor::new(chars);
                        let mut state = out.state;
                        state.cursor.set_char_range(Some(egui::text::CCursorRange::one(cursor)));
                        state.store(ui.ctx(), out.response.id);
                        out.response.request_focus();
                        let row = out.galley.pos_from_cursor(cursor);
                        ui.scroll_to_rect(row.translate(out.galley_pos.to_vec2()), Some(egui::Align::Center));
                    }
                });
            });
        });
        if save_clicked {
            self.save_draft();
        }
        if write_clicked {
            self.write_back();
        }
    }
}

fn main() -> eframe::Result {
    let a = args(std::env::args_os().skip(1).collect());
    let title = a
        .path
        .as_ref()
        .and_then(|p| p.file_name())
        .and_then(|n| n.to_str())
        .map(|n| format!("{n} - Journeyman NC"))
        .unwrap_or_else(|| "Journeyman NC".to_owned());
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_title(title).with_inner_size([1100.0, 800.0]),
        ..Default::default()
    };
    eframe::run_native(
        APP,
        options,
        Box::new(move |cc| {
            theme::apply_to(&cc.egui_ctx, &theme::Tokens::DARK);
            Ok(Box::new(Editor::new(a, &cc.egui_ctx)))
        }),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_group_comes_from_the_name_tail() {
        use std::path::Path;
        assert_eq!(group_tail(Path::new("C:/p/14-001-OP1.NC")).as_deref(), Some("OP1"));
        assert_eq!(group_tail(Path::new("C:/p/part_OP20.nc")).as_deref(), Some("OP20"));
        assert_eq!(group_tail(Path::new("C:/p/O1234.nc")), None, "no tail");
        assert_eq!(group_tail(Path::new("C:/p/a-b.nc")), None, "no digit");
    }

    #[test]
    fn mastercam_passes_the_path_alone_or_with_context() {
        let a = args(vec!["C:\\NC\\O1001.nc".into()]);
        assert_eq!(a.path, Some(PathBuf::from("C:\\NC\\O1001.nc")));
        assert!(a.hub.is_none() && a.job.is_none());
        let b = args(
            ["C:\\NC\\a.nc", "--job", "J-TEST-1", "--mcam", "C:\\P\\a.mcam", "--group", "OP1", "--hub", "http://127.0.0.1:8095"]
                .map(std::ffi::OsString::from)
                .to_vec(),
        );
        assert_eq!(b.job.as_deref(), Some("J-TEST-1"));
        assert_eq!(b.mcam.as_deref(), Some("C:\\P\\a.mcam"));
        assert_eq!(b.group.as_deref(), Some("OP1"));
        assert_eq!(b.hub.as_deref(), Some("http://127.0.0.1:8095"));
    }
}
