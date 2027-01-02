//! #9219: Offset rings with Blend turns. A level-change drop must not
//! rapid through stock the fillets left standing. The rapid stops at the
//! plunge height over that stock, and the rest of the drop is a feed.
//! Blend off is the control: the same job posts with no rapid in stock.
//! A tool that is not centre-cutting never gets that feed: a helix or a
//! ramp from over the stock, or the refusal by name.
//!
//! Gate map (#9219): covers camcraft_motion::machining2d (pocket,
//! pocket_emit, start_plane, descent, ladder_links, fillet).

use camcraft_motion::approach::CENTER_CUT_REFUSAL;
use camcraft_motion::cl::{MoveKind, Toolpath};
use camcraft_motion::entry::Entry3D;
use camcraft_motion::feed_start::FeedStart;
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::geometry::{Point3, cube};
use camcraft_motion::links::{Link, Links};
use camcraft_motion::machining2d::{BLEND_REST_FEED, PocketParams, PocketStrategy, pocket, pocket_avoid};
use camcraft_motion::verify::{AvoidItem, AvoidSpec, Cutter, Mode, ThinStock, ToolGeom, VerifyContext, Warning, verify};

const TOOL_D: f64 = 6.0;
const TOP: f64 = 25.0;
const BOTTOM: f64 = 15.0;
const CLEAR: f64 = 35.0;
const HOP: f64 = 27.0;
const STEP: f64 = 3.0;

fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Loop {
    Loop::new(vec![
        Point2::new(x0, y0),
        Point2::new(x1, y0),
        Point2::new(x1, y1),
        Point2::new(x0, y1),
    ])
    .unwrap()
}

/// The reported pocket: 30 x 22 with a 7 x 8 island, stock top Z25.
fn issue_pocket() -> Region {
    Region::new(vec![
        rect(-15.0, -11.0, 15.0, 11.0),
        rect(-3.5, -4.0, 3.5, 4.0),
    ])
    .unwrap()
}

fn params(blend: bool) -> PocketParams {
    let mut links = Links::PLANAR;
    links.level = Link::Retract;
    links.pass = Link::Retract;
    links.transition = Some(Entry3D::Arc);
    links.approach.plunge_height = 2.0;
    links.approach.center_cutting = true;
    PocketParams {
        links,
        tool_diameter: TOOL_D,
        stepover: TOOL_D * 0.4,
        stock_to_leave: 0.0,
        clearance_z: CLEAR,
        retract_z: Some(HOP),
        top_z: TOP,
        bottom_z: BOTTOM,
        stepdown: STEP,
        feed: 1000.0,
        plunge_feed: 300.0,
        climb: true,
        strategy: PocketStrategy::OffsetRings,
        entry: Entry3D::Plunge,
        helix_radius: 1.5,
        optimal_load: 0.4,
        blend_turns: blend,
        blend_radius: None,
    }
}

fn plan(region: &Region, blend: bool) -> Toolpath {
    pocket(region, &params(blend)).unwrap_or_else(|e| panic!("blend={blend}: {e}"))
}

fn tool() -> ToolGeom {
    let r = TOOL_D * 0.5;
    ToolGeom {
        radius: r,
        nose_radius: 0.0,
        flute_len: 20.0,
        shank_radius: r,
        shank_len: 30.0,
        holder_radius: 20.0,
        holder_len: 40.0,
    }
}

/// The verifier with the plunge laws on: the depth of a plunge against the
/// stepdown, and the feed of a tool that is not centre-cutting into the box.
fn check(path: &Toolpath, region: &Region, center_cutting: bool) -> Vec<Warning> {
    let block = cube(Point3::new(-15.0, -11.0, 0.0), Point3::new(15.0, 11.0, TOP));
    let tool = tool();
    let cx = VerifyContext {
        region,
        stock: None,
        model: None,
        tool: &tool,
        cutter: None,
        mode: Mode::Area,
        stock_top_z: TOP,
        clearance_z: CLEAR,
        stock_to_leave: 0.0,
        gouge_tol: 0.01,
        z_tol: 1e-6,
        finish_tol: None,
        fixtures: &[],
        spindle: None,
        plunge_stepdown: Some(STEP),
        thin_stock: Some(ThinStock { facets: &block.facets, missed: None, center_cutting }),
        ..Default::default()
    };
    verify(path, &cx)
}

fn rapid_stock(path: &Toolpath, region: &Region) -> Vec<usize> {
    check(path, region, true)
        .into_iter()
        .filter_map(|w| match w {
            Warning::RapidInStock { at } => Some(at),
            _ => None,
        })
        .collect()
}

