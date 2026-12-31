//! Unit tests of the angle of a helix (#4888, #4889) on the V2 Circular and on
//! both strategies of the V2 Bore: each limit holds for all of them, and a value
//! whose row is hidden neither drives a path nor refuses one.
//! Provenance: our own tests.

use super::bore_v2::{BoreV2Job, HoleFacts, bore_v2};
use super::tests::{band, job, params};
use super::*;
use crate::links::{Link, Links};
use crate::machining2d::{BoreHole, BoreParams, BoreStrategy, PassStart};

/// The three jobs with a helix in material: a hole of 24 mm with a mill of 10 mm that cuts at its centre, and 16 mm for the
/// wall helix at a pitch of 1 mm (3.0 degrees).
#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    Circular,
    Rings,
    Helical,
}
const ENTRY: [Kind; 2] = [Kind::Circular, Kind::Rings];

fn links(edit: impl Fn(&mut Links)) -> Links {
    let mut l = params().links;
    edit(&mut l);
    l
}

fn plan(kind: Kind, entry: Entry3D, links: Links, max_ramp: Option<f64>, clearance: f64) -> Result<Toolpath, String> {
    if kind == Kind::Circular {
        let p = CircularParams { radius: 12.0, entry, helix_radius: 3.0, links, clearance_z: clearance, ..params() };
        return circular_v2(&p, &CircularV2Job { max_ramp, ..job(&[]) }).map_err(|e| e.to_string());
    }
    let helical = kind == Kind::Helical;
    let hole = BoreHole { xy: Point2::new(4.0, -7.0), radius: if helical { 8.0 } else { 12.0 }, top_z: 20.0, floor_z: 0.0, through: false, stepped: false };
    let p = BoreParams {
        holes: vec![hole],
        tool_diameter: 10.0,
        corner_radius: 0.0,
        stock_to_leave: 0.0,
        stepdown: if helical { 1.0 } else { 5.0 },
        through_allowance: 0.0,
        clearance_z: clearance,
        retract_z: None,
        feed: 800.0,
        plunge_feed: 200.0,
        climb: true,
        tolerance: 0.01,
        entry,
        helix_radius: 1.0,
        strategy: if helical { BoreStrategy::Helical { spring_pass: false } } else { BoreStrategy::Rings },
        links,
    };
    let holes = [HoleFacts { stands: 20.0, beside: vec![], open: 0.0 }];
    let job = BoreV2Job { raw_top: 20.0, stock_bottom: 0.0, flute: Some(band("flute", 0.0, 22.0, 5.0)), bands: &[], max_ramp, holes: &holes, obstacles: &[], meshes: &[] };
    bore_v2(&p, PassStart::Auto, &job).map_err(|e| e.to_string())
}

/// The steepest descent of an arc on the path (degrees), and the note that gives the angle.
fn read(path: &Toolpath) -> (f64, String) {
    let slope = |m: &crate::cl::Move| {
        let Some(a) = m.arc else { return 0.0 };
        let (r, sweep) = a.radius_sweep(m.from, m.to);
        (m.from.z - m.to.z).atan2(r * sweep).to_degrees()
    };
    let note = path.notes.iter().find(|n| n.contains("goes down at")).cloned().unwrap_or_default();
    (path.moves.iter().map(slope).fold(0.0, f64::max), note)
}

