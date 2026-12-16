//! The editor's Hub connection: plain HTTP + JSON with the person's bearer.
//!
//! A desktop program signs in by a six-digit code: the person, signed in to the
//! Hub in a browser, asks it for a code; the editor claims the code once and gets
//! a session token for that person, kept in memory only. A 401 means the session
//! ended: ask for a new code. The routes and their answers are the Hub's own
//! contract; this file only carries them.

use std::time::Duration;

use base64::Engine;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

/// Claiming a code.
pub const CLAIM: &str = "/api/time/session/claim";
/// The posted program's setup sheet and its gates.
pub const SETUP_SHEET: &str = "/api/nc/setup-sheet";
/// Releasing a post to its job's cart (the sheet's gates, then one record on the cart).
pub const CART: &str = "/api/nc/cart";
/// A setup post: one commit on the job's setup branch, gates as warnings only.
pub const SETUP_POST: &str = "/api/nc/setup/post";
/// The setup's release review (the squash happens on the Hub, never here).
pub const SETUP_RELEASE: &str = "/api/nc/setup/release";
/// The release read's answers (contract section 13.3).
pub const HAND_EDIT: &str = "/api/nc/setup/hand-edit";
pub const ANSWER: &str = "/api/nc/setup/answer";
pub const NOTE: &str = "/api/nc/setup/note";
/// The setup timer of a part's sheet.
pub const TIMER: &str = "/api/part/setup-timer";
/// Ending a timer by hand.
pub const TIMER_END: &str = "/api/part/setup-timer/end";

/// Why a Hub call gave no answer to show.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HubError {
    /// No session, or it ended: ask the Hub for a new code.
    SignIn,
    /// The Hub could not be reached, or answered with something that is not JSON.
    Unreachable(String),
    /// The Hub answered with an error code: the code and its words.
    Refused(u16, String),
}

impl std::fmt::Display for HubError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            HubError::SignIn => write!(f, "sign in: get a six-digit code from Shop Hub in your browser"),
            HubError::Unreachable(m) => write!(f, "Shop Hub not reached: {m}"),
            HubError::Refused(code, m) => write!(f, "Shop Hub said {code}: {m}"),
        }
    }
}

/// The setup sheet exchange's own limit (contract section 7).
pub const SHEET_SECONDS: u64 = 30;
/// Every other call's limit.
pub const CALL_SECONDS: u64 = 20;

/// Only a bare origin: scheme, host and port, no user, path or query. Plain
/// http only to this PC (the lab's loopback Hub); any other host is https, since
/// the bearer and the posted program travel in every call.
pub fn origin(url: &str) -> Option<String> {
    let url = url.trim_start_matches('\u{feff}').trim().trim_end_matches('/');
    let (rest, plain) = match url.strip_prefix("https://") {
        Some(r) => (r, false),
        None => (url.strip_prefix("http://")?, true),
    };
    let host = rest.split(':').next().unwrap_or("");
    if plain && !matches!(host, "127.0.0.1" | "localhost") {
        return None;
    }
    let ok = !rest.is_empty()
        && rest.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-' || c == ':')
        && rest.split(':').count() <= 2
        && rest.split(':').nth(1).is_none_or(|p| !p.is_empty() && p.len() <= 5 && p.bytes().all(|b| b.is_ascii_digit()));
    ok.then(|| url.to_owned())
}

/// A six-digit code as the person typed it (spaces and dashes dropped).
pub fn code(typed: &str) -> Option<String> {
    let d: String = typed.chars().filter(|c| !c.is_whitespace() && *c != '-').collect();
    (d.len() == 6 && d.bytes().all(|b| b.is_ascii_digit())).then_some(d)
}

/// A context value as the Python editor takes it: trimmed, 1-200 characters, no
/// control characters; `mcam` is a full path to a `.mcam` with no `..` or wildcards.
pub fn context_ok(key: &str, v: &str) -> bool {
    let shape = !v.is_empty() && v == v.trim() && v.chars().count() <= 200 && !v.chars().any(char::is_control);
    if key != "mcam" {
        return shape;
    }
    let p = std::path::Path::new(v);
    shape
        && p.is_absolute()
        && p.extension().is_some_and(|e| e.eq_ignore_ascii_case("mcam"))
        && !p.components().any(|c| matches!(c, std::path::Component::ParentDir))
        && !v.chars().any(|c| "*?\"<>|".contains(c))
}

