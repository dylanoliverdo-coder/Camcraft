//! The notes of a path that only report a cut that went as asked, each as its
//! whole text (reader and coordinator, 23 Dec). A note is known only when all
//! of it fits: a new note with the same start and other words is not.
//!
//! In a text, `#` is a number, `@` one or more numbers with commas between
//! them, `~` the name of a tool, `&` the names of sides, and `[a|b]` one of the
//! wordings that the generator has there. Everything else stands as it is.
//! Provenance: our own design; no vendor material.

/// A text that is not here counts until somebody has read it. Left out on
/// purpose: `sinker side burn:` (it can say that the side wear is not
/// compensated) and the rest reading of the 2D Adaptive (it says that a thin
/// residue gets no pass).
const HARMLESS: &[&str] = &[
    // The depth of the through holes, as the page states it.
    "through holes run # [mm|in] past the part bottom (Break-through[| # [mm|in] from the full diameter, plus the # [mm|in] drill point]), the deepest to Z#",
    // How many loops and passes, and the measured engagement under its limit.
    "3D Adaptive (Trochoidal): # level(s) cut by # trochoidal loops, measured # deg engagement (limit # deg); # level(s) cut by the Spiral plan",
    "[2D Adaptive (Trochoidal)|trochoidal slot]: # loops of radius # mm a level at a # mm step, measured # deg engagement (limit # deg)",
    "2D Adaptive (Trochoidal): # lanes (# loops a level, radius # mm), measured # deg engagement (limit # deg)",
    "2D Adaptive (Trochoidal): # corner/wall clean-up pass(es) emitted",
    "3D Finish boundary pass: one pass at # mm/min before the lines, within one stepover of each line end and of the first and the last line[, linked to the first line without a retract|; the link to the first line retracts (no clear straight route)]",
    "rest machining reads the stock that the previous operations leave (on a # mm grid, read large by one cell) at # cut depth(s) down to Z#: # of # mm2 is read as rest material",
    // Arcs that stay lines: the path is the same to its tolerance.
    "arc output: of # fitted arcs, # could not be proved inside the cutter-centre area, # would add a kink and # would cross another feed - those stay chords",
    // What the round corners leave, only when it is less than 0.005 mm.
    "adaptive: wall corners rounded at R# to keep the load - up to 0.00 mm corner scallop (worst at (#, #)) left for the finishing pass",
    // A cut deeper than the flutes in small steps is a normal way to work
    // (owner, 21 Dec); the shank that touches has its own finding.
    "~ has a flute length of # mm; this operation cuts # mm below the stock top; above the flutes, the shank or the holder goes into the cut and can rub or collide - use a tool with a flute length of at least # mm, or cut less deep",
    // Where the first level of a Face stands when no Top Z is set.
    "facing staged from the stock top by the stepdown: no Top Z was set, so the stock top is the first level's top",
    // The levels, the bands and the sides of a rotary cut.
    "Rotary [Flow|Guided|Parallel|Contour]: radial stepdown # mm from the stock's # mm radius - # levels[|, held outside radii @ mm], the last one the part at its stock to leave",
    "Rotary [Flow|Guided|Parallel|Contour]: level # of # ([outside # mm|the part at # mm]) skipped # air moves (outside the stock, or the level above's own)",
    "Rotary Flow: band # spans # mm developed at R # mm; [one continuous spiral of # revolutions|# flow passes] at a # mm stepover, [no|# rad of] whole-turn alignment[|; one guide chain, morphed a full revolution (# rad) in theta|; the first revolution re-enters on the boundary chain shared with band #|; the boundary chain shared with band # is cut once][|, closed by a ring on each edge|, closed by a ring on its exit edge|, closed by a ring on its entry edge]",
    "Rotary Flow: the picked chains group into # side[|s] - &",
    // The facts of a burn and of a jet, from the numbers of the page.
    "sinker orbit: [circular|vector|planetary] of radius # at [each layer's compensated tip, # moves per layer|the burn floor, # moves]",
    "sinker orbit: [starts at the start point's angle (# degrees from +X)|ends at the exit point's angle (# degrees from +X)|starts at the start point's angle (# degrees from +X) and ends at the exit point's angle (# degrees from +X)]; it returns to the burn position before the retract",
    "sinker burn: # from the [work top|cavity floor|electrode tip] to Z #, tip at Z #[| in # layer(s)] (spark gap #; cavity floor datum Z #)",
    "laser: requested power # % of the source's maximum at # mm/min",
    "[plasma|wire|waterjet|laser]: contour C# is cut on # mm past its start (overcut)",
];

