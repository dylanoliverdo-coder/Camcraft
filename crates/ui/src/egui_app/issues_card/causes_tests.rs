//! The causes of an Issues row (flow design 2.7): every finding has shop
//! words, the findings group by cause with a count, and the row leads with
//! the first cause that stops the post.
//! Gate map: covers ui::egui_app::issues_card (causes, rows).
//! Provenance: our own tests; no HSMWorks material involved.

use super::*;
use camcraft_app::verify::FallbackCause;
use crate::egui_app::issues_card::check_class::every_kind;

fn shank(at: usize) -> Warning {
    Warning::ShankHit { at, part: false, point: None, short_mm: 0.0 }
}

/// A 6 mm mill with 15 mm flutes and 20 mm of shank under its holder.
fn em() -> Named {
    Named { tool: "EM-0600-4FL".into(), holder_from: Some(35.0), flutes: 15.0, wide: false, stepdown: Some(5.0) }
}

/// No sentence names a move number, a full stop or an operation: the count,
/// the title and "Show move" carry them.
#[test]
fn every_finding_has_a_short_sentence_in_shop_words() {
    // The last one is on a rapid that turns by a half turn or more (#9823).
    let all = every_kind().into_iter().map(|w| (w, &[][..])).chain([(shank(4), &[0][..])]);
    for (w, turns) in all {
        let groups = group(std::slice::from_ref(&w), turns, &em(), Unit::Millimeters);
        let [g] = groups.as_slice() else { panic!("{w:?}: {groups:?}") };
        assert!(!g.sentence.is_empty() && g.sentence.len() <= 90, "{w:?}: {}", g.sentence);
        assert!(!g.sentence.ends_with('.') && !g.remedy.ends_with('.'), "{w:?}: {}", g.sentence);
        assert!(!g.sentence.contains("at move") && !g.sentence.contains("NOT JUDGED"), "{w:?}: {}", g.sentence);
        assert_eq!(g.stops, w.blocks_post(), "{w:?}: only the finding says that it stops the post");
        let counted = g.on_moves().is_none_or(|t| t == "on 1 move") && g.on_moves().is_none() == WHOLE_PATH.contains(&g.kind);
        assert!(g.count == 1 && counted, "{w:?}: {:?}", g.on_moves());
    }
}

#[test]
fn findings_group_by_cause_and_what_stops_the_post_leads() {
    let flute = Warning::FluteShort { at: 1, flute_mm: 15.0, depth_mm: 22.0 };
    let list = [Warning::Scallop { at: 0, mm: 0.02, gate_mm: 0.01 }, flute, shank(4), Warning::RapidInStock { at: 9 }, shank(5)];
    let groups = group(&list, &[], &em(), Unit::Millimeters);
    let told: Vec<_> = groups.iter().map(|g| (g.kind, g.count, g.first, g.stops)).collect();
    assert_eq!(told, [("shank stock", 2, 4, true), ("rapid stock", 1, 9, true), ("scallop", 1, 0, false), ("flute short", 1, 1, false)]);
    // The contact is the cause; the flutes are a fact beside it (D33).
    let (first, sentence) = lead(&groups).expect("a lead");
    assert_eq!((first.kind, first.on_moves().as_deref()), ("shank stock", Some("on 2 moves")));
    assert_eq!(sentence, "the shank of EM-0600-4FL goes into uncut stock (flutes 15 mm, the cut is 22 mm deep)");
    assert_eq!(first.remedy, "give the tool a neck, use longer flutes, clear the stock wider first, or cut less deep");
    assert_eq!(groups.last().map(|g| (g.kind, g.remedy.as_ref(), g.field)), Some((FLUTES, "", None)), "a note asks for nothing");
    // Not of a rapid through the stock.
    let groups = group(&flute_and_rapid(), &[], &em(), Unit::Millimeters);
    assert_eq!(lead(&groups).map(|(_, s)| s.into_owned()).as_deref(), Some("a rapid move goes through the stock"));
    assert!(lead(&[]).is_none());
}

fn flute_and_rapid() -> [Warning; 2] {
    [Warning::FluteShort { at: 1, flute_mm: 15.0, depth_mm: 22.0 }, Warning::RapidInStock { at: 9 }]
}