/// The setup-sheet request body for a posted program, as the contract names it.
/// A context value of the wrong shape is refused, not sent.
pub fn sheet_request(
    name: &str,
    bytes: &[u8],
    job: Option<&str>,
    mcam: Option<&str>,
    group: Option<&str>,
) -> Result<Value, String> {
    if name.is_empty() || name.len() > 200 || name.chars().any(|c| c.is_control() || "\\/:".contains(c)) {
        return Err("Check the posted file's name.".to_owned());
    }
    let mut body = json!({
        "name": name,
        "nc": base64::engine::general_purpose::STANDARD.encode(bytes),
        "sha256": hex(&Sha256::digest(bytes)),
    });
    for (k, v) in [("job", job), ("mcam", mcam), ("group", group)] {
        let Some(v) = v.filter(|v| !v.trim().is_empty()) else { continue };
        if !context_ok(k, v) {
            return Err("Invalid post context. Reopen this job in Mastercam.".to_owned());
        }
        body[k] = json!(v);
    }
    Ok(body)
}

/// A job as the cart door takes it: letters, digits and the usual job marks, at most 40.
pub fn job_ok(job: &str) -> bool {
    !job.is_empty() && job.len() <= 40 && job.chars().all(|c| c.is_ascii_alphanumeric() || "-_./#".contains(c))
}

/// The cart request: the sheet request for that job.
pub fn cart_request(sheet: &Value, job: &str) -> Result<Value, String> {
    let job = job.trim();
    if !job_ok(job) {
        return Err("Say the job this program is posted for.".to_owned());
    }
    let mut body = sheet.clone();
    body["job"] = json!(job);
    Ok(body)
}

/// A cart answer is a sheet answer for these bytes that carries its `cart`
/// block for the job sent, with `kept` and `released` said outright.
pub fn cart_ok(sent: &Value, doc: &Value) -> Result<(), String> {
    answer_ok(sent, doc)?;
    let cart = doc.get("cart").filter(|c| c.is_object());
    let flags = cart.and_then(|c| Some((c.get("kept")?.as_bool()?, c.get("released")?.as_bool()?)));
    match (cart, flags) {
        (Some(c), Some((kept, released))) if s(c, "job") == s(sent, "job") && (kept || !released) => Ok(()),
        _ => Err("Shop Hub did not say what it kept on the job's cart. Nothing is known released; release again.".to_owned()),
    }
}

/// A checklist value: trimmed, 1-`max` characters, no control characters.
fn checklist_ok(v: &str, max: usize) -> bool {
    !v.is_empty() && v == v.trim() && v.chars().count() <= max && !v.chars().any(char::is_control)
}

/// A fresh post id: 32 lower-case hex digits, from the post's bytes, the clock,
/// the process and a counter (an identifier for retries, not a secret).
pub fn post_id(bytes: &[u8]) -> String {
    use std::sync::atomic::{AtomicU64, Ordering};
    static N: AtomicU64 = AtomicU64::new(0);
    let mut h = Sha256::new();
    h.update(bytes);
    let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    h.update(t.to_le_bytes());
    h.update(std::process::id().to_le_bytes());
    h.update(N.fetch_add(1, Ordering::Relaxed).to_le_bytes());
    hex(&h.finalize()[..16])
}

/// The setup post request: the sheet request plus the four-field checklist
/// (job, operation, machine, what you are doing) and the post's id.
pub fn setup_request(
    sheet: &Value,
    job: &str,
    operation: &str,
    machine: &str,
    intent: &str,
    id: &str,
) -> Result<Value, String> {
    let mut body = cart_request(sheet, job)?;
    let (operation, intent) = (operation.trim(), intent.trim());
    if !checklist_ok(operation, 200) {
        return Err("Say the operation you are setting up.".to_owned());
    }
    if machine.is_empty() {
        return Err("Choose the machine (Check post loads the Hub's machines).".to_owned());
    }
    if !checklist_ok(intent, 180) {
        return Err("Say what you are doing, in up to 180 characters.".to_owned());
    }
    if id.len() != 32 || !id.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)) {
        return Err("The post id is not 32 hex digits.".to_owned());
    }
    body["operation"] = json!(operation);
    body["machine"] = json!(machine);
    body["intent"] = json!(intent);
    body["post_id"] = json!(id);
    Ok(body)
}

