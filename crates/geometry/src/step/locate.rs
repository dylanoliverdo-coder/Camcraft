//! Where a STEP syntax refusal stands in the file (#912): the entity that
//! holds the line, and a string or comment that never closes.
//! Provenance: our own scan over ISO 10303-21 lexical rules (strings in
//! single quotes with `''` inside, `/* */` comments); no HSMWorks material
//! consulted. Moved out of `step.rs` unchanged (#6594).

use super::ADVICE;

/// A syntax refusal ("... at line 9: ...") with the entity that holds the
/// line named after it, and the string or comment that never closes (#912:
/// the user finds the bad record by its id and its first line). Any other
/// refusal (a solid the kernel could not read) ends with [`ADVICE`].
#[cfg(not(target_arch = "wasm32"))]
pub(super) fn locate(data: &[u8], reason: String) -> String {
    let Some(line) = reason
        .split_once("syntax error at line ")
        .and_then(|(_, rest)| rest.split(|c: char| !c.is_ascii_digit()).next())
        .and_then(|n| n.parse::<usize>().ok())
    else {
        return format!("{reason} - {ADVICE}");
    };
    let Ok(text) = std::str::from_utf8(data) else {
        return reason;
    };
    let at = scan(text, line);
    let mut out = reason;
    if let Some((id, first)) = at.entity {
        out.push_str(&format!(" (in entity #{id}, which starts at line {first})"));
    }
    if let Some((what, first)) = at.open {
        out.push_str(&format!("; the {what} opened at line {first} never closes"));
    }
    out
}

/// Where a line of a STEP file stands: the last entity begun on or before
/// it, and a string or comment still open at its end.
#[cfg(not(target_arch = "wasm32"))]
#[derive(Default)]
struct Spot {
    entity: Option<(u64, usize)>,
    open: Option<(&'static str, usize)>,
}

/// [`Spot`] at the end of `line` (counted from 1): a scan that skips
/// strings (`'...'`, `''` inside) and comments (`/* ... */`).
#[cfg(not(target_arch = "wasm32"))]
fn scan(text: &str, line: usize) -> Spot {
    let mut spot = Spot::default();
    let (mut at, mut fresh) = (1usize, true);
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match spot.open {
            Some(("string", _)) => {
                if c == '\'' && chars.next_if_eq(&'\'').is_none() {
                    spot.open = None;
                }
            }
            Some(_) => {
                if c == '*' && chars.next_if_eq(&'/').is_some() {
                    spot.open = None;
                }
            }
            None if c == '\'' => spot.open = Some(("string", at)),
            None if c == '/' && chars.next_if_eq(&'*').is_some() => spot.open = Some(("comment", at)),
            None if c == '#' && fresh => {
                let mut id = String::new();
                while let Some(d) = chars.next_if(char::is_ascii_digit) {
                    id.push(d);
                }
                while chars.next_if(|w| *w == ' ' || *w == '\t').is_some() {}
                if let (Some('='), Ok(id)) = (chars.peek(), id.parse()) {
                    spot.entity = Some((id, at));
                }
            }
            None => {}
        }
        if c == '\n' {
            if at >= line {
                break;
            }
            at += 1;
            fresh = true;
        } else if !c.is_whitespace() {
            fresh = false;
        }
    }
    spot
}
