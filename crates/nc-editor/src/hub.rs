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

/// Only a bare http(s) origin: scheme, host and port, no user, path or query.
pub fn origin(url: &str) -> Option<String> {
    let url = url.trim().trim_end_matches('/');
    let rest = url.strip_prefix("https://").or_else(|| url.strip_prefix("http://"))?;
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

/// The setup-sheet request body for a posted program, as the contract names it.
pub fn sheet_request(name: &str, bytes: &[u8], job: Option<&str>, mcam: Option<&str>, group: Option<&str>) -> Value {
    let mut body = json!({
        "name": name,
        "nc": base64::engine::general_purpose::STANDARD.encode(bytes),
        "sha256": hex(&Sha256::digest(bytes)),
    });
    for (k, v) in [("job", job), ("mcam", mcam), ("group", group)] {
        if let Some(v) = v.filter(|v| !v.trim().is_empty()) {
            body[k] = json!(v);
        }
    }
    body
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
            .timeout(Duration::from_secs(120))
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
            return Err(HubError::Refused(0, "the code is six digits".to_owned()));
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
        self.send(self.client.post(format!("{}{SETUP_SHEET}", self.origin)).json(body), true)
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
                .and_then(|d| d.get("said").or_else(|| d.get("error")).or_else(|| d.get("detail")))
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
        for bad in ["ftp://x", "http://u:p@x", "http://x/path", "http://x:", "http://x:123456", "http://x?y", ""] {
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
        let b = sheet_request("O1001.nc", b"G21\nM30\n", Some("J-TEST-1"), None, Some(" "));
        assert_eq!(s(&b, "name"), "O1001.nc");
        assert_eq!(s(&b, "nc"), "RzIxCk0zMAo=");
        assert_eq!(s(&b, "sha256").len(), 64);
        assert_eq!(s(&b, "job"), "J-TEST-1");
        assert!(b.get("mcam").is_none() && b.get("group").is_none(), "{b}");
    }

    #[test]
    fn query_values_are_percent_encoded() {
        assert_eq!(q("A#1 b/c"), "A%231%20b%2Fc");
    }
}