#[test]
fn the_page_or_the_rule_gives_the_angle_and_the_path_says_which() {
    let get = |kind: Kind, l: Links, limit: Option<f64>| read(&plan(kind, Entry3D::Helix, l, limit, 60.0).unwrap_or_else(|e| panic!("{kind:?}: {e}")));
    let near = |got: f64, want: f64| assert!(got <= want + 0.01 && got > 0.95 * want, "{got} for {want}");
    for (kind, rule, why) in [(Kind::Circular, 3.0, "the default"), (Kind::Rings, 10.0, "the rule for a tool that cuts at its centre")] {
        let (deg, note) = get(kind, links(|_| ()), None);
        near(deg, rule);
        assert!(note.contains(why), "{note}");
        // The limit of the maker lowers the rule, and a larger one changes nothing.
        let (deg, note) = get(kind, links(|_| ()), Some(2.0));
        near(deg, 2.0);
        assert!(note.contains("the limit that the maker of the tool states"), "{note}");
        near(get(kind, links(|_| ()), Some(40.0)).0, rule);
        // Typed: also a number that is the default, and one next to it.
        for typed in [2.9, 3.0, 12.0] {
            let (deg, note) = get(kind, links(|l| l.approach.helix_angle = typed), None);
            near(deg, typed);
            assert!(note.contains("as typed in Helix angle"), "{note}");
        }
        // An Auto level link is one of the 2D Contour: here it is the clearance plane, and it shows no row for an angle.
        for (typed, limit, want) in [(3.0, None, rule), (5.0, None, rule), (45.0, None, rule), (3.0, Some(2.0), 2.0)] {
            near(get(kind, links(|l| (l.level, l.ramp_angle) = (Link::Auto, typed)), limit).0, want);
        }
    }
    let dead = links(|l| l.approach.center_cutting = false);
    assert!(plan(Kind::Rings, Entry3D::Helix, dead, None, 60.0).is_ok_and(|p| read(&p).1.contains("does not cut at its centre")));
}

#[test]
fn each_limit_holds_for_each_helix_in_material() {
    let why = |kind: Kind, entry: Entry3D, l: Links, limit: Option<f64>| plan(kind, entry, l, limit, 60.0).map(|_| ()).expect_err("over the limit");
    for kind in ENTRY {
        for deg in [15.1, 45.0, -1.0, f64::NAN] {
            let e = why(kind, Entry3D::Helix, links(|l| l.approach.helix_angle = deg), None);
            assert!(e.contains("set Helix angle over 0 and up to 15 degrees") || e.contains("angle"), "{kind:?} {deg}: {e}");
        }
        assert!(plan(kind, Entry3D::Helix, links(|l| l.approach.helix_angle = 15.0), None, 60.0).is_ok());
        // A typed angle is not changed without a word: it is refused.
        let e = why(kind, Entry3D::Helix, links(|l| l.approach.helix_angle = 8.0), Some(4.0));
        assert!(e.contains("the maker of this tool allows 4.0. Set Helix angle to that or less"), "{e}");
        assert!(why(kind, Entry3D::Helix, links(|_| ()), Some(0.0)).contains("allows no ramp"));
        assert!(plan(kind, Entry3D::Plunge, links(|_| ()), Some(0.0), 60.0).is_ok(), "a plunge is no ramp");
    }
    // The wall helix: 1 mm on a radius of 3 mm is 3.04 degrees.
    let e = why(Kind::Helical, Entry3D::Plunge, links(|_| ()), Some(2.0));
    assert!(e.contains("a helix of 3.0 deg, steeper than the 2.0 deg that the maker of the tool allows: set the stepdown (the helix pitch) to 0.658 mm or less"), "{e}");
    assert!(plan(Kind::Helical, Entry3D::Plunge, links(|_| ()), Some(3.1), 60.0).is_ok());
    assert!(why(Kind::Helical, Entry3D::Plunge, links(|_| ()), Some(0.0)).contains("allows no ramp"));
}