/// The generator held a helix pitch: of the entry, of the way between levels.
const HELD: &[(&str, (bool, bool))] = &[
    ("adaptive: helix pitch held at # mm (it was # mm for the entry, # mm for a level change) so that the lap after the helix stays inside the load cap", (true, true)),
    ("adaptive: entry helix pitch held at # mm (it was # mm) so that the lap after the helix stays inside the load cap", (true, false)),
    ("adaptive: level-change helix pitch held at # mm (it was # mm) so that the lap after the helix stays inside the load cap", (false, true)),
];

/// Which pitches `note` says that the generator held: (entry, between levels).
pub(crate) fn held_pitch(note: &str) -> Option<(bool, bool)> {
    if too_long_to_know(note) {
        return None;
    }
    HELD.iter().find(|(t, _)| fits(t, note)).map(|(_, of)| *of)
}

/// Is `note` one of the texts that only report?
pub(crate) fn harmless(note: &str) -> bool {
    !too_long_to_know(note) && within_limits(note) && HARMLESS.iter().any(|t| fits(t, note))
}

/// The longest note that is matched at all: the known texts are far shorter,
/// and a project file can hold any text (the matcher recurses over a list of
/// sides, so the work and the stack are bounded here).
const LONGEST: usize = 2_000;

fn too_long_to_know(note: &str) -> bool {
    note.len() > LONGEST
}

/// A note that states a measured number beside its limit reports a cut that
/// went as asked only while the measure is within the limit: "measured 160
/// deg engagement (limit 70 deg)" is a cut over its own limit, whatever its
/// words are.
fn within_limits(note: &str) -> bool {
    note.split("measured ").skip(1).all(|part| {
        let measured = number_value(part);
        let limit = part.split_once("(limit ").and_then(|(_, after)| number_value(after));
        match (measured, limit) {
            (Some(m), Some(l)) => m <= l + 1e-9,
            _ => true,
        }
    })
}

