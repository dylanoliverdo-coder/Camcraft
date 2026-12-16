//! The Shop Hub side of the editor window: sign in by code, check the post
//! (its setup sheet and gates), and the sheet's setup timer. Every Hub call runs
//! on one worker thread; the window only reads answers.

use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

use camcraft_nc_editor::hub::{Hub, HubError, answer_ok, cart_request, s};
use serde_json::Value;

enum Ask {
    Claim(String),
    Sheet(Value),
    Cart(Value),
    Timer { part: String, revision: String, group: String },
    Start { part: String, revision: String, group: String, machine: String, program: String },
    End { part: String, id: String, why: String },
}

enum Got {
    Claimed(Result<Value, HubError>),
    Sheet(Value, Result<Value, HubError>),
    Timer(Result<Value, HubError>),
}

/// The timer's key, exactly as the sheet answer names it.
#[derive(Clone, Default)]
struct TimerRef {
    said: String,
    part: String,
    revision: String,
    group: String,
    program: String,
}

pub struct HubPane {
    origin: String,
    tx: Sender<Ask>,
    rx: Receiver<Got>,
    signed_in: bool,
    typed_code: String,
    busy: bool,
    note: String,
    sheet: Option<Value>,
    timer_ref: Option<TimerRef>,
    timer: Option<Value>,
    timer_asked: Option<Instant>,
    machine: String,
    why: String,
    /// The job a release goes to (Mastercam's `--job`, or typed).
    pub job: String,
}

impl HubPane {
    pub fn start(origin: String, ca_pem: Option<Vec<u8>>, ctx: egui::Context) -> Result<HubPane, HubError> {
        let mut hub = Hub::new(origin.clone(), ca_pem.as_deref())?;
        let (tx, worker_rx) = channel::<Ask>();
        let (worker_tx, rx) = channel::<Got>();
        std::thread::Builder::new()
            .name("hub".to_owned())
            .spawn(move || {
                for ask in worker_rx {
                    let got = match ask {
                        Ask::Claim(c) => Got::Claimed(hub.claim(&c)),
                        Ask::Sheet(body) => {
                            let r = hub.setup_sheet(&body);
                            Got::Sheet(body, r)
                        }
                        Ask::Cart(body) => {
                            let r = hub.cart(&body);
                            Got::Sheet(body, r)
                        }
                        Ask::Timer { part, revision, group } => Got::Timer(hub.timer(&part, &revision, &group)),
                        Ask::Start { part, revision, group, machine, program } => {
                            Got::Timer(hub.start(&part, &revision, &group, &machine, &program))
                        }
                        Ask::End { part, id, why } => Got::Timer(hub.end(&part, &id, &why)),
                    };
                    if worker_tx.send(got).is_err() {
                        break;
                    }
                    ctx.request_repaint();
                }
            })
            .map_err(|e| HubError::Unreachable(e.to_string()))?;
        Ok(HubPane {
            origin,
            tx,
            rx,
            signed_in: false,
            typed_code: String::new(),
            busy: false,
            note: String::new(),
            sheet: None,
            timer_ref: None,
            timer: None,
            timer_asked: None,
            machine: String::new(),
            why: String::new(),
            job: String::new(),
        })
    }

    fn ask(&mut self, a: Ask) {
        self.busy = self.tx.send(a).is_ok();
        if !self.busy {
            self.note = "The Shop Hub connection stopped. Close and reopen the editor.".to_owned();
        }
    }

    fn take(&mut self, r: Result<Value, HubError>) -> Option<Value> {
        match r {
            Ok(v) => Some(v),
            Err(HubError::SignIn) => {
                // The session ended: what it showed is no longer the person's to act on.
                self.signed_in = false;
                self.sheet = None;
                self.timer = None;
                self.timer_ref = None;
                self.note = HubError::SignIn.to_string();
                None
            }
            Err(e) => {
                self.note = e.to_string();
                None
            }
        }
    }

    fn receive(&mut self) {
        while let Ok(got) = self.rx.try_recv() {
            self.busy = false;
            match got {
                Got::Claimed(r) => {
                    self.typed_code.clear();
                    if self.take(r).is_some() {
                        self.signed_in = true;
                        self.note = "Signed in.".to_owned();
                    }
                }
                Got::Sheet(sent, r) => {
                    if let Some(doc) = self.take(r) {
                        if let Err(e) = answer_ok(&sent, &doc) {
                            self.note = e;
                            self.sheet = None;
                            self.timer = None;
                            self.timer_ref = None;
                            continue;
                        }
                        self.note.clear();
                        self.machine.clear();
                        self.timer_ref = doc.get("timer").filter(|t| t.is_object()).map(|t| TimerRef {
                            said: s(t, "said").to_owned(),
                            part: s(t, "part").to_owned(),
                            revision: s(t, "revision").to_owned(),
                            group: s(t, "group").to_owned(),
                            program: s(t, "program").to_owned(),
                        });
                        self.timer = None;
                        self.sheet = Some(doc);
                        if let Some(t) = self.timer_ref.clone() {
                            self.ask(Ask::Timer { part: t.part, revision: t.revision, group: t.group });
                            self.timer_asked = Some(Instant::now());
                        }
                    }
                }
                Got::Timer(r) => {
                    if let Some(doc) = self.take(r) {
                        if !s(&doc, "words").is_empty() {
                            self.note = s(&doc, "words").to_owned();
                        }
                        if self.machine.is_empty()
                            && let Some(m) = doc.get("machines").and_then(Value::as_array).and_then(|m| m.first())
                        {
                            self.machine = s(m, "id").to_owned();
                        }
                        self.timer = Some(doc);
                    }
                }
            }
        }
    }

