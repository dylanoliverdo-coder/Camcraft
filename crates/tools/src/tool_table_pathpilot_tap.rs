//! #9464: tap or tap drill in a PathPilot tool description. "M4 tap drill" is
//! the drill for the hole that a tap threads. A drill read as a tap cuts
//! nothing, and a tap read as a drill breaks: where the words do not decide,
//! the tool is a tap, which waits for its pitch. Provenance: our own reading
//! of free text; thread sizes are the public ISO 261 and ASME B1.1 numbers.

/// Is a (lowercase) description with the word "tap" that of a drill of
/// `diameter_mm`?
pub(crate) fn is_drill_for_a_tap(lower: &str, diameter_mm: f64) -> bool {
    let words = words(lower);
    let drill = |w: &str| matches!(w, "drill" | "drills" | "drl");
    let Some(tap) = words.iter().position(|w| w.text == "tap") else { return false };
    let Some(first_drill) = words.iter().position(|w| drill(w.text)) else { return false };
    if words.iter().any(|w| w.text.starts_with("comb") || w.text.starts_with("kombi")) {
        return false;
    }
    let size = thread_diameter(lower);
    // As wide as the thread that it names, it is the tap; the widest tap drill, for M30x1, is 0.967 of it.
    if size.is_some_and(|d| diameter_mm > 0.97 * d) {
        return false;
    }
    // "tap drill", "tap-drill", "tap size drill": one name, with no other mark in it.
    let named = (0..words.len()).any(|i| {
        let next = |k: usize| words.get(k).filter(|w| w.joined);
        words[i].text == "tap"
            && next(i + 1).is_some_and(|w| {
                drill(w.text)
                    || (matches!(w.text, "size" | "sized" | "hole" | "pilot") && next(i + 2).is_some_and(|w| drill(w.text)))
            })
    });
    // "drill for M4 tap". "drill & tap" and "M4 drill tap" can be one tool for both.
    let ahead = first_drill < tap && words[first_drill..tap].iter().any(|w| matches!(w.text, "for" | "before"));
    named || ahead
}

/// The thread hand that the (lowercase) description of a tap states.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TapHand {
    Right,
    Left,
    /// No hand, both hands, words that this reader does not know, or a hand
    /// that can be the one of the flutes: "LH spiral".
    Unstated,
}

/// "LH", "L.H.", "M6LH", "L-hand", "left hand", "left-handed", "lft hand",
/// and the same words for the right hand.
pub(crate) fn tap_hand(lower: &str) -> TapHand {
    let words: Vec<&str> = words(lower).into_iter().map(|w| w.text).collect();
    let states = |letter: &str, sides: &[&str]| states_hand(&words, letter, sides);
    let speaks = |letter: &str, side: &str| words.iter().any(|w| *w == side || w.contains(letter));
    match (states("l", &["left", "lft"]), states("r", &["right"])) {
        (true, false) if !speaks("rh", "right") => TapHand::Left,
        (false, true) if !speaks("lh", "left") => TapHand::Right,
        _ => TapHand::Unstated,
    }
}

/// Is a hand stated, and at no place beside a word for the flutes or a "not"?
fn states_hand(words: &[&str], letter: &str, sides: &[&str]) -> bool {
    let word = |k: usize| words.get(k).copied().unwrap_or_default();
    let flutes = |w: &str| w.starts_with("spiral") || w.starts_with("heli") || w.starts_with("flute");
    let short = format!("{letter}h");
    let mut found = false;
    for (i, w) in words.iter().enumerate() {
        let glued = w.strip_suffix(short.as_str()).is_some_and(|size| size.is_empty() || size.ends_with(|c: char| c.is_ascii_digit()));
        let one_word = w.strip_prefix(letter).is_some_and(|t| t.starts_with("hand"))
            || sides.iter().any(|side| w.strip_prefix(side).is_some_and(|t| t.starts_with('h')));
        let two_words = (*w == letter && (word(i + 1) == "h" || word(i + 1).starts_with("hand")))
            || (sides.contains(w) && word(i + 1).starts_with("hand"));
        if !(glued || one_word || two_words) {
            continue;
        }
        let ahead = i.checked_sub(1).map_or("", word);
        let behind = word(i + if two_words { 2 } else { 1 });
        if flutes(behind) || flutes(ahead) || matches!(ahead, "no" | "not" | "or" | "and") {
            return false;
        }
        found = true;
    }
    found
}

struct Word<'a> {
    text: &'a str,
    /// Only blanks or one hyphen stand between this word and the one before.
    joined: bool,
}

fn words(lower: &str) -> Vec<Word<'_>> {
    let mut out: Vec<Word<'_>> = Vec::new();
    let mut end = 0;
    for text in lower.split(|c: char| !c.is_ascii_alphanumeric()).filter(|w| !w.is_empty()) {
        let Some(at) = lower.get(end..).and_then(|rest| rest.find(text)).map(|p| end + p) else { continue };
        let gap = lower.get(end..at).unwrap_or_default().trim();
        out.push(Word { text, joined: gap.is_empty() || gap == "-" });
        end = at + text.len();
    }
    out
}

/// The outer diameter in mm of the first thread size in the text: "m4",
/// "m6x1", "1/4-20", "#10-24" or "10-24".
fn thread_diameter(lower: &str) -> Option<f64> {
    lower
        .split(|c: char| c.is_whitespace() || matches!(c, ',' | ';' | '(' | ')' | '[' | ']'))
        .find_map(|w| metric(w).or_else(|| unified(w)))
}

fn metric(word: &str) -> Option<f64> {
    let rest = word.strip_prefix('m')?;
    let end = rest.find(|c: char| !(c.is_ascii_digit() || c == '.')).unwrap_or(rest.len());
    rest[..end].parse::<f64>().ok().filter(|d| (1.0..=100.0).contains(d))
}

fn unified(word: &str) -> Option<f64> {
    let (size, tpi) = word.split_once('-')?;
    let digits = tpi.find(|c: char| !c.is_ascii_digit()).unwrap_or(tpi.len());
    tpi[..digits].parse::<u32>().ok().filter(|t| (4..=80).contains(t))?;
    let inches = match size.split_once('/') {
        Some((a, b)) => {
            let (a, b) = (a.parse::<u32>().ok()?, b.parse::<u32>().ok().filter(|b| *b > 0)?);
            f64::from(a) / f64::from(b)
        }
        None => 0.060 + 0.013 * f64::from(size.trim_start_matches('#').parse::<u32>().ok().filter(|n| *n <= 12)?),
    };
    (inches > 0.0).then_some(inches * camcraft_geometry::geometry::units::MM_PER_INCH)
}