/// The number that `text` starts with.
fn number_value(text: &str) -> Option<f64> {
    let end = text.find(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-')).unwrap_or(text.len());
    text[..end].parse().ok()
}

/// Does the whole of `note` fit the text `known`?
fn fits(known: &str, note: &str) -> bool {
    let Some(c) = known.chars().next() else { return note.is_empty() };
    let rest = &known[c.len_utf8()..];
    match c {
        '#' => number(note).is_some_and(|n| fits(rest, n)),
        '@' => number(note).is_some_and(|n| fits(rest, n) || n.strip_prefix(", ").is_some_and(|n| fits(known, n))),
        '&' => side(note).is_some_and(|n| fits(rest, n) || n.strip_prefix(", ").is_some_and(|n| fits(known, n))),
        // A name stands at the start: try each place where it ends. No name goes
        // on after ": ", so "warning: " before it is not a part of it.
        '~' => note.char_indices().skip(1).take(NAME_LONGEST).any(|(i, _)| is_a_name(&note[..i]) && fits(rest, &note[i..])),
        '[' => match wordings(rest) {
            Some((each, after)) => each.iter().any(|w| fits(&format!("{w}{after}"), note)),
            None => false,
        },
        _ => note.strip_prefix(c).is_some_and(|n| fits(rest, n)),
    }
}

/// The longest name of a tool that a note may start with.
const NAME_LONGEST: usize = 80;

/// Can `text` be the name of a tool? A name is one phrase: a sentence in
/// front of it ("STOP - clamp collision. EM-0600") is not a name.
fn is_a_name(text: &str) -> bool {
    !text.contains(": ") && !text.contains(". ") && !text.contains(" - ") && !text.contains(';')
}

/// `note` after the number that it starts with.
fn number(note: &str) -> Option<&str> {
    let n = note.strip_prefix('-').unwrap_or(note);
    let whole = n.trim_start_matches(|c: char| c.is_ascii_digit());
    if whole.len() == n.len() {
        return None;
    }
    let Some(part) = whole.strip_prefix('.') else { return Some(whole) };
    let end = part.trim_start_matches(|c: char| c.is_ascii_digit());
    Some(if end.len() == part.len() { whole } else { end })
}

/// `note` after the name of a side ("Side A", "Side 27").
fn side(note: &str) -> Option<&str> {
    let n = note.strip_prefix("Side ")?;
    number(n).or_else(|| n.strip_prefix(|c: char| c.is_ascii_uppercase()))
}

/// The wordings of `[a|b]`, `text` being after its bracket, and what follows.
fn wordings(text: &str) -> Option<(Vec<&str>, &str)> {
    let (mut each, mut depth, mut from) = (Vec::new(), 0_usize, 0);
    for (i, c) in text.char_indices() {
        match c {
            '[' => depth += 1,
            ']' if depth == 0 => {
                each.push(&text[from..i]);
                return Some((each, &text[i + 1..]));
            }
            ']' => depth -= 1,
            '|' if depth == 0 => {
                each.push(&text[from..i]);
                from = i + 1;
            }
            _ => {}
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::{HARMLESS, harmless, wordings};

    /// One real sentence of each kind, as the generators write it.
    const REAL: &[&str] = &[
        "through holes run 1.500 mm past the part bottom (Break-through), the deepest to Z-16.500",
        "through holes run 0.1576 in past the part bottom (Break-through 0.0394 in from the full diameter, plus the 0.1183 in drill point), the deepest to Z-0.1576",
        "3D Adaptive (Trochoidal): 3 level(s) cut by 41 trochoidal loops, measured 71.2 deg engagement (limit 90.0 deg); 0 level(s) cut by the Spiral plan",
        "trochoidal slot: 12 loops of radius 2.000 mm a level at a 0.5000 mm step, measured 60.0 deg engagement (limit 70.0 deg)",
        "2D Adaptive (Trochoidal): 2 lanes (24 loops a level, radius 2.000 mm), measured 60.0 deg engagement (limit 70.0 deg)",
        "2D Adaptive (Trochoidal): 4 corner/wall clean-up pass(es) emitted",
        "3D Finish boundary pass: one pass at 800.0 mm/min before the lines, within one stepover of each line end and of the first and the last line; the link to the first line retracts (no clear straight route)",
        "rest machining reads the stock that the previous operations leave (on a 0.250 mm grid, read large by one cell) at 2 cut depth(s) down to Z-5.000: 12.5 of 300.0 mm2 is read as rest material",
        "arc output: of 77 fitted arcs, 3 could not be proved inside the cutter-centre area, 0 would add a kink and 2 would cross another feed - those stay chords",
        "adaptive: wall corners rounded at R2.50 to keep the load - up to 0.00 mm corner scallop (worst at (-5.30, -5.30)) left for the finishing pass",
        "EM-1000-4FL has a flute length of 22.000 mm; this operation cuts 27.000 mm below the stock top; above the flutes, the shank or the holder goes into the cut and can rub or collide - use a tool with a flute length of at least 27.000 mm, or cut less deep",
        "facing staged from the stock top by the stepdown: no Top Z was set, so the stock top is the first level's top",
        "Rotary Parallel: radial stepdown 2.000 mm from the stock's 25.000 mm radius - 3 levels, held outside radii 23.000, 21.000 mm, the last one the part at its stock to leave",
        "Rotary Flow: level 2 of 3 (outside 21.000 mm) skipped 0 air moves (outside the stock, or the level above's own)",
        "Rotary Flow: band 1 spans 40.000 mm developed at R 20.000 mm; one continuous spiral of 12 revolutions at a 3.333 mm stepover, no whole-turn alignment, closed by a ring on each edge",
        "Rotary Flow: band 2 spans 40.000 mm developed at R 20.000 mm; 13 flow passes at a 3.333 mm stepover, 6.28 rad of whole-turn alignment; the boundary chain shared with band 1 is cut once",
        "Rotary Flow: the picked chains group into 2 sides - Side A, Side B",
        "sinker orbit: circular of radius 0.200 at the burn floor, 32 moves",
        "sinker orbit: starts at the start point's angle (90.000 degrees from +X) and ends at the exit point's angle (180.000 degrees from +X); it returns to the burn position before the retract",
        "sinker burn: 5 from the work top to Z -5.000, tip at Z -4.900 in 4 layer(s) (spark gap 0.1; cavity floor datum Z -5.000)",
        "laser: requested power 80.0 % of the source's maximum at 3000 mm/min",
        "waterjet: contour C1 is cut on 2.000 mm past its start (overcut)",
    ];

    #[test]
    fn a_known_note_fits_whole_and_the_same_start_with_other_words_does_not() {
        for n in REAL {
            assert!(harmless(n), "{n}");
            assert!(!harmless(&format!("{n}; a wall stands uncut")), "words after it: {n}");
            assert!(!harmless(&format!("warning: {n}")), "words before it: {n}");
            let half: String = n.chars().take(n.chars().count() / 2).collect();
            assert!(!harmless(&format!("{half} nothing else is cut")), "the same start: {n}");
        }
        for t in HARMLESS {
            assert!(REAL.iter().any(|n| super::fits(t, n)), "no sentence for {t}");
        }
    }

    /// A known sentence whose number is over its own
    /// limit, a sentence in front of a tool name, and a very long list.
    #[test]
    fn the_numbers_of_a_known_note_hold_their_limits_and_the_name_is_a_name() {
        assert!(!harmless("trochoidal slot: 12 loops of radius 2.000 mm a level at a 0.5000 mm step, measured 160.0 deg engagement (limit 70.0 deg)"));
        assert!(!harmless("3D Adaptive (Trochoidal): 3 level(s) cut by 41 trochoidal loops, measured 91.0 deg engagement (limit 90.0 deg); 0 level(s) cut by the Spiral plan"));
        let flute = "has a flute length of 22.000 mm; this operation cuts 27.000 mm below the stock top; above the flutes, the shank or the holder goes into the cut and can rub or collide - use a tool with a flute length of at least 27.000 mm, or cut less deep";
        assert!(harmless(&format!("EM-1000-4FL {flute}")));
        assert!(!harmless(&format!("STOP - clamp collision. EM-1000-4FL {flute}")));
        assert!(!harmless(&format!("Clamp collision. EM-1000-4FL {flute}")), "a sentence in front is no part of a name");
        assert!(!harmless(&format!("{} EM-1000-4FL {flute}", "x".repeat(200))));
        let sides: String = (1..4000).map(|i| format!(", Side {i}")).collect();
        let long = format!("Rotary Flow: the picked chains group into 4000 sides - Side A{sides}");
        assert!(!harmless(&long), "a note over the length limit is not known, and no work is spent on it");
    }

    #[test]
    fn a_note_that_can_name_a_fault_counts() {
        for n in [
            "sinker side burn: 0.300 mm to +X; side wear not compensated",
            "rest machining reads the stock that the previous operations leave (on a 0.250 mm grid, read large by one cell) at 2 cut depth(s) down to Z-5.000: residue thinner than 0.354 mm is the reading's own band along a cut wall, and no pass is planned for it",
            "adaptive: wall corners rounded at R2.50 to keep the load - up to 0.01 mm corner scallop (worst at (-5.30, -5.30)) left for the finishing pass",
            "",
        ] {
            assert!(!harmless(n), "{n}");
        }
        assert_eq!(wordings("a|b[c|d]]e"), Some((vec!["a", "b[c|d]"], "e")));
    }
}
