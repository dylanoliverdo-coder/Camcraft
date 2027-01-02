//! #9469: the point angle of a spot drill in a PathPilot tool description.
//! Provenance: our own reading of free text; the usual point angles (90 and
//! 120 degrees, 135 and 142 on carbide) are public handbook values.

/// The point angle of a spot drill whose row states none. Of the two usual
/// angles, 90 and 120, it gives the smaller depth: 90 would spot too deep
/// and mark the part when the real tool is 120. A blunter tool, 135 or 142
/// degrees, still spots wider than asked, but less than at the 118 degrees
/// of a twist drill.
pub(crate) const GUESSED_ANGLE: f64 = 120.0;

/// The reader takes no point angle over this; none that is sold is known.
const WIDEST: f64 = 150.0;

/// A point angle is over 60 degrees, else it is no drill point
/// (`Tool::why_not_sane`).
const NARROWEST_OVER: f64 = 60.0;

/// Can `degrees` be the half of a point angle? A half that is read as the
/// point angle spots far too deep, and a name has many ways to say "half",
/// so the number decides and not the words: over 75 it can not be one.
fn can_be_a_half(degrees: f64) -> bool {
    degrees <= WIDEST / 2.0
}

/// The point angle that a description states.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum PointAngle {
    Stated(f64),
    /// Numbers that can be meant as the angle, and no one of them is it.
    Unclear(Vec<f64>),
    None,
}

impl PointAngle {
    pub(crate) fn degrees(&self) -> f64 {
        if let Self::Stated(a) = self { *a } else { GUESSED_ANGLE }
    }

    /// What the user must check, or `None` when the angle is stated.
    pub(crate) fn note(&self) -> Option<String> {
        let why = match self {
            Self::Stated(_) => return None,
            Self::None => "the table states no point angle".to_owned(),
            Self::Unclear(seen) => {
                let seen: Vec<String> = seen.iter().map(f64::to_string).collect();
                format!("its name does not state one clear point angle ({})", seen.join(", "))
            }
        };
        Some(format!("warning: {why}: {GUESSED_ANGLE} degrees is a guess and sets the depth of a spot, set the point angle of the tool"))
    }
}

struct Number {
    value: f64,
    /// It has a degree mark of its own.
    degrees: bool,
    /// It may share the mark of the next number: "90/120 deg", "100,45 deg".
    shares: bool,
    /// It stands alone, with no unit.
    bare: bool,
    start: usize,
    /// The text behind the number and its degree mark.
    end: usize,
}

/// A number that can be meant as the point angle.
struct Candidate {
    value: f64,
    /// Alone in the name, it is the point angle.
    clear: bool,
}

/// The point angle in the (lowercase) description: the one angle over 75
/// degrees, whatever else the name says. An angle of 75 or less can be a half
/// angle, and is read only from a name that calls it included and has no
/// word that this reader does not know. A second candidate, a mark that two
/// numbers share, or a word for another angle at the number makes it unclear.
pub(crate) fn point_angle(lower: &str) -> PointAngle {
    let numbers = numbers(lower);
    let mut candidates: Vec<Candidate> = Vec::new();
    let mut named: Vec<f64> = Vec::new();
    for (i, n) in numbers.iter().enumerate() {
        let around = Around::of(lower, &numbers, i);
        let found = if n.shares {
            Some(false)
        } else if around.included && (can_be_a_half(n.value) || !n.degrees) {
            Some(n.degrees && n.value > NARROWEST_OVER && is_plain(lower))
        } else if n.degrees && !can_be_a_half(n.value) {
            Some(n.value <= WIDEST && !around.another_angle())
        } else {
            None
        };
        if let Some(clear) = found {
            match candidates.iter_mut().find(|c| c.value == n.value) {
                Some(c) => c.clear |= clear,
                None => candidates.push(Candidate { value: n.value, clear }),
            }
        }
        let can_be_meant = if n.degrees { !around.low_other_angle } else { n.bare && n.value > NARROWEST_OVER && n.value <= WIDEST };
        if (found.is_some() || can_be_meant) && !named.contains(&n.value) {
            named.push(n.value);
        }
    }
    match candidates.as_slice() {
        [Candidate { value, clear: true }] => PointAngle::Stated(*value),
        _ if named.is_empty() => PointAngle::None,
        _ => PointAngle::Unclear(named),
    }
}

/// The words of `text`, without those that only join an angle to its name.
fn words(text: &str) -> Vec<&str> {
    let all = text.split(|c: char| !c.is_alphanumeric());
    all.filter(|w| !w.is_empty() && !matches!(*w, "angle" | "of" | "is" | "the")).collect()
}

/// Has the whole name only signs and words that say nothing against an
/// included angle? Known words are listed, so a half angle in any language
/// ("per side", "demi", "+/-", "2x") is not plain.
fn is_plain(lower: &str) -> bool {
    lower.chars().all(|c| c.is_alphanumeric() || c.is_whitespace() || matches!(c, '.' | ',' | '(' | ')' | '/' | '-' | '°' | 'º'))
        && lower.split(|c: char| !c.is_alphabetic()).filter(|w| !w.is_empty()).all(|w| {
            is_included(w)
                || matches!(w, "spot" | "spotting" | "spotdrill" | "drill" | "nc" | "deg" | "degree" | "degrees" | "grad")
                || matches!(w, "angle" | "point" | "mm" | "in" | "inch" | "carbide" | "hss" | "fl" | "flute")
        })
}