#[test]
fn a_length_is_short_and_in_the_unit_of_the_document() {
    assert_eq!(length(15.0, Unit::Millimeters), "15 mm");
    assert_eq!(length(0.25, Unit::Millimeters), "0.25 mm");
    assert_eq!(length(100.0, Unit::Millimeters), "100 mm");
    assert!(length(25.4, Unit::Inches).starts_with("1 "), "{}", length(25.4, Unit::Inches));
}

/// A length that is not zero never reads "0".
#[test]
fn a_length_under_the_print_step_is_not_zero() {
    assert_eq!(length(0.004, Unit::Millimeters), "0.004 mm");
    assert_eq!(length(0.0001, Unit::Millimeters), "under 0.001 mm");
    assert_eq!(length(0.0, Unit::Millimeters), "0 mm");
    let tiny = length(0.00001, Unit::Inches);
    assert!(tiny.starts_with("under 0.") && tiny.ends_with("1 in"), "{tiny}");
}

fn envelope(at: usize, gouge_mm: f64, rest_mm: f64) -> Warning {
    Warning::Envelope { at, gouge_mm, rest_mm, over: None }
}

/// A group tells its worst finding, not its first: the row that said "0 mm
/// too deep" hid a gouge of 2.5 mm.
#[test]
fn a_group_tells_its_worst_finding() {
    let list = [envelope(3, 0.004, 0.02), envelope(7, 2.5, 0.0)];
    let groups = group(&list, &[], &em(), Unit::Millimeters);
    let [g] = groups.as_slice() else { panic!("{groups:?}") };
    assert_eq!(g.sentence, "the finish misses the model: up to 2.5 mm too deep, up to 0.02 mm left");
    assert_eq!((g.count, g.first), (2, 7), "Show move goes to the worst one");
    // The order does not matter, and equal numbers need no "up to".
    let turned: Vec<_> = list.into_iter().rev().collect();
    assert_eq!(group(&turned, &[], &em(), Unit::Millimeters)[0].sentence, g.sentence);
    let same = [envelope(1, 0.1, 0.0), envelope(2, 0.1, 0.0)];
    assert_eq!(group(&same, &[], &em(), Unit::Millimeters)[0].sentence, "the finish misses the model: 0.1 mm too deep");
    let ridges = [Warning::Scallop { at: 0, mm: 0.02, gate_mm: 0.01 }, Warning::Scallop { at: 1, mm: 0.3, gate_mm: 0.01 }];
    assert_eq!(group(&ridges, &[], &em(), Unit::Millimeters)[0].sentence, "the finish leaves ridges of up to 0.3 mm");
}

/// Two sizes of hole need two drills: two causes, each with its count.
#[test]
fn two_hole_sizes_are_two_causes() {
    let hole = |at, hole_mm, drill_mm| Warning::DrillUndersize { at, hole_mm, drill_mm };
    let groups = group(&[hole(1, 6.0, 5.8), hole(2, 20.0, 5.0), hole(3, 6.0, 5.8)], &[], &em(), Unit::Millimeters);
    let lines: Vec<String> = groups.iter().map(Group::line).collect();
    assert_eq!(lines, ["a 6 mm hole is drilled with a 5.8 mm drill, on 2 moves", "a 20 mm hole is drilled with a 5 mm drill, on 1 move"]);
}

/// Owner, 21 Dec (D33): a cut deeper than the flutes is normal. Alone it leads
/// no row; beside another review finding it is the last line.
#[test]
fn a_flute_note_never_leads() {
    let flute = Warning::FluteShort { at: 1, flute_mm: 20.0, depth_mm: 34.0 };
    assert!(!flute.blocks_post());
    assert!(lead(&group(&[flute], &[], &em(), Unit::Millimeters)).is_none(), "no row");
    let groups = group(&[flute, Warning::Scallop { at: 0, mm: 0.02, gate_mm: 0.01 }], &[], &em(), Unit::Millimeters);
    assert_eq!(lead(&groups).map(|(g, _)| g.kind), Some("scallop"));
}

