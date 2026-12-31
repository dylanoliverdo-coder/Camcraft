//! The table of the operation page: the order of the set, one control for
//! each field of the draft, and rows on the page for the controls it names.
//! Gate map: covers ui::egui_app::op_page (table, bodies, summary).
//! Provenance: our own tests; no vendor material.

use camcraft_app::operation::{OpParams, OpType, seed_params};

use super::{ChangedField, Field, GroupId, PAGES, page_of};

/// A kind leaves groups out; it never moves one or adds a second name.
#[test]
fn the_groups_of_each_kind_keep_the_order_of_its_technology() {
    for page in PAGES {
        let mut places = page.groups.iter().map(|g| page.set.iter().position(|id| *id == g.id));
        let first = places.next().flatten();
        assert!(first.is_some(), "{:?} has groups of its set", page.kind);
        assert_eq!(page.in_order().count(), page.groups.len(), "{:?}: each group is in the set", page.kind);
        places.try_fold(first, |last, at| (at.is_some() && at > last).then_some(at)).unwrap_or_else(|| panic!("{:?}: order", page.kind));
    }
}

/// Each name is on one kind once, so `page_of` cannot miss the second one.
#[test]
fn a_kind_has_one_page() {
    for (i, page) in PAGES.iter().enumerate() {
        assert!(PAGES[i + 1..].iter().all(|p| p.kind != page.kind), "{:?}", page.kind);
    }
}

/// The fields of a Contour. No rest pattern: a new field does not compile
/// until the table has a control for it.
fn contour_fields() -> Vec<&'static str> {
    let OpParams::Contour {
        floor_stock: _,
        stock_to_leave: _,
        clearance_z: _,
        retract_z: _,
        top_z: _,
        bottom_z: _,
        stepdown: _,
        feed: _,
        plunge_feed: _,
        climb: _,
        side: _,
        lead: _,
        tolerance: _,
        tab_count: _,
        tab_width: _,
        tab_height: _,
        entry: _,
        helix_radius: _,
        blend_turns: _,
        blend_radius: _,
        links: _,
        tilt: _,
        chain_overrides: _,
        finish: _,
        finish_feed: _,
        picks: _,
    } = seed_params(OpType::Contour.ordinal())
    else {
        panic!("the seed of a Contour is a Contour");
    };
    vec![
        "floor_stock", "stock_to_leave", "clearance_z", "retract_z", "top_z", "bottom_z", "stepdown", "feed", "plunge_feed", "climb", "side",
        "lead", "tolerance", "tab_count", "tab_width", "tab_height", "entry", "helix_radius", "blend_turns", "blend_radius", "links", "tilt",
        "chain_overrides", "finish", "finish_feed", "picks",
    ]
}

/// Each field of `kind` (and each name the file writes under `tag`) has a
/// control on its page, and so do the fields that are no parameter.
fn each_field_has_a_control(kind: OpType, tag: &str, names: &[&str]) {
    let page = page_of(kind).expect("the page");
    for name in names {
        assert!(page.control(ChangedField::Param(name)).is_some(), "{kind:?}: {name} has no control in the table");
    }
    // The names that the file and MCP write, also the ones that the domain
    // keeps in one struct.
    let json = camcraft_app::project::params_to_json(&seed_params(kind.ordinal()));
    let fields = json.get(tag).and_then(|v| v.as_object()).expect("the tagged object");
    for name in fields.keys() {
        assert!(page.control(ChangedField::Param(name)).is_some(), "{kind:?}: {name} has no control in the table");
    }
    for own in [Field::Tool, Field::Coolant, Field::Spindle, Field::Source, Field::Area] {
        assert!(page.control(ChangedField::Own(own)).is_some(), "{kind:?}: {own:?}");
    }
}

#[test]
fn each_field_of_the_draft_has_a_control() {
    each_field_has_a_control(OpType::Contour, "contour", &contour_fields());
}

/// Flow slice 13: the fields of a Face, with no rest pattern.
#[test]
fn each_field_of_a_face_has_a_control() {
    let OpParams::Face {
        stepover: _,
        clearance_z: _,
        cut_z: _,
        floor_stock: _,
        top_z: _,
        stepdown: _,
        feed: _,
        plunge_feed: _,
        climb: _,
        blend_turns: _,
        blend_radius: _,
        holes: _,
        tilt: _,
        picks: _,
    } = seed_params(OpType::Face.ordinal())
    else {
        panic!("the seed of a Face is a Face");
    };
    let names = [
        "stepover", "clearance_z", "cut_z", "floor_stock", "top_z", "stepdown", "feed", "plunge_feed", "climb", "blend_turns", "blend_radius", "holes",
        "tilt", "picks",
    ];
    each_field_has_a_control(OpType::Face, "face", &names);
    let page = page_of(OpType::Face).expect("the Face page");
    let at = |path| page.control(ChangedField::Param(path)).map(|(g, c)| (g.id, c.label));
    assert_eq!(at("equal_steps"), Some((GroupId::Heights, "Equal depth steps")), "the levels are Heights rows");
    assert_eq!(at("picks.start"), Some((GroupId::Geometry, "Start")), "the start sits on Geometry (no Entry and exit group)");
    assert!(page.group(super::SEC_LEADS).is_none() && page.group(super::SEC_ACCURACY).is_none());
}

