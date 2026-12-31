//! #6324: Rotary Flow never offers the post an arc that turns A. The
//! 4th-axis posts write a turning A on straight G0 / G1 moves only and
//! refuse an arc that turns it by name - a G2/G3 carrying a rotary word
//! is not a program the control runs as meant. So the motion that turns
//! A stays straight chords within the chord budget, for every link
//! style, and the band posts on the Tormach 4th axis.
//!
//! Provenance: our own fixture (the rotary suite's laid bar, its two
//! end rings) over our own machine file and post; nothing of
//! vendor binaries.
//!
//! Gate map (M4.4): covers camcraft-motion (rotary_flow_emit, the
//! spiral's helix emission), app::operation (the RotaryFlow arm),
//! app::posting, post::post (tormach.cps turning A).

use flecs_ecs::prelude::World;

use camcraft_app::cl::{Move, MoveKind};
use camcraft_app::commands::{
    CreateOperation, CreateSetup, GenerateOperation, History, SelectPost, SetSetupWcsFromPivot,
};
use camcraft_app::geometry::feature;
use camcraft_app::model;
use camcraft_app::multiaxis::RotaryLinkStyle;
use camcraft_app::operation::{self, FeatureSel, GeoSel, OpParams, OpStatus, SrcRef};
use camcraft_app::posting;
use camcraft_app::schema::PostRef;
use crate::common::rotary_bar::{self, Kind};

/// Every link style the band can ride.
const STYLES: [(&str, RotaryLinkStyle); 3] = [
    ("LIFT", RotaryLinkStyle::Lift),
    ("SPIRAL", RotaryLinkStyle::Spiral),
    ("LAP", RotaryLinkStyle::SpiralLap),
];

/// The flow params of the rotary suite's laid bar at one link style.
fn flow(style: RotaryLinkStyle) -> OpParams {
    let mut p = rotary_bar::params(Kind::Flow);
    if let OpParams::RotaryFlow { link_style, .. } = &mut p {
        *link_style = style;
    }
    p
}

/// The bar's two end rings (x -16 and x 16): the full band over the
/// whole wall, whose shank and neck are revolution cylinders - the
/// helix the spiral's arc fit read before #6324. (The fixture's own
/// neck pair does not wind as a full band: its shoulder ring's chain
/// reads no whole turn, so the spiral falls back to the pass family.)
fn end_rings(world: &World) -> SrcRef {
    let e = model::find_by_name(world, "bar").expect("bar");
    let f = model::features_of(world, &e).expect("features");
    let mut items: Vec<(f64, GeoSel)> = feature::chains(&f)
        .into_iter()
        .filter_map(|c| {
            let pts = feature::chain_points(&f, &c);
            let ring = |s: f64| pts.iter().all(|p| (p[0] - s).abs() < 1e-4);
            let on = pts.len() >= 10 && (ring(-rotary_bar::HALF_L) || ring(rotary_bar::HALF_L));
            on.then(|| (pts[0][0], GeoSel { entity: "bar".into(), feature: FeatureSel::Chain(c.id) }))
        })
        .collect();
    items.sort_by(|a, b| a.0.total_cmp(&b.0));
    assert_eq!(items.len(), 2, "the bar's two end rings");
    SrcRef::Selection(items.into_iter().map(|(_, g)| g).collect())
}

/// The laid bar on the Tormach 770MX + microARC 4 (A about X, stated),
/// with one generated end-ring Rotary Flow op per link style next to
/// the fixture's own Lift op "OP" (it posts too).
fn world() -> World {
    let world = rotary_bar::world_for_stated(Kind::Flow);
    let mut h = History::default();
    for (tag, style) in STYLES {
        let picks = end_rings(&world);
        let op = CreateOperation::new(&world, tag, "BN-0600", picks, flow(style)).expect("create");
        h.execute(&world, op);
        h.execute(&world, GenerateOperation::new(&world, tag).expect("generate"));
        let e = model::find_by_name(&world, tag).expect("op");
        assert_eq!(
            operation::status_of(&world, &e),
            OpStatus::Ok,
            "{tag}: the band generates on the stated A"
        );
    }
    world
}

fn moves(world: &World, tag: &str) -> Vec<Move> {
    let e = model::find_by_name(world, tag).expect("op");
    model::toolpath_of(world, &e).expect("a cached path").path.moves
}

/// Whether the move turns the tool pose (and so the A the post reads
/// off it) from the pose the machine holds when it starts.
fn turns_pose(held: Option<[f64; 3]>, m: &Move) -> bool {
    match (held, m.axis) {
        (Some(a), Some(b)) => a.iter().zip(&b).any(|(p, q)| (p - q).abs() > 1e-9),
        (None, None) => false,
        _ => true,
    }
}

#[test]
fn no_rotary_flow_move_both_carries_an_arc_and_turns_a() {
    let world = world();
    for (tag, _) in STYLES {
        let ms = moves(&world, tag);
        let cuts = ms.iter().filter(|m| m.kind != MoveKind::Rapid).count();
        assert!(cuts > 50, "{tag}: a whole band of contact moves, got {cuts}");
        let mut held = None;
        let mut bad = Vec::new();
        for (i, m) in ms.iter().enumerate() {
            if m.arc.is_some() && turns_pose(held, m) {
                bad.push(i);
            }
            if m.axis.is_some() {
                held = m.axis;
            }
        }
        assert!(
            bad.is_empty(),
            "{tag}: {} of {} moves carry an arc while A turns (first at {:?}) - turning-A motion \
             posts as straight G1 chords only",
            bad.len(),
            ms.len(),
            bad.first()
        );
    }
}

#[test]
fn every_link_style_posts_on_the_tormach_4th_axis() {
    let world = world();
    History::default().execute(
        &world,
        SelectPost::new(&world, PostRef::Named("Tormach PathPilot".into())).expect("post"),
    );
    // #5455: the fixture's A states its line through the work offset
    // origin, so the setup states its WCS origin on the pivot.
    if camcraft_app::setup::names(&world).is_empty() {
        History::default().execute(&world, CreateSetup::new(&world, None, None).expect("setup"));
    }
    let setup = camcraft_app::setup::names(&world).into_iter().next().expect("a setup");
    History::default().execute(&world, SetSetupWcsFromPivot::new(&world, &setup, Some([0.0; 3])).expect("pivot"));
    let out = std::env::temp_dir().join(format!("camcraft_6324_{}.nc", std::process::id()));
    let posted = posting::post_setup(&world, &out);
    let _ = std::fs::remove_file(&out);
    let posted = posted.unwrap_or_else(|e| panic!("the Rotary Flow band must post on the 4th axis: {e}"));
    assert!(posted.ops >= STYLES.len(), "every link style's op posts, got {}", posted.ops);
    for line in posted.program.lines() {
        let words: Vec<&str> = line.split_whitespace().collect();
        let arc = words.iter().any(|w| *w == "G2" || *w == "G3" || *w == "G02" || *w == "G03");
        assert!(
            !(arc && words.iter().any(|w| w.starts_with('A'))),
            "an arc line carries an A word: {line}"
        );
    }
}
