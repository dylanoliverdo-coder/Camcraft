//! #9469: the words for a spot drill in a PathPilot tool description.
//! Provenance: our own reading of free text.

/// What a description says of a spot drill.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SpotWords {
    /// No words for a spot drill.
    None,
    /// The words for a spot drill, and no word for another tool or a job.
    Alone,
    /// They stand beside another tool or a job: "drill, spot drill first".
    WithOthers,
}

/// Parts of a word that name another tool than the spot drill. The words
/// that give a kind of their own ("ball", "bore") stand in the reader.
const TOOL_PARTS: [&str; 20] = [
    "drill", "drl", "tap", "ream", "chamf", "thread", "sink", "csk", "counter", "center", "centre", "cutter", "face",
    "facing", "weld", "burr", "saw", "broach", "cbore", "endmil",
];

/// Words of a job: they speak of a hole, or of the tool before or after.
const JOB_WORDS: [&str; 14] =
    ["first", "after", "before", "then", "for", "to", "no", "not", "without", "needs", "need", "use", "or", "and"];

/// Does the (lowercase) description name a spot drill, and does it name
/// another tool or a job too?
pub(crate) fn spot_words(lower: &str) -> SpotWords {
    let mut words: Vec<&str> = lower.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
    let mut found = false;
    let mut i = 0;
    while i < words.len() {
        let next = words.get(i + 1).copied().unwrap_or_default();
        let ahead = i.checked_sub(1).and_then(|k| words.get(k)).copied().unwrap_or_default();
        let len = match words[i] {
            "spotdrill" | "spotdrills" => 1,
            "spot" | "spotting" if matches!(next, "drill" | "drills" | "drl") => 2,
            "spot" | "spotting" if ahead == "nc" => 1,
            _ => 0,
        };
        found |= len > 0;
        words.drain(i..i + len);
        if len == 0 {
            i += 1;
        }
    }
    if !found {
        SpotWords::None
    } else if words.windows(2).any(|w| w == ["e", "m"]) || words.iter().any(|w| is_other_tool(w) || JOB_WORDS.contains(w)) {
        SpotWords::WithOthers
    } else {
        SpotWords::Alone
    }
}

fn is_other_tool(word: &str) -> bool {
    let mill = word == "em" || (word.contains("mill") && !word.starts_with("milli"));
    mill || TOOL_PARTS.iter().any(|part| word.contains(part))
}