/// The longest path wins: the compensation is a part of `links`, and its row
/// is in another group.
#[test]
fn a_part_of_a_field_finds_its_own_row() {
    let page = page_of(OpType::Contour).expect("the Contour page");
    let at = |path| page.control(ChangedField::Param(path)).map(|(g, c)| (g.id, c.label));
    assert_eq!(at("links.approach.compensation"), Some((GroupId::Accuracy, "Compensation")));
    assert_eq!(at("links.approach.ramp_feed"), Some((GroupId::Leads, "Linking")));
    assert_eq!(at("bottom_z.offset"), Some((GroupId::Heights, "Bottom")));
    assert_eq!(at("feed"), Some((GroupId::Tool, "Feed")));
    assert_eq!(at("feed_of_nothing"), None, "a longer name is not a part");
}

/// Flow slice 14: the fields of a 2D Pocket, with no rest pattern.
#[test]
fn each_field_of_a_pocket_has_a_control() {
    let OpParams::Pocket {
        links: _,
        stepover: _,
        stock_to_leave: _,
        clearance_z: _,
        retract_z: _,
        top_z: _,
        bottom_z: _,
        stepdown: _,
        feed: _,
        plunge_feed: _,
        climb: _,
        strategy: _,
        entry: _,
        helix_radius: _,
        optimal_load: _,
        blend_turns: _,
        blend_radius: _,
        rest: _,
        corner_relief: _,
        tilt: _,
        pass_start: _,
        picks: _,
        floor_stock: _,
    } = seed_params(OpType::Pocket.ordinal())
    else {
        panic!("the seed of a Pocket is a Pocket");
    };
    let names = [
        "links", "stepover", "stock_to_leave", "clearance_z", "retract_z", "top_z", "bottom_z", "stepdown", "feed", "plunge_feed", "climb", "strategy",
        "entry", "helix_radius", "optimal_load", "blend_turns", "blend_radius", "rest", "corner_relief", "tilt", "pass_start", "picks", "floor_stock",
    ];
    each_field_has_a_control(OpType::Pocket, "pocket", &names);
    let page = page_of(OpType::Pocket).expect("the Pocket page");
    let at = |path| page.control(ChangedField::Param(path)).map(|(g, c)| (g.id, c.label));
    assert_eq!(at("links.approach.predrilled"), Some((GroupId::Leads, "Linking")), "the approach is an entry choice");
    assert_eq!(at("rest"), Some((GroupId::Passes, "Rest machining")));
    assert!(page.group(super::SEC_ACCURACY).is_none(), "the Pocket has no accuracy rows");
    assert_eq!(GroupId::Leads.title(), "Entry and exit", "O8: the fifth group's name");
}

/// Flow slice 15: the fields of a Drill, with no rest pattern.
#[test]
fn each_field_of_a_drill_has_a_control() {
    let OpParams::Drill {
        clearance_z: _,
        retract_z: _,
        top_z: _,
        bottom_z: _,
        cycle: _,
        peck: _,
        deep_peck: _,
        dwell: _,
        feed: _,
        plunge_feed: _,
        holes: _,
        cross: _,
        break_through: _,
        break_through_from: _,
        picks: _,
    } = seed_params(OpType::Drill.ordinal())
    else {
        panic!("the seed of a Drill is a Drill");
    };
    let names = [
        "clearance_z", "retract_z", "top_z", "bottom_z", "cycle", "peck", "deep_peck", "dwell", "feed", "plunge_feed", "holes", "cross", "break_through",
        "break_through_from", "picks",
    ];
    each_field_has_a_control(OpType::Drill, "drill", &names);
    let page = page_of(OpType::Drill).expect("the Drill page");
    let at = |path| page.control(ChangedField::Param(path)).map(|(g, c)| (g.id, c.label));
    assert_eq!(at("picks.start"), Some((GroupId::Geometry, "Start")), "the first hole sits on Geometry");
    assert_eq!(at("cycle"), Some((GroupId::Passes, "Cycle")));
    assert!(page.group(super::SEC_LEADS).is_none() && page.group(super::SEC_ACCURACY).is_none());
}

/// Flow slice 16: the fields of a 2D Adaptive, with no rest pattern.
#[test]
fn each_field_of_an_adaptive_has_a_control() {
    let OpParams::Adaptive2D {
        links: _,
        stepover: _,
        stock_to_leave: _,
        clearance_z: _,
        retract_z: _,
        top_z: _,
        bottom_z: _,
        stepdown: _,
        feed: _,
        plunge_feed: _,
        climb: _,
        entry: _,
        helix_radius: _,
        optimal_load: _,
        method: _,
        troch: _,
        blend_turns: _,
        blend_radius: _,
        rest: _,
        corner_relief: _,
        tilt: _,
        pass_start: _,
        picks: _,
    } = seed_params(OpType::Adaptive2D.ordinal())
    else {
        panic!("the seed of a 2D Adaptive is a 2D Adaptive");
    };
    let names = [
        "links", "stepover", "stock_to_leave", "clearance_z", "retract_z", "top_z", "bottom_z", "stepdown", "feed", "plunge_feed", "climb", "entry",
        "helix_radius", "optimal_load", "method", "troch", "blend_turns", "blend_radius", "rest", "corner_relief", "tilt", "pass_start", "picks",
    ];
    each_field_has_a_control(OpType::Adaptive2D, "adaptive2_d", &names);
    let page = page_of(OpType::Adaptive2D).expect("the 2D Adaptive page");
    let at = |path| page.control(ChangedField::Param(path)).map(|(g, c)| (g.id, c.label));
    assert_eq!(at("troch.return_feed"), Some((GroupId::Tool, "Return feed")), "the return feed is a feed");
    assert_eq!(at("picks.start"), Some((GroupId::Leads, "Start")), "the entry point sits in Entry and exit");
}

// The kinds after the 2D Adaptive (flow slices 17 and 18; the 400-line law).
#[path = "table_tests_kinds.rs"]
mod kinds;