/// A setup post answer is a sheet answer for these bytes with its `setup`
/// block; a kept post names its commit.
pub fn setup_ok(sent: &Value, doc: &Value) -> Result<(), String> {
    answer_ok(sent, doc)?;
    let setup = doc.get("setup").filter(|c| c.is_object());
    match setup.and_then(|c| c.get("kept")?.as_bool().map(|k| (c, k))) {
        Some((c, true)) if !s(c, "commit").is_empty() => Ok(()),
        Some((_, false)) => Ok(()),
        _ => Err("Shop Hub did not say whether it kept this setup post. Post it again (the same post is kept once).".to_owned()),
    }
}

/// The read's states (contract 13.2).
const READ_STATES: [&str; 5] = ["waiting", "reading", "asking", "ready", "failed"];

/// A release review answer: its schema, for the job asked. A release is never
/// shown as released without a finished read of the .mcam and no open hand edit.
pub fn release_ok(job: &str, doc: &Value) -> Result<(), String> {
    if s(doc, "schema") != "nc-setup-release/1" || s(doc, "job") != job {
        return Err("Shop Hub's release review answered for something else. Ask again.".to_owned());
    }
    let Some(released) = doc.get("released").and_then(Value::as_bool) else {
        return Err("Shop Hub did not say whether the setup is released. Ask again.".to_owned());
    };
    let read = doc.get("read").filter(|r| r.is_object());
    if let Some(r) = read
        && !READ_STATES.contains(&s(r, "state"))
    {
        return Err("Shop Hub's read of the .mcam is in a state the editor does not know. Ask again.".to_owned());
    }
    if released {
        let ready = read.is_some_and(|r| s(r, "state") == "ready");
        if !ready || !open_hand_edits(doc).is_empty() {
            return Err("Shop Hub said released without a finished read of the .mcam. Nothing is known released; ask again.".to_owned());
        }
    }
    Ok(())
}

/// The hand edits still open (each holds the release).
pub fn open_hand_edits(doc: &Value) -> Vec<&Value> {
    doc.get("read")
        .and_then(|r| r.get("hand_edits"))
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter(|e| s(e, "state") == "open")
        .collect()
}

/// The read is still going: ask again about every 5 s.
pub fn read_busy(doc: &Value) -> bool {
    doc.get("read").is_some_and(|r| matches!(s(r, "state"), "waiting" | "reading" | "asking"))
}

/// A programmer's answer to the read (13.3): `kind` is hand-edit, answer or note.
pub fn read_request(doc: &Value, kind: &str, item: &str, text: &str, accept: bool) -> Result<(&'static str, Value), String> {
    let job = s(doc, "job");
    let read = doc.get("read").map(|r| s(r, "id")).unwrap_or_default();
    if job.is_empty() || read.is_empty() || item.is_empty() {
        return Err("Ask for the release review again first.".to_owned());
    }
    let text = text.trim();
    let free = |max: usize| text.chars().count() <= max && !text.chars().any(|c| c.is_control() && c != '\n');
    match kind {
        "hand-edit" if !text.is_empty() && free(300) => Ok((
            HAND_EDIT,
            json!({"job": job, "read": read, "hand_edit": item, "keep": true, "why": text}),
        )),
        "hand-edit" => Err("Say why the hand edit is kept, in up to 300 characters.".to_owned()),
        "answer" if !text.is_empty() && free(1000) => {
            Ok((ANSWER, json!({"job": job, "read": read, "question": item, "answer": text})))
        }
        "answer" => Err("Type the answer, in up to 1000 characters.".to_owned()),
        "note" if free(300) => {
            let mut b = json!({"job": job, "read": read, "note": item, "accept": accept});
            if !text.is_empty() {
                b["why"] = json!(text);
            }
            Ok((NOTE, b))
        }
        "note" => Err("Keep the why under 300 characters.".to_owned()),
        _ => Err("Unknown answer.".to_owned()),
    }
}