fn vertical_downs(path: &Toolpath) -> Vec<(usize, MoveKind, f64, f64, f64, f64)> {
    path.moves
        .iter()
        .enumerate()
        .filter(|(_, m)| {
            (m.from.x - m.to.x).abs() < 1e-6
                && (m.from.y - m.to.y).abs() < 1e-6
                && m.to.z < m.from.z - 1e-6
        })
        .map(|(i, m)| (i, m.kind, m.to.x, m.to.y, m.from.z, m.to.z))
        .collect()
}

#[test]
fn offset_rings_blend_level_drop_does_not_rapid_through_standing_stock() {
    let region = issue_pocket();
    let sharp = plan(&region, false);
    let sharp_hits = rapid_stock(&sharp, &region);
    assert!(
        sharp_hits.is_empty(),
        "blend off is the control: rapid in stock at {sharp_hits:?}, downs {:?}",
        vertical_downs(&sharp)
    );
    let blended = plan(&region, true);
    let hits = rapid_stock(&blended, &region);
    assert!(
        hits.is_empty(),
        "blend on rapids through stock the fillets left (#9219): moves {hits:?}, downs {:?}",
        vertical_downs(&blended)
    );
}

/// Every entry, transition, load and direction of the reported pocket and
/// of the plain rectangle, Blend turns on.
fn sweep(center_cutting: bool, feed_start: FeedStart, mut each: impl FnMut(&str, &Region, &PocketParams)) {
    let plain = Region::new(vec![rect(-15.0, -11.0, 15.0, 11.0)]).unwrap();
    for (name, region) in [("island", issue_pocket()), ("plain", plain)] {
        for load in [0.2, 0.3, 0.4, 0.5] {
            for entry in [Entry3D::Plunge, Entry3D::Helix, Entry3D::Ramp, Entry3D::Arc] {
                for transition in [Entry3D::Arc, Entry3D::Helix, Entry3D::Ramp] {
                    for climb in [true, false] {
                        let mut p = params(true);
                        (p.stepover, p.optimal_load, p.entry, p.climb) = (TOOL_D * load, load, entry, climb);
                        p.links.transition = Some(transition);
                        p.links.approach.center_cutting = center_cutting;
                        p.links.approach.feed_start = feed_start;
                        let job = format!("{name} load {load} {entry:?} {transition:?} climb {climb} {feed_start:?}");
                        each(&job, &region, &p);
                    }
                }
            }
        }
    }
}

/// The issue's job is one bite deeper than the stepdown, and the verifier
/// says so: a recorded choice, not a silent one.
#[test]
fn the_deep_bite_of_the_level_drop_is_named() {
    let region = issue_pocket();
    let path = plan(&region, true);
    let deep: Vec<f64> = check(&path, &region, true)
        .into_iter()
        .filter_map(|w| match w {
            Warning::PlungeTooDeep { mm, limit_mm, .. } if limit_mm == STEP => Some(mm),
            _ => None,
        })
        .collect();
    assert!(deep.len() == 1 && (deep[0] - 9.0).abs() < 1e-6, "{deep:?}, downs {:?}", vertical_downs(&path));
}

/// The path note that a tilted plane refuses reads the stock under a feed.
/// It stands on each path where the verifier finds a bite deeper than the
/// stepdown, and on no other path. Blend turns off never has it.
#[test]
fn the_note_of_a_feed_through_the_rest_follows_the_bite() {
    let (mut named, mut quiet, mut always) = (0, 0, 0);
    for (height, feed_start) in [(1.0, FeedStart::Auto), (2.0, FeedStart::Auto), (2.0, FeedStart::AboveMaterial(1.0)), (2.0, FeedStart::AboveMaterial(6.0))] {
        sweep(true, feed_start, |job, region, p| {
            let mut p = *p;
            p.links.approach.plunge_height = height;
            let path = pocket(region, &p).unwrap_or_else(|e| panic!("{job}: {e}"));
            let deep = check(&path, region, true).iter().any(|w| matches!(w, Warning::PlungeTooDeep { .. }));
            let note = path.notes.iter().any(|n| n.starts_with(BLEND_REST_FEED));
            // 6 mm over the floor, a rapid can end over the rest: that feed was
            // always a feed, so it has no note, however deep it is.
            let was_a_feed = deep && !note && feed_start == FeedStart::AboveMaterial(6.0);
            always += usize::from(was_a_feed);
            assert!(note == deep || was_a_feed, "{job} plunge height {height}: {:?}", path.notes);
            if note { named += 1 } else { quiet += 1 }
            p.blend_turns = false;
            let sharp = pocket(region, &p).unwrap_or_else(|e| panic!("{job}, blend off: {e}"));
            assert!(!sharp.notes.iter().any(|n| n.starts_with(BLEND_REST_FEED)), "{job}, blend off");
        });
    }
    assert!(named > 40 && quiet > 600 && always > 0, "{named} named, {quiet} quiet, {always} always a feed");
}

