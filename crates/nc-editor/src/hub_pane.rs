//! The Shop Hub side of the editor window: sign in by code, check the post
//! (its setup sheet and gates), release it to the job's cart, post setup changes
//! (each a commit, gates as warnings) and ask for the setup's release review, and
//! the sheet's setup timer. Every Hub call runs on one worker thread; the window
//! only reads answers.

use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

use camcraft_nc_editor::hub::{
    Hub, HubError, answer_ok, cart_ok, cart_request, open_hand_edits, post_id, read_busy, read_request, release_ok, s,
    setup_ok, setup_request,
};
use serde_json::Value;

/// Which door a post went to; its answer is checked for that door.
#[derive(Clone, Copy, PartialEq)]
enum Door {
    Check,
    Cart,
    Setup,
}

enum Ask {
    Claim(String),
    Post(Door, Value),
    Release(String),
    ReleaseGet(String),
    ReadAnswer(String, &'static str, Value),
    Timer { part: String, revision: String, group: String },
    Start { part: String, revision: String, group: String, machine: String, program: String },
    End { part: String, id: String, why: String },
}

enum Got {
    Claimed(Result<Value, HubError>),
    Post(Door, Value, Result<Value, HubError>),
    Release(String, Result<Value, HubError>),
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
    /// The setup checklist: the operation (Mastercam's `--group`, or typed) and
    /// what the programmer is doing.
    pub operation: String,
    intent: String,
    /// A setup post sent but not answered: its bytes' hash and id, so a retry is
    /// the same post.
    pending: Option<(String, String)>,
    release: Option<Value>,
    release_asked: Option<Instant>,
    /// Typed answers and whys, by the read item's id.
    typed: std::collections::HashMap<String, String>,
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
                        Ask::Post(door, body) => {
                            let r = match door {
                                Door::Check => hub.setup_sheet(&body),
                                Door::Cart => hub.cart(&body),
                                Door::Setup => hub.setup_post(&body),
                            };
                            Got::Post(door, body, r)
                        }
                        Ask::Release(job) => {
                            let r = hub.setup_release(&job);
                            Got::Release(job, r)
                        }
                        Ask::ReleaseGet(job) => {
                            let r = hub.release_status(&job);
                            Got::Release(job, r)
                        }
                        Ask::ReadAnswer(job, route, body) => {
                            let r = hub.read_answer(route, &body);
                            Got::Release(job, r)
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
            operation: String::new(),
            intent: String::new(),
            pending: None,
            release: None,
            release_asked: None,
            typed: std::collections::HashMap::new(),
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
                self.release = None;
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
                Got::Release(job, r) => {
                    if let Err(HubError::Refused(409, said)) = &r {
                        // A stale read or a review already running: read it again, at most
                        // once every 5 s, so a Hub that keeps answering 409 cannot loop us.
                        if self.release_asked.is_none_or(|t| t.elapsed() >= Duration::from_secs(5)) {
                            self.note = format!("{said} Reading the release review again.");
                            self.ask(Ask::ReleaseGet(job));
                            self.release_asked = Some(Instant::now());
                        } else {
                            self.note = format!("{said} Ask for the release review again in a moment.");
                        }
                        continue;
                    }
                    if let Some(doc) = self.take(r) {
                        match release_ok(&job, &doc) {
                            Ok(()) => {
                                self.note.clear();
                                self.release = Some(doc);
                            }
                            Err(e) => {
                                self.note = e;
                                self.release = None;
                            }
                        }
                    }
                }
                Got::Post(door, sent, r) => {
                    let answered = r.is_ok();
                    if let Some(doc) = self.take(r) {
                        let checked = match door {
                            Door::Check => answer_ok(&sent, &doc),
                            Door::Cart => cart_ok(&sent, &doc),
                            Door::Setup => setup_ok(&sent, &doc),
                        };
                        if door == Door::Setup && answered && checked.is_ok() {
                            // Answered: the next setup post is a new one.
                            self.pending = None;
                        }
                        if let Err(e) = checked {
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
        // The release's read of the .mcam goes on in the background: ask again about every 5 s.
        if let Some(doc) = self.release.as_ref().filter(|d| read_busy(d)) {
            let job = s(doc, "job").to_owned();
            if !self.busy && self.release_asked.is_none_or(|t| t.elapsed() >= Duration::from_secs(5)) {
                self.ask(Ask::ReleaseGet(job));
                self.release_asked = Some(Instant::now());
            }
            ui.ctx().request_repaint_after(Duration::from_secs(1));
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
            let mut want: Option<Door> = None;
            ui.horizontal(|ui| {
                if ui.add_enabled(!self.busy, egui::Button::new("Check post")).clicked() {
                    want = Some(Door::Check);
                }
                ui.add(egui::TextEdit::singleline(&mut self.job).char_limit(40).desired_width(90.0).hint_text("job"));
                let can = !self.busy && !self.job.trim().is_empty();
                if ui
                    .add_enabled(can, egui::Button::new("Release to job"))
                    .on_hover_text("Runs the same gates; a pass becomes the job's cart list, a hold is kept as not released.")
                    .clicked()
                {
                    want = Some(Door::Cart);
                }
            });
            ui.collapsing("Setup at the machine", |ui| {
                ui.label(
                    egui::RichText::new(
                        "Each setup post is kept as one commit on the job's setup history. The gates are warnings \
                         here; the release review is where they hold.",
                    )
                    .weak(),
                );
                ui.add(egui::TextEdit::singleline(&mut self.operation).char_limit(200).hint_text("operation (group)"));
                self.machine_pick(ui);
                ui.add(
                    egui::TextEdit::singleline(&mut self.intent)
                        .char_limit(180)
                        .hint_text("what you are doing (e.g. lower Z 0.002 after first part)"),
                );
                ui.horizontal(|ui| {
                    let ready = !self.busy
                        && !self.job.trim().is_empty()
                        && !self.operation.trim().is_empty()
                        && !self.machine.is_empty()
                        && !self.intent.trim().is_empty();
                    if ui.add_enabled(ready, egui::Button::new("Setup post")).clicked() {
                        want = Some(Door::Setup);
                    }
                    let can = !self.busy && !self.job.trim().is_empty();
                    if ui.add_enabled(can, egui::Button::new("Release review")).clicked() {
                        let job = self.job.trim().to_owned();
                        self.ask(Ask::Release(job));
                        self.release_asked = Some(Instant::now());
                    }
                });
            });
            if let Some(door) = want {
                let body = post().and_then(|b| match door {
                    Door::Check => Ok(b),
                    Door::Cart => cart_request(&b, &self.job),
                    Door::Setup => {
                        // A retry of an unanswered post keeps its id only for the same
                        // bytes and the same checklist; any change is a new post.
                        let sha = format!(
                            "{}\u{1f}{}\u{1f}{}\u{1f}{}\u{1f}{}",
                            s(&b, "sha256"),
                            self.job.trim(),
                            self.operation.trim(),
                            self.machine,
                            self.intent.trim()
                        );
                        let id = match &self.pending {
                            Some((h, id)) if *h == sha => id.clone(),
                            _ => post_id(sha.as_bytes()),
                        };
                        self.pending = Some((sha, id.clone()));
                        setup_request(&b, &self.job, &self.operation, &self.machine, &self.intent, &id)
                    }
                });
                match body {
                    Ok(body) => self.ask(Ask::Post(door, body)),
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
        if let Some(doc) = self.release.clone() {
            ui.separator();
            release_ui(ui, &doc);
            if let Some(r) = doc.get("read").filter(|r| r.is_object()) {
                ui.separator();
                self.read_ui(ui, &doc, r);
            }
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

    /// The release's read of the .mcam (contract 13.4): hand edits, questions, notes.
    fn read_ui(&mut self, ui: &mut egui::Ui, doc: &Value, read: &Value) {
        let mut send: Option<(String, String, bool)> = None;
        ui.strong(match s(read, "state") {
            "waiting" => "Release read: waiting",
            "reading" => "Release read: reading the .mcam",
            "asking" => "Release read: Journeyman is writing questions",
            "ready" => "Release read: done",
            _ => "Release read: failed (the release waits)",
        });
        ui.label(s(read, "said"));
        if let Some(m) = read.get("mcam").filter(|m| m.is_object()) {
            let sha = s(m, "sha256");
            ui.label(format!("{} · saved {} · {}", s(m, "name"), s(m, "saved_utc"), sha.get(..12).unwrap_or(sha)));
            if m.get("unsaved_in_mastercam").and_then(Value::as_bool) == Some(true) {
                ui.label("Mastercam has unsaved changes: the read is of the saved file.");
            }
        }
        let unsaved: Vec<&str> =
            read.get("unsaved_operations").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str).collect();
        if !unsaved.is_empty() {
            ui.label(format!("Not saved in Mastercam: {}. Save, and the release reads the saved file.", unsaved.join(", ")));
        }
        match read.get("matches").and_then(Value::as_bool) {
            Some(true) => {
                ui.label("The released NC is this .mcam's post.");
            }
            Some(false) => {
                ui.label("The released NC differs from this .mcam's post (hand edits below).");
            }
            None => {}
        }
        let open = open_hand_edits(doc).len();
        for e in read.get("hand_edits").and_then(Value::as_array).into_iter().flatten() {
            let id = s(e, "id").to_owned();
            ui.group(|ui| {
                let state = match s(e, "state") {
                    "open" => "open: holds the release",
                    "kept" => "kept as a recorded hand edit",
                    "back_in_mastercam" => "put back in Mastercam",
                    other => other,
                };
                ui.label(format!("Hand edit in {} · {state}", s(e, "operation")));
                if !s(e, "why").is_empty() {
                    ui.label(egui::RichText::new(format!("Why kept: {}", s(e, "why"))).weak());
                }
                for l in e.get("lines").and_then(Value::as_array).into_iter().flatten() {
                    let n = l.get("line").and_then(Value::as_u64).unwrap_or(0);
                    ui.monospace(format!("{n:>5} released: {}", s(l, "released")));
                    ui.monospace(format!("{:>5} from mcam: {}", "", s(l, "from_mcam")));
                }
                if let Some(more) = e.get("more").and_then(Value::as_u64).filter(|m| *m > 0) {
                    ui.label(format!("… and {more} more differing lines"));
                }
                if s(e, "state") == "open" {
                    ui.label(
                        egui::RichText::new("Put it back in Mastercam, save, post and ask again, or keep it:").weak(),
                    );
                    let why = self.typed.entry(format!("h:{id}")).or_default();
                    ui.add(egui::TextEdit::singleline(why).char_limit(300).hint_text("why it is kept"));
                    if ui.add_enabled(!self.busy, egui::Button::new("Keep as hand edit")).clicked() {
                        send = Some(("hand-edit".to_owned(), id.clone(), false));
                    }
                }
            });
        }
        if open > 0 {
            ui.label(format!("{open} open hand edit(s) hold the release."));
        }
        for q in read.get("questions").and_then(Value::as_array).into_iter().flatten() {
            let id = s(q, "id").to_owned();
            ui.group(|ui| {
                let at = match (s(q, "operation"), q.get("line").and_then(Value::as_u64)) {
                    ("", None) => String::new(),
                    (op, Some(n)) => format!(" ({op} line {n})"),
                    (op, None) => format!(" ({op})"),
                };
                ui.label(format!("Journeyman asks{at}: {}", s(q, "text")));
                if !s(q, "answer").is_empty() {
                    ui.label(egui::RichText::new(format!("You answered: {}", s(q, "answer"))).weak());
                } else {
                    let a = self.typed.entry(format!("q:{id}")).or_default();
                    ui.add(egui::TextEdit::multiline(a).char_limit(1000).desired_rows(2).hint_text("your answer (never needed to release)"));
                    if ui.add_enabled(!self.busy, egui::Button::new("Answer")).clicked() {
                        send = Some(("answer".to_owned(), id.clone(), false));
                    }
                }
            });
        }
        for n in read.get("notes").and_then(Value::as_array).into_iter().flatten() {
            let id = s(n, "id").to_owned();
            ui.group(|ui| {
                ui.label(format!("Suggested note for {}: {}", s(n, "operation"), s(n, "text")));
                match s(n, "state") {
                    "accepted" => {
                        ui.label(egui::RichText::new("Accepted: it is in the operation's comment in Mastercam, unsaved. Save, post and ask again.").weak());
                    }
                    "declined" => {
                        ui.label(egui::RichText::new("Declined").weak());
                    }
                    _ => {
                        let why = self.typed.entry(format!("n:{id}")).or_default();
                        ui.add(egui::TextEdit::singleline(why).char_limit(300).hint_text("why (optional)"));
                        ui.horizontal(|ui| {
                            if ui.add_enabled(!self.busy, egui::Button::new("Accept into Mastercam")).clicked() {
                                send = Some(("note".to_owned(), id.clone(), true));
                            }
                            if ui.add_enabled(!self.busy, egui::Button::new("Decline")).clicked() {
                                send = Some(("note".to_owned(), id.clone(), false));
                            }
                        });
                    }
                }
            });
        }
        if let Some((kind, item, accept)) = send {
            let prefix = match kind.as_str() {
                "hand-edit" => "h",
                "answer" => "q",
                _ => "n",
            };
            let key = format!("{prefix}:{item}");
            let text = self.typed.get(&key).cloned().unwrap_or_default();
            match read_request(doc, &kind, &item, &text, accept) {
                Ok((route, body)) => {
                    // The typed text stays until the answered item leaves the list.
                    self.ask(Ask::ReadAnswer(s(doc, "job").to_owned(), route, body));
                }
                Err(e) => self.note = e,
            }
        }
    }

    /// The machine, from the Hub's machines (the timer block's list).
    fn machine_pick(&mut self, ui: &mut egui::Ui) {
        let machines: Vec<(String, String)> = self
            .timer
            .as_ref()
            .and_then(|t| t.get("machines"))
            .and_then(Value::as_array)
            .map(|m| m.iter().map(|m| (s(m, "id").to_owned(), s(m, "label").to_owned())).collect())
            .unwrap_or_default();
        if machines.is_empty() {
            ui.label(egui::RichText::new("Check post first: the machines come from Shop Hub.").weak());
            return;
        }
        let shown = machines.iter().find(|(id, _)| *id == self.machine).map(|(_, l)| l.clone()).unwrap_or_default();
        egui::ComboBox::from_id_salt("setup_machine").selected_text(shown).show_ui(ui, |ui| {
            for (id, label) in &machines {
                ui.selectable_value(&mut self.machine, id.clone(), label);
            }
        });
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

fn release_ui(ui: &mut egui::Ui, doc: &Value) {
    let released = doc.get("released").and_then(Value::as_bool) == Some(true);
    ui.strong(if released { "Setup released" } else { "Setup release: held" });
    ui.label(s(doc, "said"));
    for r in doc.get("reasons").and_then(Value::as_array).into_iter().flatten() {
        ui.label(format!("· {}", r.as_str().unwrap_or_default()));
    }
    for op in doc.get("operations").and_then(Value::as_array).into_iter().flatten() {
        let proven = op.get("proven").and_then(Value::as_bool) == Some(true);
        // Only an operation's newest post must be proven; an older one was replaced.
        let newest = op.get("newest").and_then(Value::as_bool) != Some(false);
        let mark = match (newest, proven) {
            (false, _) => "replaced by a newer post",
            (true, true) => "proven by running",
            (true, false) => "not proven by running",
        };
        let nc = s(op, "nc_sha256");
        ui.label(format!("{} · NC {} · {mark}", s(op, "operation"), nc.get(..12).unwrap_or(nc)));
        if !s(op, "said").is_empty() {
            ui.label(egui::RichText::new(s(op, "said")).weak().small());
        }
    }
}

fn setup_post_ui(ui: &mut egui::Ui, setup: &Value) {
    let kept = setup.get("kept").and_then(Value::as_bool) == Some(true);
    ui.strong(if kept { "Setup post kept (not released)" } else { "Setup post not kept" });
    ui.label(s(setup, "said"));
    let warnings: Vec<&str> =
        setup.get("warnings").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str).collect();
    if !warnings.is_empty() {
        ui.label(format!("Warnings (not holds on a setup post): {}", warnings.join(", ")));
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
    let setup = doc.get("setup").filter(|c| c.is_object());
    if let Some(setup) = setup {
        setup_post_ui(ui, setup);
        ui.separator();
    }
    let verdict = s(doc, "verdict");
    ui.strong(match (setup.is_some(), verdict) {
        // On a setup post the gates are warnings: never a hold heading.
        (true, "no_sheet") => "No setup sheet",
        (true, _) => "Sheet gates (warnings only on a setup post)",
        (false, "pass") => "Setup sheet: pass",
        (false, "hold") => "Setup sheet: hold",
        (false, "no_sheet") => "No setup sheet",
        (false, other) => other,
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
            let state = match (setup.is_some(), s(g, "state")) {
                (true, "pass") => "pass".to_owned(),
                (true, other) => format!("warning ({other})"),
                (false, other) => other.to_owned(),
            };
            ui.label(format!("{} — {state}", s(g, "name")));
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
