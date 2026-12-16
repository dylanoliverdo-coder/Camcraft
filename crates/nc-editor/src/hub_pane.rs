//! The Shop Hub side of the editor window: sign in by code, check the post
//! (its setup sheet and gates), and the sheet's setup timer. Every Hub call runs
//! on one worker thread; the window only reads answers.

use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

use camcraft_nc_editor::hub::{Hub, HubError, s};
use serde_json::Value;

enum Ask {
    Claim(String),
    Sheet(Value),
    Timer { part: String, revision: String, group: String },
    Start { part: String, revision: String, group: String, machine: String, program: String },
    End { part: String, id: String, why: String },
}

enum Got {
    Claimed(Result<Value, HubError>),
    Sheet(Result<Value, HubError>),
    Timer(Result<Value, HubError>),
}

/// The timer's key, exactly as the sheet answer names it.
#[derive(Clone, Default)]
struct TimerRef {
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
                        Ask::Sheet(body) => Got::Sheet(hub.setup_sheet(&body)),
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
        })
    }

    fn ask(&mut self, a: Ask) {
        self.busy = self.tx.send(a).is_ok();
    }

    fn take(&mut self, r: Result<Value, HubError>) -> Option<Value> {
        match r {
            Ok(v) => Some(v),
            Err(HubError::SignIn) => {
                self.signed_in = false;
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
                    if self.take(r).is_some() {
                        self.signed_in = true;
                        self.typed_code.clear();
                        self.note = "Signed in.".to_owned();
                    }
                }
                Got::Sheet(r) => {
                    if let Some(doc) = self.take(r) {
                        self.note.clear();
                        self.timer_ref = doc.get("timer").filter(|t| t.is_object()).map(|t| TimerRef {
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
        } else if ui.add_enabled(!self.busy, egui::Button::new("Check post")).clicked() {
            match post() {
                Ok(body) => self.ask(Ask::Sheet(body)),
                Err(e) => self.note = e,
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
        if let Some(b) = t.get("baseline")
            && !s(b, "said").is_empty()
        {
            ui.label(egui::RichText::new(s(b, "said")).weak());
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
                ui.add(egui::TextEdit::singleline(&mut self.why).desired_width(160.0).hint_text("why end by hand"));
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

fn sheet_ui(ui: &mut egui::Ui, doc: &Value, origin: &str) {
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
                if url.starts_with('/') {
                    ui.hyperlink_to(label, format!("{origin}{url}"));
                } else if url.starts_with("https://") || url.starts_with("http://") {
                    ui.hyperlink_to(label, url);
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
        }
    });
}