/// The rest can end exactly at the planned stop, where the descent that does
/// not read it goes down on a slope. The straight feed in its place is new
/// and two stepdowns deep, so it has the note (review of `6db8984bd8`).
#[test]
fn a_new_straight_feed_is_named_where_the_rest_ends_at_the_stop() {
    let region = Region::new(vec![rect(-21.089, -17.045, 21.089, 17.045), rect(-3.643, -6.377, 3.643, 6.377)]).unwrap();
    let mut p = params(true);
    (p.tool_diameter, p.stepover, p.optimal_load, p.stepdown) = (8.0, 4.0, 0.5, 1.0);
    (p.entry, p.helix_radius) = (Entry3D::Ramp, 2.0);
    let path = pocket(&region, &p).unwrap();
    let note = path.notes.iter().find(|n| n.starts_with(BLEND_REST_FEED));
    assert!(note.is_some_and(|n| n.contains("2.000 mm of stock")), "{:?}", path.notes);
    p.blend_turns = false;
    let sharp = pocket(&region, &p).unwrap();
    assert!(!sharp.notes.iter().any(|n| n.starts_with(BLEND_REST_FEED)), "blend off");
}

/// No rapid ends in the rest, whichever feed start is stated, and no job
/// that planned is refused for it.
#[test]
fn every_entry_and_feed_start_stops_its_rapid_over_the_rest() {
    for feed_start in [FeedStart::Auto, FeedStart::AboveMaterial(2.0), FeedStart::AbsoluteZ(TOP + 1.0)] {
        sweep(true, feed_start, |job, region, p| {
            let path = pocket(region, p).unwrap_or_else(|e| panic!("{job}: {e}"));
            assert_eq!(rapid_stock(&path, region), Vec::<usize>::new(), "{job}");
        });
    }
}

/// The feed that replaced the rapid asks the centre-cutting law in the
/// generator: no straight feed into the rest, in each frame the path is
/// posed in.
#[test]
fn a_tool_that_is_not_centre_cutting_never_feeds_straight_into_the_rest() {
    let (mut planned, mut refused) = (0, 0);
    sweep(false, FeedStart::Auto, |job, region, p| match pocket(region, p).map_err(|e| e.to_string()) {
        Ok(path) => {
            planned += 1;
            let bad: Vec<Warning> = check(&path, region, false)
                .into_iter()
                .filter(|w| matches!(w, Warning::CenterCutPlunge { .. } | Warning::RapidInStock { .. }))
                .collect();
            assert!(bad.is_empty(), "{job}: {bad:?}");
        }
        Err(e) => {
            refused += 1;
            assert!(e.contains(CENTER_CUT_REFUSAL), "{job}: {e}");
        }
    });
    assert!(planned > 180 && planned + refused == 192, "{planned} planned, {refused} refused");
}

/// A pocket with a "Do not touch" item plans level by level on its own
/// walk; its corners stand after a fillet too. A plunge of one level with
/// only the rim over stock is not counted: it is the same with Blend turns
/// off (law (d4) holds it, #9159).
#[test]
fn a_do_not_touch_pocket_reads_the_blend_rest() {
    let clamp = cube(Point3::new(40.0, -3.0, 0.0), Point3::new(46.0, 3.0, 20.0));
    let item = AvoidItem { label: "clamp".into(), tris: clamp.facets.to_vec(), edges: vec![] };
    let spec = AvoidSpec { items: vec![item], cutter: Cutter::flat(&tool()), clearance: 0.2 };
    for center_cutting in [true, false] {
        sweep(center_cutting, FeedStart::Auto, |job, region, p| match pocket_avoid(region, p, &spec) {
            Ok(path) => {
                let bad = |w: &Warning| match w {
                    Warning::RapidInStock { .. } => true,
                    Warning::CenterCutPlunge { at } => path.moves[*at].from.z - path.moves[*at].to.z > STEP + 2.0 + 1e-6,
                    _ => false,
                };
                let bad: Vec<Warning> = check(&path, region, center_cutting).into_iter().filter(bad).collect();
                assert!(bad.is_empty(), "{job} centre-cutting {center_cutting}: {bad:?}");
            }
            Err(e) => assert!(!center_cutting && e.to_string().contains(CENTER_CUT_REFUSAL), "{job}: {e}"),
        });
    }
}
