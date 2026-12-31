//! #7370: the table of the settings whose levels read along the plan: each
//! listed value, and for each setting a value that is not listed.

use super::*;
use crate::links::Compensation;
use crate::machining2d::{ContourFinish, CornerRelief, CornerReliefKind, RestParams, RestSource};
use crate::operation::{AreaControls, ChainOverride, DoNotTouch, FeatureSel, GeoSel, OpType, Tilt, seed_params};

fn seed(kind: OpType, chosen: Entry3D) -> OpParams {
    let mut p = seed_params(kind.ordinal());
    if let OpParams::Contour { entry, .. } | OpParams::Offset2D { entry, .. } | OpParams::Adaptive2D { entry, .. } | OpParams::Circular { entry, .. } = &mut p {
        *entry = chosen;
    }
    p
}

fn links_of(p: &mut OpParams) -> &mut Links {
    match p {
        OpParams::Contour { links, .. } | OpParams::Offset2D { links, .. } | OpParams::Adaptive2D { links, .. } | OpParams::Circular { links, .. } => links,
        _ => panic!("a kind with links"),
    }
}

/// A named change of one setting.
type Row = (&'static str, fn(&mut OpParams));

/// Each row changes one setting of `base`: `listed` keeps the read along the
/// plan, `refused` gives the read over the box.
fn check(base: &OpParams, listed: &[Row], refused: &[Row]) {
    assert!(reads_along(base, true, ToolKind::EndMill), "the base is listed: {base:?}");
    assert!(crate::operation::stamp_7370::applies(base), "a listed setting has the salt");
    for (rows, want) in [(listed, true), (refused, false)] {
        for (name, set) in rows {
            let mut p = base.clone();
            set(&mut p);
            assert_ne!(&p, base, "{name}: the row changes a setting");
            assert_eq!(reads_along(&p, true, ToolKind::EndMill), want, "{name}: {p:?}");
        }
    }
}

macro_rules! set {
    ($kind:ident, $field:ident, $value:expr) => {
        (stringify!($field = $value), |p| {
            if let OpParams::$kind { $field, .. } = p {
                *$field = $value;
            }
        })
    };
}
macro_rules! link {
    ($($field:ident).+, $value:expr) => {
        (stringify!($($field).+ = $value), |p| links_of(p).$($field).+ = $value)
    };
}

const TILT: Option<Tilt> = Some(Tilt { basis_version: 1, a_deg: 0.0, b_deg: 10.0, origin: [0.0; 3] });

#[test]
fn the_contour_settings_that_read_along_the_plan() {
    for entry in [Entry3D::Ramp, Entry3D::Helix] {
        check(&seed(OpType::Contour, entry), &[
            link!(level, Link::KeepDown), link!(level, Link::Clearance), link!(level, Link::Retract),
            link!(transition, Some(Entry3D::Plunge)), link!(transition, Some(Entry3D::Ramp)), link!(transition, Some(Entry3D::Helix)),
            link!(ramp_angle, 10.0),
            link!(approach.equal_steps, true), link!(approach.overlap, 3.0), link!(approach.ext_in, 2.0),
            link!(approach.lead_out, Some(Lead::None)),
            link!(approach.lead_out, Some(Lead::Linear { length: 4.0 })),
            link!(approach.lead_out, Some(Lead::Arc { radius: 4.0 })),
            link!(approach.lead_out, Some(Lead::Tangential { radius: 4.0 })),
            link!(approach.lead_out, Some(Lead::Perpendicular { length: 4.0 })),
            set!(Contour, side, Side::Outside),
            set!(Contour, lead, Lead::None), set!(Contour, lead, Lead::Perpendicular { length: 3.0 }),
            set!(Contour, climb, false), set!(Contour, helix_radius, 2.5), set!(Contour, stock_to_leave, 1.0), set!(Contour, tolerance, 0.005),
        ], &[
            set!(Contour, entry, Entry3D::Plunge), set!(Contour, entry, Entry3D::Arc),
            link!(transition, Some(Entry3D::Arc)), link!(helix_pitch, 1.0), link!(pass, Link::KeepDown), link!(max_stay_down, 5.0),
            link!(approach.compensation, Compensation::Control), link!(approach.lead_height, 1.0), link!(approach.ext_out, 2.0),
            link!(approach.arc_radius, 2.0), link!(approach.predrilled, true),
            set!(Contour, side, Side::Inside), set!(Contour, tolerance, 0.05),
            set!(Contour, lead, Lead::Arc { radius: 2.0 }), set!(Contour, lead, Lead::Tangential { radius: 2.0 }),
            set!(Contour, floor_stock, 0.5), set!(Contour, tab_count, 3), set!(Contour, blend_turns, true), set!(Contour, tilt, TILT),
            set!(Contour, finish_feed, Some(100.0)),
            ("a finish pass", |p| if let OpParams::Contour { finish, .. } = p { *finish = Some(ContourFinish::DEFAULT) }),
            ("a chain row", |p| if let OpParams::Contour { chain_overrides, .. } = p { chain_overrides.push(chain_row()) }),
            ("a picked start", |p| if let OpParams::Contour { picks, .. } = p { picks.start.push(pick()) }),
        ]);
    }
}

fn pick() -> crate::path_picks::PathPick {
    crate::path_picks::PathPick::xy(crate::geo2d::Point2::new(0.0, 33.0))
}

fn chain_row() -> ChainOverride {
    ChainOverride { entity: "part".into(), chain: crate::geometry::sketch_chains::ChainId(1), side: None, reverse: true }
}

fn relief() -> CornerRelief {
    CornerRelief { kind: CornerReliefKind::Dogbone, ..Default::default() }
}

fn rest_params() -> RestParams {
    RestParams { source: RestSource::default(), previous_tool_diameter: 12.0, previous_corner_radius: 0.0, previous_stock_to_leave: 0.0, allowance: 0.0 }
}

/// The rows that 2D Offset, 2D Adaptive and Circular share.
const LADDER: &[Row] = &[
    link!(level, Link::KeepDown), link!(level, Link::Retract), link!(pass, Link::KeepDown), link!(pass, Link::Clearance),
    link!(transition, Some(Entry3D::Plunge)), link!(transition, Some(Entry3D::Ramp)),
];
const HELIX_TRANSITION: &[Row] = &[link!(transition, Some(Entry3D::Helix))];
const LADDER_REFUSED: &[Row] = &[
    link!(level, Link::Auto), link!(pass, Link::Auto), link!(transition, Some(Entry3D::Arc)), link!(helix_pitch, 1.0),
    link!(max_stay_down, 5.0), link!(approach.equal_steps, true), link!(approach.predrilled, true),
];

#[test]
fn the_offset_adaptive_and_circular_settings_that_read_along_the_plan() {
    for entry in [Entry3D::Ramp, Entry3D::Helix] {
        let base = seed(OpType::Offset2D, entry);
        check(&base, LADDER, LADDER_REFUSED);
        if entry == Entry3D::Ramp {
            check(&base, &[], HELIX_TRANSITION);
        } else {
            check(&base, HELIX_TRANSITION, &[]);
        }
        check(&base, &[], &[
            set!(Offset2D, blend_turns, true),
            set!(Offset2D, entry, Entry3D::Plunge), set!(Offset2D, entry, Entry3D::Arc), set!(Offset2D, blend_radius, Some(1.0)), set!(Offset2D, corner_relief, relief()),
            set!(Offset2D, tilt, TILT), set!(Offset2D, pass_start, PassStart::Outside),
            ("a picked start", |p| if let OpParams::Offset2D { picks, .. } = p { picks.start.push(pick()) }),
        ]);
        let base = seed(OpType::Circular, entry);
        check(&base, LADDER, LADDER_REFUSED);
        check(&base, HELIX_TRANSITION, &[]);
        check(&base, &[], &[
            set!(Circular, entry, Entry3D::Plunge), set!(Circular, entry, Entry3D::Arc), set!(Circular, vault, true),
            set!(Circular, tilt, TILT), set!(Circular, pass_start, PassStart::Inside),
            ("a picked start", |p| if let OpParams::Circular { picks, .. } = p { picks.start.push(pick()) }),
        ]);
    }
    let base = seed(OpType::Adaptive2D, Entry3D::Helix);
    check(&base, LADDER, LADDER_REFUSED);
    check(&base, HELIX_TRANSITION, &[]);
    check(&base, &[], &[
        set!(Adaptive2D, blend_turns, true),
        set!(Adaptive2D, entry, Entry3D::Plunge), set!(Adaptive2D, entry, Entry3D::Arc), set!(Adaptive2D, entry, Entry3D::Ramp),
        set!(Adaptive2D, method, AdaptiveMethod::Trochoidal), set!(Adaptive2D, blend_radius, Some(1.0)), set!(Adaptive2D, corner_relief, relief()),
        set!(Adaptive2D, rest, Some(rest_params())), set!(Adaptive2D, tilt, TILT), set!(Adaptive2D, pass_start, PassStart::Outside),
        ("a picked start", |p| if let OpParams::Adaptive2D { picks, .. } = p { picks.start.push(pick()) }),
    ]);
}

#[test]
fn offset_blend_turns_keeps_the_box_read() {
    check(&seed(OpType::Offset2D, Entry3D::Ramp), &[], &[set!(Offset2D, blend_turns, true)]);
}

#[test]
fn adaptive_blend_turns_keeps_the_box_read() {
    check(&seed(OpType::Adaptive2D, Entry3D::Helix), &[], &[set!(Adaptive2D, blend_turns, true)]);
}

#[test]
fn offset_ramp_with_helix_transition_keeps_the_box_read() {
    check(&seed(OpType::Offset2D, Entry3D::Ramp), &[], &[link!(transition, Some(Entry3D::Helix))]);
}

#[test]
fn nondefault_area_keeps_the_box_read() {
    for (kind, entry) in [
        (OpType::Contour, Entry3D::Ramp),
        (OpType::Offset2D, Entry3D::Ramp),
        (OpType::Adaptive2D, Entry3D::Helix),
        (OpType::Circular, Entry3D::Ramp),
    ] {
        let p = seed(kind, entry);
        assert!(reads_along(&p, true, ToolKind::EndMill));
        assert!(!reads_along(&p, false, ToolKind::EndMill), "{kind:?}: a nondefault area must keep the box read");
        for area in [
            AreaControls { offset: 1.5, ..Default::default() },
            AreaControls {
                do_not_touch: DoNotTouch {
                    clearance: 0.5,
                    picks: vec![GeoSel { entity: "part".into(), feature: FeatureSel::Face(1) }],
                },
                ..Default::default()
            },
        ] {
            assert!(!reads_along(&p, area.is_default(), ToolKind::EndMill), "{kind:?}: {area:?}");
        }
    }
}

#[test]
fn listed_tools_are_flat_and_bull_nose() {
    let p = seed(OpType::Offset2D, Entry3D::Helix);
    assert!(reads_along(&p, true, ToolKind::EndMill));
    assert!(reads_along(&p, true, ToolKind::BullNose));
    assert!(!reads_along(&p, true, ToolKind::BallNose));
    assert!(!reads_along(&p, true, ToolKind::Taper));
}

/// The reviewer compared the box-only generation with main. Keep the full
/// generated path (including notes) and warnings equal to that route for
/// the newly excluded rows, with stock still standing at the box corners.
#[test]
fn the_newly_excluded_rows_keep_the_box_output() {
    use crate::commands::{AddTool, CreateOperation, GenerateOperation, History, ImportModel, SetStock};
    use crate::geometry::cylinder;
    use crate::operation::{Height, SrcRef, collect_job, run_job};
    use crate::schema::{Location, Operation};
    use crate::stock::StockShape;

    let world = crate::world::new_world();
    let mut history = History::default();
    history.execute(&world, ImportModel::from_mesh("part", cylinder(60.0, 36.0, 96)));
    let stock = StockShape::Box { dx: 100.0, dy: 100.0, dz: 47.0 };
    history.execute(&world, SetStock::new(&world, stock, Location::default()).expect("stock"));
    let tool = crate::tools::catalog().into_iter().find(|(n, _)| *n == "EM-0600-4FL").map(|(_, t)| t).expect("tool");
    history.execute(&world, AddTool::new(&world, "T", tool).expect("tool"));

    let mut disc = seed(OpType::Circular, Entry3D::Plunge);
    if let OpParams::Circular { radius, top_z, bottom_z, stepdown, clearance_z, .. } = &mut disc {
        (*radius, *top_z, *bottom_z, *stepdown, *clearance_z) =
            (33.0, Height::fixed(47.0), Height::fixed(44.0), 20.0, Height::fixed(60.0));
    }
    history.execute(&world, CreateOperation::new(&world, "C", "T", SrcRef::Entity("part".into()), disc).expect("clear"));
    history.execute(&world, GenerateOperation::new(&world, "C").expect("generate clear"));

    let part = crate::model::find_by_name(&world, "part").expect("part");
    let features = crate::model::features_of(&world, &part).expect("features");
    let top = features.faces.iter().find(|f| f.normal[2] > 0.99).expect("top face");
    let wall = features.faces.iter().find(|f| f.normal[2].abs() < 0.5).expect("wall");
    let pick = |id| GeoSel { entity: "part".into(), feature: FeatureSel::Face(id) };
    let src = SrcRef::Selection(vec![pick(top.id)]);

    let offset = |blend, transition| {
        let mut p = seed(OpType::Offset2D, Entry3D::Ramp);
        if let OpParams::Offset2D { top_z, bottom_z, stepdown, clearance_z, links, blend_turns, .. } = &mut p {
            (*top_z, *bottom_z, *stepdown, *clearance_z) =
                (Height::fixed(44.0), Height::fixed(40.0), 2.0, Height::fixed(60.0));
            *blend_turns = blend;
            links.transition = transition;
        }
        p
    };
    let mut adaptive = seed(OpType::Adaptive2D, Entry3D::Helix);
    if let OpParams::Adaptive2D { top_z, bottom_z, stepdown, clearance_z, blend_turns, .. } = &mut adaptive {
        (*top_z, *bottom_z, *stepdown, *clearance_z) =
            (Height::fixed(44.0), Height::fixed(40.0), 2.0, Height::fixed(60.0));
        *blend_turns = true;
    }
    let boundary = AreaControls { offset: 0.5, ..Default::default() };
    let protected = AreaControls {
        do_not_touch: DoNotTouch { clearance: 0.5, picks: vec![pick(wall.id)] },
        ..Default::default()
    };
    let base = offset(false, None);
    history.execute(&world, CreateOperation::new(&world, "X", "T", src.clone(), base.clone()).expect("X"));
    let entity = crate::model::find_by_name(&world, "X").expect("X");
    let op = crate::model::operation_of(&world, &entity).expect("operation");
    for (name, params, area) in [
        ("Offset Blend", offset(true, None), AreaControls::default()),
        ("Adaptive Blend", adaptive, AreaControls::default()),
        ("Ramp to Helix", offset(false, Some(Entry3D::Helix)), AreaControls::default()),
        ("Boundary", base.clone(), boundary),
        ("Do not touch", base, protected),
    ] {
        let op = Operation { params, area, ..op.clone() };
        let job = collect_job(&world, &op, "X").expect(name);
        assert_eq!(job.area_is_default, op.area.is_default(), "{name}");
        let mut boxed = collect_job(&world, &op, "X").expect(name);
        boxed.area_is_default = false;
        let expected = run_job(boxed).expect(name);
        let actual = run_job(job).expect(name);
        assert_eq!(actual, expected, "{name}");
    }
}