fn is_included(word: &str) -> bool {
    matches!(word, "incl" | "included" | "inclusive")
}

/// What the words between a number and the numbers beside it say of it.
struct Around {
    /// "70 deg included", "included angle 140 deg".
    included: bool,
    /// Words behind it, up to one that belongs to the next number.
    helix_behind: bool,
    ground_behind: bool,
    helix_ahead: bool,
    /// "30 deg helix", "rake 15 deg": no number that the user must look at.
    low_other_angle: bool,
}

impl Around {
    fn of(lower: &str, numbers: &[Number], i: usize) -> Self {
        let n = &numbers[i];
        let before = i.checked_sub(1).and_then(|k| numbers.get(k));
        let after = numbers.get(i + 1);
        let gap = |from: usize, to: usize| words(lower.get(from..to).unwrap_or_default());
        let ahead = gap(before.map_or(0, |b| b.end), n.start);
        let mut behind = gap(n.end, after.map_or(lower.len(), |a| a.start));
        // A part of the tool with an angle of its own, and the ground angles.
        let ground = |w: &&str| matches!(*w, "rake" | "relief" | "clearance" | "shoulder" | "step" | "corner" | "neck");
        let other = |w: &&str| ground(w) || matches!(*w, "helix" | "spiral");
        // One word between two numbers is that of the number ahead of it.
        let taken = ahead.len() == 1 && before.is_some_and(|b| b.degrees);
        let included = behind.first().is_some_and(|w| is_included(w))
            || (ahead.last().is_some_and(|w| is_included(w)) && !(ahead.len() == 1 && before.is_some()));
        let low = |m: Option<&Number>| m.is_some_and(|m| m.degrees && can_be_a_half(m.value));
        let low_other_angle = can_be_a_half(n.value) && (behind.first().is_some_and(other) || (ahead.last().is_some_and(other) && !(taken && low(before))));
        // "90 deg helix 30 deg", "12 deg relief 90 deg": no helix, rake or
        // relief is over 75 degrees, so the word is that of the low number.
        if low(after) && behind.last().is_some_and(other) {
            behind.pop();
        }
        Self {
            included,
            helix_behind: behind.first().is_some_and(other),
            ground_behind: behind.iter().any(ground),
            helix_ahead: ahead.last().is_some_and(other) && !low(before),
            low_other_angle,
        }
    }

    fn another_angle(&self) -> bool {
        self.helix_behind || self.ground_behind || self.helix_ahead
    }
}

fn numbers(lower: &str) -> Vec<Number> {
    let mut out: Vec<Number> = Vec::new();
    let mut at = 0;
    while let Some(start) = lower.get(at..).and_then(|t| t.find(|c: char| c.is_ascii_digit())).map(|p| at + p) {
        let (value, end) = number_at(lower, start);
        let tail = lower.get(end..).unwrap_or_default();
        let marked = after_degrees(tail);
        let alone = lower[..start].chars().next_back().is_none_or(|c| c.is_whitespace() || matches!(c, '(' | ',' | '=' | ':'));
        let next = tail.split_whitespace().next().unwrap_or_default();
        let bare = alone
            && tail.chars().next().is_none_or(|c| c.is_whitespace() || matches!(c, ')' | ','))
            && !matches!(next, "mm" | "cm" | "in" | "inch" | "long" | "oal" | "loc" | "x" | "fl" | "flute" | "flutes" | "rpm");
        if marked.is_some()
            && let Some(last) = out.last_mut()
            && matches!(lower.get(last.end..start), Some("/" | "-" | ","))
            && last.value > NARROWEST_OVER
        {
            last.shares = !last.degrees;
        }
        let behind = marked.map_or(end, |t| lower.len() - t.len());
        out.push(Number { value, degrees: marked.is_some(), shares: false, bare, start, end: behind });
        at = behind.max(end);
    }
    out
}

/// The number at `start` and its end. "90,5 deg" has a decimal comma. In
/// "100,45 deg" and "12x100,5 deg" the comma can part a length and an angle,
/// so only one digit behind the comma of a number that stands alone is taken.
fn number_at(lower: &str, start: usize) -> (f64, usize) {
    let end_of = |from: usize| {
        let text = lower.get(from..).unwrap_or_default();
        from + text.find(|c: char| !(c.is_ascii_digit() || c == '.')).unwrap_or(text.len())
    };
    let value = |to: usize| lower[start..to].trim_end_matches('.').replace(',', ".").parse::<f64>().unwrap_or(0.0);
    let end = end_of(start);
    if lower[end..].starts_with(',') && lower[..start].chars().next_back().is_none_or(char::is_whitespace) {
        let long = end_of(end + 1);
        if long == end + 2 && after_degrees(&lower[long..]).is_some() {
            return (value(long), long);
        }
    }
    (value(end), end)
}

/// The text behind a degree mark at the start of `text`, or `None` when the
/// number before it is no angle. "Grad" is the German word.
fn after_degrees(text: &str) -> Option<&str> {
    let text = text.trim_start_matches([' ', '-']);
    if let Some(tail) = text.strip_prefix('°').or_else(|| text.strip_prefix('º')) {
        return Some(tail);
    }
    let end = text.find(|c: char| !c.is_ascii_alphabetic()).unwrap_or(text.len());
    matches!(&text[..end], "deg" | "degs" | "degree" | "degrees" | "grad").then(|| &text[end..])
}
