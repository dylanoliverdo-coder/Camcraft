//! The G-code word readers of the #9651 suite and the posted-program law
//! of #690 they judge with. The fixtures live in `support.rs`, the tests in
//! the parent file.
//!
//! Provenance: our own tests over our own posts; the posted-program law of
//! #690.

use super::support::Row;

/// One G-code word of a posted line: a letter and the number that follows
/// it (`G00`, `X20.`, `Z+50`). Richauto writes its words fused
/// (`N40G00Z50.000`), the other posts separate them with spaces, so the
/// scan reads letter runs, not whitespace.
pub(crate) fn words(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut in_word = false;
    for c in line.chars() {
        if c.is_ascii_alphabetic() {
            if in_word {
                out.push(std::mem::take(&mut cur));
            }
            cur.push(c);
            in_word = true;
        } else if in_word && (c.is_ascii_digit() || c == '.' || c == '+' || c == '-') {
            cur.push(c);
        } else {
            in_word = false;
            if !cur.is_empty() {
                out.push(std::mem::take(&mut cur));
            }
        }
    }
    if in_word && !cur.is_empty() {
        out.push(cur);
    }
    out
}

/// The code of one posted line: everything from a `;` or `(` comment on
/// is dropped, and the `%` program markers and empty lines carry no code.
pub(crate) fn stripped(line: &str) -> Option<&str> {
    let line = line.trim();
    if line.is_empty() || line.starts_with('%') {
        return None;
    }
    let end = line.find([';', '(']).unwrap_or(line.len());
    let body = line[..end].trim();
    if body.is_empty() {
        None
    } else {
        Some(body)
    }
}

/// A rapid: `G0` or `G00`, and nothing else - `G1`/`G01` is a feed.
pub(crate) fn is_rapid(w: &str) -> bool {
    w.starts_with('G') && (1..=2).contains(&(w.len() - 1)) && w[1..].bytes().all(|b| b == b'0')
}

/// A canned drilling cycle: `G81` to `G89`. `G80` cancels, it is not one.
pub(crate) fn is_canned(w: &str) -> bool {
    w.starts_with('G')
        && w.len() >= 3
        && w.as_bytes()[1] == b'8'
        && w.as_bytes()[2].is_ascii_digit()
        && w.as_bytes()[2] != b'0'
}

/// An axis word: `X`, `Y` or `Z` with a number (`Z+50`, `X20.`, `Z50.000`).
pub(crate) fn is_axis(w: &str) -> bool {
    matches!(w.as_bytes().first(), Some(b'X') | Some(b'Y') | Some(b'Z'))
        && w.len() >= 2
        && (w.as_bytes()[1].is_ascii_digit() || w.as_bytes()[1] == b'+' || w.as_bytes()[1] == b'-')
}

/// A motion line: it carries an axis word or a canned cycle. The setup
/// words (`G21`, `G90 G17 G40 G49 G80`, `T01 M6`, `S1800 M3`) are not.
pub(crate) fn is_motion(line: &str) -> bool {
    words(line).iter().any(|w| is_axis(w) || is_canned(w))
}

/// The first motion line of the posted program, comments removed.
pub(crate) fn first_motion(program: &str) -> Option<String> {
    program
        .lines()
        .filter_map(stripped)
        .find(|line| is_motion(line))
        .map(str::to_string)
}

/// The line opens the job with a rapid or a canned cycle, never a feed.
pub(crate) fn opens_with_a_rapid(line: &str) -> bool {
    words(line).iter().any(|w| is_rapid(w) || is_canned(w))
}

/// True when one posted motion line moves Z to the stated height.
pub(crate) fn moves_z_to(program: &str, height: f64) -> bool {
    program
        .lines()
        .filter_map(stripped)
        .filter(|line| is_motion(line))
        .any(|line| {
            words(line)
                .iter()
                .any(|w| w.starts_with('Z') && w[1..].parse::<f64>().is_ok_and(|v| v == height))
        })
}

/// The posted-program law of #690 on every row of one matrix: a post that
/// refuses the job with a reason satisfies the law (an engine error, or a
/// program with no motion line at all when the warnings say why), and a
/// post that writes the job opens it with a rapid or a canned cycle over
/// the hole - never a feed out of the tool-change position.
pub(crate) fn assert_law(rows: &[Row]) {
    for (stem, row) in rows {
        match row {
            Err(e) => assert!(!e.trim().is_empty(), "{stem}: the refusal names no reason"),
            Ok((program, warnings)) => match first_motion(program) {
                Some(line) => assert!(
                    opens_with_a_rapid(&line),
                    "{stem}: the first motion of the posted job is a feed, not a rapid or a \
                     canned cycle (#690): {line}"
                ),
                None => assert!(
                    !warnings.is_empty(),
                    "{stem}: the post wrote a program with no motion line and no warning \
                     saying why (#690)"
                ),
            },
        }
    }
}