/// A number that was typed for another entry or link stays stored when its row is hidden.
#[test]
fn a_hidden_row_neither_drives_a_path_nor_refuses_one() {
    type Edit = fn(&mut Links);
    let hidden: [(&str, Edit); 4] = [
        ("Max ramp angle of a Ramp transition", |l| l.ramp_angle = 45.0),
        ("the fields of a Ramp entry", |l| (l.approach.ramp_angle, l.approach.ramp_max_len, l.approach.ramp_to_depth) = (30.0, 4.0, true)),
        ("the fields of an Arc entry", |l| (l.approach.arc_radius, l.approach.arc_sweep) = (3.0, 45.0)),
        ("the pitch of a Helix transition", |l| l.helix_pitch = 2.0),
    ];
    for (kind, entry) in [(Kind::Circular, Entry3D::Helix), (Kind::Circular, Entry3D::Plunge), (Kind::Rings, Entry3D::Helix), (Kind::Rings, Entry3D::Plunge), (Kind::Helical, Entry3D::Plunge)] {
        let plain = plan(kind, entry, links(|_| ()), None, 60.0).expect("plain");
        let same = |what: &str, edit: Edit| {
            let path = plan(kind, entry, links(edit), None, 60.0).unwrap_or_else(|e| panic!("{kind:?} {entry:?}, {what}: {e}"));
            assert_eq!(path.moves, plain.moves, "{kind:?} {entry:?}, {what}");
            path
        };
        for (what, edit) in hidden {
            let path = same(what, edit);
            assert_eq!(what.starts_with("Max ramp"), path.notes.iter().any(|n| n.contains("the ramp angle of the level links")), "{:?}", path.notes);
        }
        if entry == Entry3D::Plunge {
            same("the fields of a Helix entry", |l| (l.approach.helix_angle, l.approach.helix_pitch, l.approach.helix_min_radius, l.approach.helix_cw) = (45.0, 1.0, 1.0, true));
        }
    }
    // The rows that are shown are read, or refused.
    assert!(plan(Kind::Rings, Entry3D::Helix, links(|l| l.approach.helix_pitch = 1.0), None, 60.0).is_err());
    assert!(plan(Kind::Rings, Entry3D::Helix, links(|l| (l.transition, l.helix_pitch) = (Some(Entry3D::Helix), 1.0)), None, 60.0).is_err());
}

/// Whole half turns end on the floor, so a helix starts up to half a pitch higher: never over the clearance plane.
#[test]
fn no_helix_starts_over_the_clearance_plane() {
    for kind in [Kind::Circular, Kind::Rings, Kind::Helical] {
        let entry = if kind == Kind::Helical { Entry3D::Plunge } else { Entry3D::Helix };
        for over in [0.001, 0.05, 0.3, 0.6, 1.0, 2.5] {
            for centre in [true, false] {
                let l = links(|l| l.approach.center_cutting = centre);
                let path = plan(kind, entry, l, None, 20.0 + over).unwrap_or_else(|e| panic!("{kind:?} {over}: {e}"));
                let high = path.moves.iter().map(|m| m.from.z.max(m.to.z)).fold(f64::MIN, f64::max);
                assert!(high <= 20.0 + over + 1e-6, "{kind:?}: Z{high} over the clearance plane at Z{}", 20.0 + over);
            }
        }
        let path = plan(kind, entry, links(|l| l.approach.helix_angle = 12.0), None, 20.3).expect("low");
        assert!(kind == Kind::Helical || path.notes.iter().any(|n| n.contains("starts under the clearance plane") && n.contains("goes down at") && n.contains("and not 12.00")), "{:?}", path.notes);
    }
}

/// An angle whose half turns fit the height to within the rounding: the count here and the count of the helix are the same.
#[test]
fn a_height_of_whole_half_turns_stays_under_the_clearance_plane() {
    for kind in ENTRY {
        let get = |deg: f64| plan(kind, Entry3D::Helix, links(|l| l.approach.helix_angle = deg), None, 20.1).unwrap_or_else(|e| panic!("{kind:?} {deg}: {e}"));
        let round = get(3.0).moves.iter().filter(|m| m.to.z < m.from.z).find_map(|m| m.arc.map(|a| std::f64::consts::PI * a.radius_sweep(m.from, m.to).0)).expect("a helix");
        for n in 2..9 {
            for hair in [-1e-8, -5e-10, -1e-12, 0.0, 1e-12, 5e-10, 9e-10, 2e-9, 1e-8] {
                // The first level is at Z15 and the helix starts at the clearance plane.
                let deg = (5.1 / (f64::from(n) + hair) / round).atan().to_degrees();
                if deg > 15.0 {
                    continue;
                }
                let high = get(deg).moves.iter().map(|m| m.from.z.max(m.to.z)).fold(f64::MIN, f64::max);
                assert!(high <= 20.1 + 1e-6, "{kind:?}: {n} half turns {hair:e}: Z{high}");
            }
        }
    }
}