    fn running(&self) -> Option<Value> {
        self.timer
            .as_ref()?
            .get("runs")?
            .as_array()?
            .iter()
            .find(|r| s(r, "state") == "running")
            .cloned()
    }

    /// The side panel. `post` gives the request body for the post as opened
    /// (only asked when the person presses Check).
    pub fn ui(&mut self, ui: &mut egui::Ui, post: impl FnOnce() -> Result<Value, String>) {
        self.receive();
        // Re-read a running timer about every 30 s: the machine's first cycle start stops it.
        if !self.busy
            && self.running().is_some()
            && self.timer_asked.is_none_or(|t| t.elapsed() >= Duration::from_secs(30))
            && let Some(t) = self.timer_ref.clone()
        {
            self.ask(Ask::Timer { part: t.part, revision: t.revision, group: t.group });
            self.timer_asked = Some(Instant::now());
        }
        if self.running().is_some() {
            ui.ctx().request_repaint_after(Duration::from_secs(5));
        }
        ui.heading("Shop Hub");
        ui.label(egui::RichText::new(&self.origin).weak());
        if !self.signed_in {
            ui.label("Get a six-digit code from Shop Hub in your browser, then type it here.");
            ui.horizontal(|ui| {
                ui.add(egui::TextEdit::singleline(&mut self.typed_code).desired_width(90.0).hint_text("123456"));
                if ui.add_enabled(!self.busy, egui::Button::new("Sign in")).clicked() {
                    let c = self.typed_code.clone();
                    self.ask(Ask::Claim(c));
                }
            });
        } else {
            let mut want: Option<bool> = None;
            ui.horizontal(|ui| {
                if ui.add_enabled(!self.busy, egui::Button::new("Check post")).clicked() {
                    want = Some(false);
                }
                ui.add(egui::TextEdit::singleline(&mut self.job).char_limit(40).desired_width(90.0).hint_text("job"));
                let can = !self.busy && !self.job.trim().is_empty();
                if ui
                    .add_enabled(can, egui::Button::new("Release to job"))
                    .on_hover_text("Runs the same gates; a pass becomes the job's cart list, a hold is kept as not released.")
                    .clicked()
                {
                    want = Some(true);
                }
            });
            if let Some(release) = want {
                match post().and_then(|b| if release { cart_request(&b, &self.job) } else { Ok(b) }) {
                    Ok(body) if release => self.ask(Ask::Cart(body)),
                    Ok(body) => self.ask(Ask::Sheet(body)),
                    Err(e) => self.note = e,
                }
            }
        }
        if self.busy {
            ui.spinner();
        }
        if !self.note.is_empty() {
            ui.label(self.note.as_str());
        }
        if let Some(doc) = self.sheet.clone() {
            ui.separator();
            sheet_ui(ui, &doc, &self.origin);
        }
        if self.timer_ref.is_some() && self.timer.is_some() {
            ui.separator();
            self.timer_ui(ui);
        }
    }

    fn timer_ui(&mut self, ui: &mut egui::Ui) {
        let Some(t) = self.timer.clone() else { return };
        let Some(r) = self.timer_ref.clone() else { return };
        ui.strong("Setup timer");
        if !r.said.is_empty() {
            ui.label(r.said.as_str());
        }
        if let Some(b) = t.get("baseline").filter(|b| b.is_object()) {
            let num = |k: &str| b.get(k).and_then(Value::as_f64);
            if let (Some(m), Some(n)) = (num("median_h"), num("jobs")) {
                let to = s(b, "runs_to");
                let to = if to.is_empty() { String::new() } else { format!(", to the {to}") };
                ui.label(egui::RichText::new(format!("Fulcrum setup median {m} h a job ({n} jobs{to})")).weak());
            }
            for k in ["source", "programming_inside"] {
                if !s(b, k).is_empty() {
                    ui.label(egui::RichText::new(s(b, k)).weak().small());
                }
            }
        }
        let running = self.running();
        if running.is_none() {
            let machines: Vec<(String, String)> = t
                .get("machines")
                .and_then(Value::as_array)
                .map(|m| m.iter().map(|m| (s(m, "id").to_owned(), s(m, "label").to_owned())).collect())
                .unwrap_or_default();
            let shown = machines.iter().find(|(id, _)| *id == self.machine).map(|(_, l)| l.clone()).unwrap_or_default();
            egui::ComboBox::from_id_salt("timer_machine").selected_text(shown).show_ui(ui, |ui| {
                for (id, label) in &machines {
                    ui.selectable_value(&mut self.machine, id.clone(), label);
                }
            });
            let program = if r.program.is_empty() { "any program".to_owned() } else { r.program.clone() };
            let go = egui::Button::new(format!("Start setup ({program})"));
            if ui.add_enabled(!self.busy && !self.machine.is_empty(), go).clicked() {
                self.ask(Ask::Start {
                    part: r.part.clone(),
                    revision: r.revision.clone(),
                    group: r.group.clone(),
                    machine: self.machine.clone(),
                    program: r.program.clone(),
                });
                self.timer_asked = Some(Instant::now());
            }
        } else if let Some(run) = &running {
            ui.horizontal(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut self.why)
                        .char_limit(200)
                        .desired_width(160.0)
                        .hint_text("why end by hand"),
                );
                if ui.add_enabled(!self.busy && !self.why.trim().is_empty(), egui::Button::new("End by hand")).clicked()
                {
                    let why = std::mem::take(&mut self.why);
                    self.ask(Ask::End { part: r.part.clone(), id: s(run, "id").to_owned(), why });
                }
            });
        }
        for run in t.get("runs").and_then(Value::as_array).into_iter().flatten() {
            ui.label(format!("{} · {} · {}", s(run, "machine_label"), s(run, "program"), s(run, "state")));
            ui.label(egui::RichText::new(s(run, "said")).weak());
        }
    }
}