/// The law does not say if the shank or the holder met the material. The
/// sentence names the shank alone only where the holder cannot be in the cut.
#[test]
fn the_holder_is_named_where_it_can_be_the_contact() {
    let flute = |depth_mm| Warning::FluteShort { at: 1, flute_mm: 15.0, depth_mm };
    let told = |list: &[Warning], tool: &Named| lead(&group(list, &[], tool, Unit::Millimeters)).map(|(_, s)| s.into_owned()).expect("a lead");
    assert!(told(&[shank(4), flute(34.0)], &em()).starts_with("the shank of EM"));
    assert!(told(&[shank(4), flute(36.0)], &em()).starts_with("the shank or the holder of EM"));
    assert!(told(&[shank(4)], &em()).starts_with("the shank or the holder of EM"), "an unknown depth");
    let bare = Named { holder_from: None, ..em() };
    assert!(told(&[shank(4), flute(90.0)], &bare).starts_with("the shank of EM"), "no holder body");
}

/// The way out follows the cause: a step deeper than the flutes first, then a
/// shank wider than the cutter, then a holder in the cut.
#[test]
fn the_ways_out_follow_the_cause() {
    let out = |tool: &Named, depth_mm| {
        let groups = group(&[shank(4), Warning::FluteShort { at: 1, flute_mm: 15.0, depth_mm }], &[], tool, Unit::Millimeters);
        (groups[0].remedy.to_string(), groups[0].field)
    };
    let step = Named { stepdown: Some(34.0), ..em() };
    let wide = Named { wide: true, ..em() };
    assert_eq!(out(&step, 34.0), ("take steps of at most 15 mm, or use longer flutes".into(), Some(STEPDOWN_FIELD)));
    assert_eq!(out(&wide, 34.0), ("give the tool a neck, or clear the stock wider first".into(), Some(TOOL_FIELD)));
    let both = Named { wide: true, ..step.clone() };
    assert!(out(&both, 34.0).0.starts_with("take steps of at most 15 mm") && out(&both, 34.0).0.contains("then give the tool a neck"));
    assert_eq!(out(&em(), 36.0).0, "use a longer tool, or cut less deep");
    // The shank meets the finished part: clearing the stock would not help.
    let part = group(&[Warning::ShankHit { at: 4, part: true, point: None, short_mm: 0.0 }], &[], &wide, Unit::Millimeters);
    assert_eq!(part[0].remedy, "give the tool a neck, or use longer flutes");
    // A large stepdown in a shallow cut is one pass inside the flutes.
    assert_ne!(group(&[shank(4)], &[], &step, Unit::Millimeters)[0].field, Some(STEPDOWN_FIELD));
}

/// The mm value that a sentence number says (`"0.590 in"` is 14.986 mm).
fn said_mm(text: &str) -> Option<f64> {
    let (n, unit) = text.split_once(' ')?;
    let v: f64 = n.parse().ok()?;
    Some(if unit == "in" { v * 25.4 } else { v })
}

/// A maximum that the user is told to stay
/// under never rounds up, a minimum never rounds down, in mm and in inches.
#[test]
fn a_maximum_never_rounds_up_and_a_minimum_never_rounds_down_in_either_unit() {
    for mm in [15.0, 12.7, 3.175, 0.01, 8.001, 34.0, 0.3, 1.0 / 3.0, 25.4, 100.0, 389.667, 0.0004] {
        for unit in [Unit::Millimeters, Unit::Inches] {
            if let Some(max) = said_mm(&at_most(mm, unit)) {
                assert!(max <= mm + 1e-9, "{mm} {unit:?}: at most {max}");
            }
            if let Some(min) = said_mm(&at_least(mm, unit)) {
                assert!(min >= mm - 1e-9, "{mm} {unit:?}: at least {min}");
            }
        }
    }
    assert_eq!(at_most(15.0, Unit::Inches), "0.59 in", "15 mm is 0.5906 in: 0.590 is under it");
    assert_eq!(at_most(15.0, Unit::Millimeters), "15 mm", "an exact number stays exact");
    assert_eq!(at_least(15.0, Unit::Millimeters), "15 mm");
    let step = Named { stepdown: Some(20.0), ..em() };
    let (words, _) = step.ways_out(false, Some(34.0), Unit::Inches);
    assert!(words.contains("at most 0.59 in"), "{words}");
}

/// The flutes and the stepdown.
#[test]
fn the_limits_of_the_sentences_round_down_in_inches() {
    let flute = Warning::FluteShort { at: 1, flute_mm: 15.0, depth_mm: 34.0 };
    assert_eq!(group(&[flute], &[], &em(), Unit::Inches)[0].sentence, "flutes 0.59 in, the cut is 1.339 in deep");
    let deep = Warning::PlungeTooDeep { at: 1, mm: 3.0, limit_mm: 2.0 };
    assert!(group(&[deep], &[], &em(), Unit::Inches)[0].sentence.ends_with("stepdown of 0.078 in"), "{}", group(&[deep], &[], &em(), Unit::Inches)[0].sentence);
}