/// The setup-sheet answer is for the bytes sent: its schema, and its `nc.sha256`
/// equal to the request's.
pub fn answer_ok(sent: &Value, doc: &Value) -> Result<(), String> {
    if s(doc, "schema") != "nc-setup-sheet/1" {
        return Err("Shop Hub answered in a form this editor does not read. Update the editor or the Hub.".to_owned());
    }
    let echoed = doc.get("nc").map(|n| s(n, "sha256")).unwrap_or("");
    if echoed != s(sent, "sha256") {
        return Err("Shop Hub answered for other bytes than this post. Check the post again.".to_owned());
    }
    Ok(())
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Percent-encode a query value.
fn q(v: &str) -> String {
    v.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

/// One Hub, one person's session.
pub struct Hub {
    pub origin: String,
    token: Option<String>,
    client: reqwest::blocking::Client,
}

impl Hub {
    /// A Hub at `origin`; `ca_pem` is the shop's own certificate authority when
    /// the Hub's certificate is not a public one.
    pub fn new(origin: String, ca_pem: Option<&[u8]>) -> Result<Hub, HubError> {
        let mut b = reqwest::blocking::Client::builder()
            .timeout(Duration::from_secs(CALL_SECONDS))
            .redirect(reqwest::redirect::Policy::none())
            .no_proxy();
        if let Some(pem) = ca_pem {
            let ca = reqwest::Certificate::from_pem(pem).map_err(|e| HubError::Unreachable(e.to_string()))?;
            b = b.add_root_certificate(ca);
        }
        let client = b.build().map_err(|e| HubError::Unreachable(e.to_string()))?;
        Ok(Hub { origin, token: None, client })
    }

    pub fn signed_in(&self) -> bool {
        self.token.is_some()
    }

    /// Claim a six-digit code for the person's session token.
    pub fn claim(&mut self, typed: &str) -> Result<Value, HubError> {
        let Some(c) = code(typed) else {
            return Err(HubError::Unreachable("type the six digits Shop Hub shows".to_owned()));
        };
        let doc = self.send(self.client.post(format!("{}{CLAIM}", self.origin)).json(&json!({"code": c})), false)?;
        let token = doc.get("token").and_then(Value::as_str).filter(|t| !t.is_empty());
        let Some(token) = token else {
            return Err(HubError::Refused(200, "no session in the answer".to_owned()));
        };
        self.token = Some(token.to_owned());
        Ok(doc)
    }

    /// The setup sheet and gates of a posted program.
    pub fn setup_sheet(&mut self, body: &Value) -> Result<Value, HubError> {
        let req = self.client.post(format!("{}{SETUP_SHEET}", self.origin)).json(body);
        self.send(req.timeout(Duration::from_secs(SHEET_SECONDS)), true)
    }

    /// Release the post to its job's cart: the sheet answer plus its `cart` block.
    pub fn cart(&mut self, body: &Value) -> Result<Value, HubError> {
        let req = self.client.post(format!("{}{CART}", self.origin)).json(body);
        self.send(req.timeout(Duration::from_secs(SHEET_SECONDS)), true)
    }

    /// Keep a setup post (one commit on the job's setup branch).
    pub fn setup_post(&mut self, body: &Value) -> Result<Value, HubError> {
        let req = self.client.post(format!("{}{SETUP_POST}", self.origin)).json(body);
        self.send(req.timeout(Duration::from_secs(SHEET_SECONDS)), true)
    }

    /// Ask for the job's setup release review.
    pub fn setup_release(&mut self, job: &str) -> Result<Value, HubError> {
        let req = self.client.post(format!("{}{SETUP_RELEASE}", self.origin)).json(&json!({"job": job}));
        self.send(req.timeout(Duration::from_secs(SHEET_SECONDS * 2)), true)
    }

    /// The release review as it now stands (the read goes on in the background).
    pub fn release_status(&mut self, job: &str) -> Result<Value, HubError> {
        let url = format!("{}{SETUP_RELEASE}?job={}", self.origin, q(job));
        self.send(self.client.get(url).timeout(Duration::from_secs(CALL_SECONDS)), true)
    }

    /// One of the programmer's answers to the read (13.3).
    pub fn read_answer(&mut self, route: &str, body: &Value) -> Result<Value, HubError> {
        let req = self.client.post(format!("{}{route}", self.origin)).json(body);
        self.send(req.timeout(Duration::from_secs(CALL_SECONDS)), true)
    }

    /// The timer block of a part's sheet.
    pub fn timer(&mut self, part: &str, revision: &str, group: &str) -> Result<Value, HubError> {
        let url =
            format!("{}{TIMER}?part={}&revision={}&group={}", self.origin, q(part), q(revision), q(group));
        self.send(self.client.get(url), true)
    }

    /// Start the setup timer on a machine for a program.
    pub fn start(&mut self, part: &str, revision: &str, group: &str, machine: &str, program: &str) -> Result<Value, HubError> {
        let body = json!({"part": part, "revision": revision, "group": group, "machine": machine, "program": program});
        self.send(self.client.post(format!("{}{TIMER}", self.origin)).json(&body), true)
    }

    /// End a running timer by hand, with why.
    pub fn end(&mut self, part: &str, id: &str, why: &str) -> Result<Value, HubError> {
        let body = json!({"part": part, "id": id, "why": why});
        self.send(self.client.post(format!("{}{TIMER_END}", self.origin)).json(&body), true)
    }

    fn send(&mut self, req: reqwest::blocking::RequestBuilder, bearer: bool) -> Result<Value, HubError> {
        let req = if bearer {
            let Some(t) = &self.token else { return Err(HubError::SignIn) };
            req.bearer_auth(t)
        } else {
            req
        };
        let resp = req.send().map_err(|e| HubError::Unreachable(e.to_string()))?;
        let status = resp.status().as_u16();
        if status == 401 {
            self.token = None;
            return Err(HubError::SignIn);
        }
        let text = resp.text().map_err(|e| HubError::Unreachable(e.to_string()))?;
        let doc: Option<Value> = serde_json::from_str(&text).ok();
        if !(200..300).contains(&status) {
            let said = doc
                .as_ref()
                .and_then(|d| ["said", "reason", "why", "error", "detail"].iter().find_map(|k| d.get(*k)))
                .and_then(Value::as_str)
                .map(str::to_owned)
                .unwrap_or_else(|| text.chars().take(200).collect());
            return Err(HubError::Refused(status, said));
        }
        doc.ok_or_else(|| HubError::Unreachable("the answer is not JSON".to_owned()))
    }
}

/// A string field, empty when missing.
pub fn s<'a>(v: &'a Value, key: &str) -> &'a str {
    v.get(key).and_then(Value::as_str).unwrap_or("")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_bare_origin_is_taken() {
        assert_eq!(origin("http://127.0.0.1:8095/").as_deref(), Some("http://127.0.0.1:8095"));
        assert_eq!(origin("https://hub.example").as_deref(), Some("https://hub.example"));
        assert_eq!(origin("\u{feff}http://localhost:8095\r\n").as_deref(), Some("http://localhost:8095"));
        for bad in [
            "ftp://x",
            "https://u:p@x",
            "https://x/path",
            "https://x:",
            "https://x:123456",
            "https://x?y",
            "http://hub.lan:8095",
            "",
        ] {
            assert_eq!(origin(bad), None, "{bad}");
        }
    }

    #[test]
    fn a_code_is_six_digits_as_typed() {
        assert_eq!(code(" 123 456 ").as_deref(), Some("123456"));
        assert_eq!(code("123-456").as_deref(), Some("123456"));
        assert_eq!(code("12345"), None);
        assert_eq!(code("12345a"), None);
    }

    #[test]
    fn the_sheet_request_carries_the_bytes_and_their_hash() {
        let b = sheet_request("O1001.nc", b"G21\nM30\n", Some("J-TEST-1"), None, Some(" ")).unwrap();
        assert_eq!(s(&b, "name"), "O1001.nc");
        assert_eq!(s(&b, "nc"), "RzIxCk0zMAo=");
        assert_eq!(s(&b, "sha256").len(), 64);
        assert_eq!(s(&b, "job"), "J-TEST-1");
        assert!(b.get("mcam").is_none() && b.get("group").is_none(), "{b}");
    }

    #[test]
    fn a_context_of_the_wrong_shape_is_not_sent() {
        let nc = b"G21\nM30\n";
        assert!(sheet_request("a.nc", nc, Some("J\n1"), None, None).is_err());
        assert!(sheet_request("a.nc", nc, None, Some("part.mcam"), None).is_err(), "relative");
        assert!(sheet_request("a.nc", nc, None, Some("C:\\P\\..\\a.mcam"), None).is_err());
        assert!(sheet_request("a.nc", nc, None, Some("C:\\P\\a.nc"), None).is_err());
        assert!(sheet_request("a/b.nc", nc, None, None, None).is_err());
        let long = "x".repeat(201);
        assert!(sheet_request("a.nc", nc, None, None, Some(&long)).is_err());
        if cfg!(windows) {
            assert!(sheet_request("a.nc", nc, None, Some("C:\\P\\a.mcam"), Some("OP1")).is_ok());
        }
    }

    #[test]
    fn an_answer_for_other_bytes_is_refused() {
        let sent = sheet_request("a.nc", b"G21\nM30\n", None, None, None).unwrap();
        let mine = json!({"schema": "nc-setup-sheet/1", "verdict": "hold", "nc": {"sha256": s(&sent, "sha256")}});
        assert!(answer_ok(&sent, &mine).is_ok());
        let other = json!({"schema": "nc-setup-sheet/1", "verdict": "pass", "nc": {"sha256": "00"}});
        assert!(answer_ok(&sent, &other).is_err());
        let none = json!({"schema": "nc-setup-sheet/1", "verdict": "no_sheet", "nc": {"sha256": "00"}});
        assert!(answer_ok(&sent, &none).is_err(), "no_sheet echoes the bytes too");
        assert!(answer_ok(&sent, &json!({"verdict": "pass"})).is_err(), "no schema");
    }

    #[test]
    fn the_cart_request_is_the_sheet_request_for_a_job() {
        let sheet = sheet_request("a.nc", b"G21\nM30\n", None, None, None).unwrap();
        let cart = cart_request(&sheet, " J-TEST-1 ").unwrap();
        assert_eq!(s(&cart, "job"), "J-TEST-1");
        assert_eq!(s(&cart, "sha256"), s(&sheet, "sha256"));
        for bad in ["", "J 1", "J;1", &"x".repeat(41)] {
            assert!(cart_request(&sheet, bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn a_cart_answer_must_say_what_it_kept() {
        let sheet = sheet_request("a.nc", b"G21\nM30\n", None, None, None).unwrap();
        let sent = cart_request(&sheet, "J-TEST-1").unwrap();
        let mut doc = json!({"schema": "nc-setup-sheet/1", "verdict": "hold", "nc": {"sha256": s(&sent, "sha256")}});
        assert!(cart_ok(&sent, &doc).is_err(), "no cart block");
        doc["cart"] = json!({"kept": true, "released": false, "job": "J-TEST-1"});
        assert!(cart_ok(&sent, &doc).is_ok());
        doc["cart"] = json!({"kept": false, "released": true, "job": "J-TEST-1"});
        assert!(cart_ok(&sent, &doc).is_err(), "released but not kept");
        doc["cart"] = json!({"kept": true, "released": true, "job": "J-OTHER"});
        assert!(cart_ok(&sent, &doc).is_err(), "another job");
    }

    #[test]
    fn a_setup_post_carries_the_whole_checklist() {
        let sheet = sheet_request("a.nc", b"G21\nM30\n", None, None, None).unwrap();
        let id = post_id(b"G21\nM30\n");
        assert_eq!(id.len(), 32);
        assert_ne!(id, post_id(b"G21\nM30\n"), "each post gets its own id");
        let b = setup_request(&sheet, "J-TEST-1", " OP1 ", "umc-500", "Lower Z by 0.002 after first part", &id).unwrap();
        for (k, v) in [("job", "J-TEST-1"), ("operation", "OP1"), ("machine", "umc-500"), ("post_id", id.as_str())] {
            assert_eq!(s(&b, k), v);
        }
        assert!(setup_request(&sheet, "J-TEST-1", "", "m", "x", &id).is_err(), "no operation");
        assert!(setup_request(&sheet, "J-TEST-1", "OP1", "", "x", &id).is_err(), "no machine");
        assert!(setup_request(&sheet, "J-TEST-1", "OP1", "m", "", &id).is_err(), "no intent");
        assert!(setup_request(&sheet, "J-TEST-1", "OP1", "m", &"x".repeat(181), &id).is_err());
        assert!(setup_request(&sheet, "J-TEST-1", "OP1", "m", "x", "XYZ").is_err());
        assert!(setup_request(&sheet, "", "OP1", "m", "x", &id).is_err(), "no job");
    }

    #[test]
    fn setup_and_release_answers_are_checked() {
        let sheet = sheet_request("a.nc", b"G21\nM30\n", None, None, None).unwrap();
        let base = json!({"schema": "nc-setup-sheet/1", "verdict": "hold", "nc": {"sha256": s(&sheet, "sha256")}});
        let mut kept = base.clone();
        kept["setup"] = json!({"kept": true, "commit": "abc", "posts": 3});
        assert!(setup_ok(&sheet, &kept).is_ok());
        kept["setup"] = json!({"kept": true});
        assert!(setup_ok(&sheet, &kept).is_err(), "kept with no commit");
        assert!(setup_ok(&sheet, &base).is_err(), "no setup block");
        let r = json!({"schema": "nc-setup-release/1", "job": "J-TEST-1", "released": false, "reasons": []});
        assert!(release_ok("J-TEST-1", &r).is_ok());
        assert!(release_ok("J-OTHER", &r).is_err());
        assert!(release_ok("J-TEST-1", &json!({"schema": "nc-setup-release/1", "job": "J-TEST-1"})).is_err());
    }

    #[test]
    fn released_needs_a_finished_read_and_no_open_hand_edit() {
        let mut r = json!({"schema": "nc-setup-release/1", "job": "J-TEST-1", "released": true,
                           "read": {"id": "r1", "state": "ready", "hand_edits": []}});
        assert!(release_ok("J-TEST-1", &r).is_ok());
        r["read"]["hand_edits"] = json!([{"id": "h1", "state": "open"}]);
        assert!(release_ok("J-TEST-1", &r).is_err(), "open hand edit");
        r["read"]["hand_edits"] = json!([{"id": "h1", "state": "kept"}]);
        assert!(release_ok("J-TEST-1", &r).is_ok());
        r["read"]["state"] = json!("asking");
        assert!(release_ok("J-TEST-1", &r).is_err(), "read not finished");
        r["released"] = json!(false);
        assert!(release_ok("J-TEST-1", &r).is_ok());
        assert!(read_busy(&r));
        r["read"]["state"] = json!("lost");
        assert!(release_ok("J-TEST-1", &r).is_err(), "unknown state");
        let none = json!({"schema": "nc-setup-release/1", "job": "J-TEST-1", "released": true});
        assert!(release_ok("J-TEST-1", &none).is_err(), "released with no read");
    }

    #[test]
    fn read_answers_are_shaped_and_bounded() {
        let doc = json!({"job": "J-TEST-1", "read": {"id": "r1"}});
        let (route, b) = read_request(&doc, "hand-edit", "h1", " kept: feed tuned at the machine ", false).unwrap();
        assert_eq!(route, HAND_EDIT);
        assert_eq!(s(&b, "why"), "kept: feed tuned at the machine");
        assert!(read_request(&doc, "hand-edit", "h1", "  ", false).is_err(), "why required");
        let (route, b) = read_request(&doc, "answer", "q1", "Yes, the 0.250 bore is reamed", false).unwrap();
        assert_eq!((route, s(&b, "answer")), (ANSWER, "Yes, the 0.250 bore is reamed"));
        assert!(read_request(&doc, "answer", "q1", &"x".repeat(1001), false).is_err());
        let (route, b) = read_request(&doc, "note", "n1", "", true).unwrap();
        assert_eq!(route, NOTE);
        assert_eq!(b["accept"], json!(true));
        assert!(b.get("why").is_none());
        assert!(read_request(&json!({"job": "J-TEST-1"}), "answer", "q1", "x", false).is_err(), "no read id");
    }

    #[test]
    fn query_values_are_percent_encoded() {
        assert_eq!(q("A#1 b/c"), "A%231%20b%2Fc");
    }
}