fn cart_ui(ui: &mut egui::Ui, cart: &Value, origin: &str) {
    let state = match (cart.get("kept").and_then(Value::as_bool), cart.get("released").and_then(Value::as_bool)) {
        (Some(true), Some(true)) => "Released to the job's cart",
        (Some(true), _) => "Kept on the job's cart as NOT RELEASED",
        _ => "Nothing kept on the cart",
    };
    ui.strong(format!("{state} (job {})", s(cart, "job")));
    ui.label(s(cart, "said"));
    let url = s(cart, "url");
    if url.starts_with("/api/job/cart") {
        ui.hyperlink_to("Open the job's cart", format!("{origin}{url}"));
    }
}

fn sheet_ui(ui: &mut egui::Ui, doc: &Value, origin: &str) {
    if let Some(cart) = doc.get("cart").filter(|c| c.is_object()) {
        cart_ui(ui, cart, origin);
        ui.separator();
    }
    let verdict = s(doc, "verdict");
    ui.strong(match verdict {
        "pass" => "Setup sheet: pass",
        "hold" => "Setup sheet: hold",
        "no_sheet" => "No setup sheet",
        other => other,
    });
    ui.label(s(doc, "said"));
    if let Some(sheet) = doc.get("sheet") {
        ui.horizontal(|ui| {
            for (key, label) in [("url", "Open setup sheet"), ("print", "Print sheet")] {
                let url = s(sheet, key);
                // Only the Hub's own sheet pages, on the Hub this editor signed in to.
                if url.starts_with("/app/") || url.starts_with("/api/part/setup-sheet-export") {
                    ui.hyperlink_to(label, format!("{origin}{url}"));
                }
            }
        });
    }
    egui::ScrollArea::vertical().id_salt("gates").max_height(260.0).show(ui, |ui| {
        for g in doc.get("gates").and_then(Value::as_array).into_iter().flatten() {
            ui.label(format!("{} — {}", s(g, "name"), s(g, "state")));
            if !s(g, "said").is_empty() {
                ui.label(egui::RichText::new(s(g, "said")).weak());
            }
            for row in g.get("rows").and_then(Value::as_array).into_iter().flatten() {
                ui.label(egui::RichText::new(format!("  · {}", row_words(row))).small());
            }
        }
    });
}

/// One gate row as a line: a string as it is; an object's plain values as
/// `key: value` (lists joined; empty strings and nested objects left out).
fn row_words(row: &Value) -> String {
    match row {
        Value::String(t) => t.clone(),
        Value::Object(m) => m
            .iter()
            .filter_map(|(k, v)| match v {
                Value::String(t) if !t.is_empty() => Some(format!("{k}: {t}")),
                Value::Number(n) => Some(format!("{k}: {n}")),
                Value::Bool(b) => Some(format!("{k}: {b}")),
                Value::Array(a) if !a.is_empty() => Some(format!(
                    "{k}: {}",
                    a.iter().map(|x| x.as_str().map_or_else(|| x.to_string(), str::to_owned)).collect::<Vec<_>>().join(" ")
                )),
                _ => None,
            })
            .collect::<Vec<_>>()
            .join(", "),
        other => other.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_gate_row_reads_as_one_line() {
        assert_eq!(row_words(&json!("T3 has no holder")), "T3 has no holder");
        let line = row_words(&json!({"tool": "T3", "holder": "", "stick_out_in": 1.8, "ok": false}));
        for part in ["tool: T3", "stick_out_in: 1.8", "ok: false"] {
            assert!(line.contains(part), "{line}");
        }
        assert!(!line.contains("holder"), "an empty value is left out: {line}");
        assert_eq!(row_words(&json!({"tools": ["T3", "T7"]})), "tools: T3 T7");
    }
}