/// Two hole sizes that print alike in inches
/// are two causes, as they are in millimetres.
#[test]
fn two_hole_sizes_that_print_alike_in_inches_are_two_causes() {
    let hole = |at, hole_mm| Warning::DrillUndersize { at, hole_mm, drill_mm: 5.8 };
    for unit in [Unit::Millimeters, Unit::Inches] {
        assert_eq!(group(&[hole(1, 6.01), hole(2, 6.02)], &[], &em(), unit).len(), 2, "{unit:?}");
    }
}

/// The opened reason keeps the numbers that the user has to
/// stay inside.
#[test]
fn a_clearance_finding_names_its_limit_and_two_that_exclude_each_other_say_so() {
    let under = Warning::FirstTraverseUnderTable { at: 1, height_mm: 400.0, limit_mm: 389.667 };
    let g = &group(&[under], &[], &em(), Unit::Millimeters)[0];
    assert!(g.sentence.contains("400 mm") && g.remedy.contains("389.66 mm or under"), "{} / {}", g.sentence, g.remedy);
    let low = Warning::FirstTraverseLow { at: 1, height_mm: 200.0, top_mm: 235.981, fixture: false, tilted: false, lathe: false };
    let low_only = &group(&[low], &[], &em(), Unit::Millimeters)[0];
    assert!(low_only.remedy.contains("235.99 mm or over"), "{}", low_only.remedy);
    // #9272: on the top, the remedy is a step over it and not the same height.
    let on = Warning::FirstTraverseLow { at: 1, height_mm: 80.0, top_mm: 80.0, fixture: false, tilted: false, lathe: false };
    let g = &group(&[on], &[], &em(), Unit::Millimeters)[0];
    assert!(g.sentence.contains("at 80 mm, on the stock top at 80 mm") && g.remedy.contains("80.01 mm or over"), "{} / {}", g.sentence, g.remedy);
    // #9950: a turning post's first rapid goes to the R plane. The two heights
    // have the unit of the document, and it is a cause of its own.
    let to_r = Warning::FirstTraverseLow { at: 0, height_mm: 20.0, top_mm: 25.0, fixture: true, tilted: false, lathe: true };
    for (unit, height, top, raise) in [(Unit::Millimeters, "at 20 mm", "at 25 mm", "25 mm or over"), (Unit::Inches, "at 0.787 in", "at 0.984 in", "0.985 in or over")] {
        let g = &group(&[to_r], &[], &em(), unit)[0];
        assert!(g.sentence.contains(height) && g.sentence.contains(top), "{}", g.sentence);
        assert!(g.remedy.contains("R plane") && g.remedy.contains(raise), "{}", g.remedy);
    }
    let by_clearance = Warning::FirstTraverseLow { at: 0, height_mm: 20.0, top_mm: 25.0, fixture: true, tilted: false, lathe: false };
    assert_eq!(group(&[by_clearance, to_r], &[], &em(), Unit::Millimeters).len(), 2, "two remedies, two causes");
    let tight = Warning::FirstTraverseUnderTable { at: 2, height_mm: 220.0, limit_mm: 213.064 };
    let both = group(&[low, tight], &[], &em(), Unit::Millimeters);
    assert!(both.iter().all(|g| g.remedy.contains("no clearance height works")), "{:?}", both.iter().map(|g| g.remedy.to_string()).collect::<Vec<_>>());
    let probe = Warning::ProbeSearch { at: 1, mm: 5.0, limit_mm: 2.0 };
    let g = &group(&[probe], &[], &em(), Unit::Millimeters)[0];
    assert!(g.sentence.contains("keep it to 2 mm") && !g.shows_move(), "{}", g.sentence);
}

/// A finding that the check wrote once for the whole path has no
/// move to show; a shank in material has.
#[test]
fn only_a_finding_with_a_move_of_its_own_shows_a_move() {
    let fallback = Warning::StrategyFallback { at: 3, cause: FallbackCause::Adaptive, areas: 1 };
    assert!(!group(&[fallback], &[], &em(), Unit::Millimeters)[0].shows_move());
    assert!(group(&[shank(4)], &[], &em(), Unit::Millimeters)[0].shows_move());
}

/// A finding that main gained after the branch point (#5447): a ramp steeper
/// than the tool's limit. Advisory, with a move of its own; the limit is a
/// maximum and never rounds up.
#[test]
fn a_ramp_over_the_limit_of_the_tool_has_its_sentence_and_does_not_stop_the_post() {
    let steep = Warning::RampTooSteep { at: 3, deg: 14.0, limit_deg: 5.04, mm: 5.0 };
    assert!(!steep.blocks_post());
    let g = &group(&[steep], &[], &em(), Unit::Millimeters)[0];
    assert_eq!(g.sentence, "a ramp goes down at 14 degrees, over the limit of 5 degrees");
    assert!(!g.stops && g.shows_move(), "{g:?}");
}

/// #9729: on a rapid that turns the axis by 180 degrees or more the way out is the
/// clearance. It is a cause of its own beside another contact of the shank.
#[test]
fn a_holder_in_stock_on_a_half_turn_points_to_the_clearance() {
    let list = [shank(4), shank(9), shank(12)];
    let groups = group(&list, &[1, 2], &em(), Unit::Millimeters);
    let told: Vec<_> = groups.iter().map(|g| (g.kind, g.count, g.first, g.field, g.stops)).collect();
    assert_eq!(told, [("shank stock", 1, 4, Some(TOOL_FIELD), true), ("shank stock", 2, 9, Some(CLEARANCE_FIELD), true)]);
    assert_eq!(groups[1].sentence, "the shank or the holder of EM-0600-4FL goes into uncut stock on a half turn or more");
    assert_eq!(groups[1].remedy, "raise the clearance height: the check reads both ways round of the turn");
    assert!(groups[1].shows_move());
}

/// #9729: the row reads the turn from the path. The same findings on another path are told
/// again, although the list of findings is equal.
#[test]
fn the_groups_follow_the_turns_of_the_path() {
    use camcraft_app::cl::{Move, MoveKind, Toolpath as Path};
    use camcraft_app::geometry::Point3;
    let mut state = State::new();
    crate::egui_app::world::seed(&mut state);
    let e = model::find_by_name(&state.world, "Contour1").expect("seed operation");
    let field = |state: &State, to: [f64; 3]| {
        let at = Point3::new(0.0, 0.0, 50.0);
        let turn = |axis| Move { axis: Some(axis), ..Move::new(MoveKind::Rapid, at, at, None) };
        let path = Path::new(vec![turn([1.0, 0.0, 0.0]), turn(to)]);
        e.entity_view(&state.world).set(camcraft_app::schema::Toolpath::new(path, vec![shank(1)]));
        let groups = groups_of(state, "Contour1", &e);
        groups.iter().find(|g| g.kind == "shank stock").and_then(|g| g.field)
    };
    assert_eq!(field(&state, [-1.0, 0.0, 0.0]), Some(CLEARANCE_FIELD), "a half turn");
    assert_eq!(field(&state, [0.0, 0.0, 1.0]), Some(TOOL_FIELD), "90 degrees");
}

/// #9847: a way up that was not read points to what helps, and not to the clearance.
#[test]
fn a_way_up_that_was_not_read_does_not_point_to_the_clearance() {
    use camcraft_app::verify::InTheWay;
    let told = |what, raise_clears| {
        let groups = group(&[Warning::TiltedRetract { at: 3, what, tilt_deg: 120.0, raise_clears }], &[], &em(), Unit::Millimeters);
        (groups[0].remedy.to_string(), groups[0].field)
    };
    for what in [InTheWay::Part, InTheWay::Stock, InTheWay::Fixture] {
        assert_eq!(told(what, true), ("raise the clearance height".to_owned(), Some(CLEARANCE_FIELD)), "{what:?}");
        let turn = "end the operation at a smaller head angle, or turn the part with a table";
        assert_eq!(told(what, false), (turn.to_owned(), None), "{what:?}: near 180 degrees the clearance does not help");
    }
    assert_eq!(told(InTheWay::NotJudged, false), ("check the tool, the part, the stock and the fixtures".to_owned(), None));
    assert_eq!(told(InTheWay::PoseNotRead, false), ("load the machine again, or correct its machine file".to_owned(), None));
    let line = "give the operation a direction that the head reaches with the table at 0";
    assert_eq!(told(InTheWay::LineNotRead, false), (line.to_owned(), None));
}
