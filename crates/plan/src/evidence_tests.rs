//! Process evidence regressions. Provenance: synthetic options review controls.
use super::*;

#[test]
fn names_alone_never_authorize_a_load() {
    let mut j = complete(job());
    j.sides[0].grip = Some("unknown grip recorded".into());
    let g = Graph::build(j, policy()).unwrap();
    assert_eq!(
        g.why_not(State::default(), Side(0)).unwrap()["status"],
        "not known"
    );
}
#[test]
fn holder_names_are_not_geometry() {
    let mut j = complete(job());
    j.tools[2].holder = Some("none".into());
    let g = Graph::build(j, policy()).unwrap();
    let s = State::default().advance(Side(1)).advance(Feature(2));
    assert_eq!(g.why_not(s, Tool(2)).unwrap()["status"], "not known");
}
#[test]
fn absent_outline_corner_cannot_fit() {
    let mut j = complete(job());
    j.features[2].kind = "outline".into();
    j.features[2].corner_mm = None;
    let g = Graph::build(j, policy()).unwrap();
    let s = State::default().advance(Side(1)).advance(Feature(2));
    assert_eq!(g.why_not(s, Tool(3)).unwrap()["status"], "not known");
}
#[test]
fn missing_exit_clearance_cannot_fit() {
    let mut j = complete(job());
    j.features[0].through_clearance_mm = None;
    j.features[0].blind = false;
    let g = Graph::build(j, policy()).unwrap();
    assert_eq!(
        g.why_not(State::default().advance(Side(0)), Feature(0))
            .unwrap()["status"],
        "not known"
    );
}
#[test]
fn mixed_unit_epsilon_disagreement_rejected() {
    let r:crate::HoleRules=serde_json::from_value(json!({"schema":"hole-rules/1","source":"synthetic","nominal_is_limit":false,"priority":["explicit_limits","general_tolerance","unknown"],"tool_rounding_units":0.5,"no_print_note":"synthetic","axis_line_epsilon_mm":0.001,"axis_line_epsilon_in":0.001})).unwrap();
    assert!(r.validate().is_err());
}

use crate::coverage::{Surface::*, Work};
#[test]
fn cycle_must_cover_every_hole_and_every_station() {
    let mut w = Work {
        pieces: vec![],
        feeds: vec![],
        radius: 2.,
        flute: 8.,
        tolerance: 0.001,
    };
    for x in [0., 10.] {
        w.pieces.push(Hole {
            xy: [x, 0.],
            bottom: -5.,
            top: 0.,
            diameter: 4.,
        });
        w.feeds.push([[x, 0., 1.], [x, 0., -5.]]);
    }
    assert!(w.measure().unwrap().covered);
    w.feeds.push([[30., 0., 2.], [30., 0., -5.]]);
    let r = w.measure().unwrap();
    assert!(r.contact && !r.covered && r.unmatched_stations == 1);
    w.feeds.truncate(1);
    let r = w.measure().unwrap();
    assert!(r.contact && !r.covered && r.pieces_covered == 1);
}
#[test]
fn floor_wall_and_stock_passes_are_one_job() {
    let mut w = Work {
        pieces: vec![
            Floor {
                z: 0.,
                stock_top: Some(5.),
                loops: vec![vec![[0., 0.], [10., 0.], [10., 4.], [0., 4.]]],
            },
            Wall {
                start: [0., 0.],
                end: [10., 0.],
                bottom: 0.,
                top: 4.,
            },
        ],
        feeds: vec![[[0., 1., 2.], [10., 1., 2.]]],
        radius: 1.,
        flute: 2.,
        tolerance: 0.001,
    };
    let r = w.measure().unwrap();
    assert!(r.contact && !r.covered && r.pieces_covered == 0);
    w.feeds.push([[0., 1., 0.], [10., 1., 0.]]);
    let r = w.measure().unwrap();
    assert!(!r.covered && r.pieces_covered == 1);
    w.feeds.push([[0., 3., 0.], [10., 3., 0.]]);
    assert!(w.measure().unwrap().covered);
    w.feeds[1][1][0] = 8.;
    assert!(!w.measure().unwrap().covered);
}
#[test]
fn stock_face_is_contact_until_floor_reached() {
    let mut w = Work {
        pieces: vec![Floor {
            z: 0.,
            stock_top: Some(5.),
            loops: vec![vec![[0., 0.], [10., 0.], [10., 2.], [0., 2.]]],
        }],
        feeds: vec![[[0., 1., 2.], [10., 1., 2.]]],
        radius: 1.,
        flute: 8.,
        tolerance: 0.001,
    };
    let r = w.measure().unwrap();
    assert!(r.contact && !r.covered);
    w.feeds[0] = [[0., 1., 0.], [10., 1., 0.]];
    assert!(w.measure().unwrap().covered);
}

use crate::load::{Body, Pad, Shape};
fn block() -> Body {
    Body {
        source: "synthetic stock".into(),
        bounds: [[0.; 3], [50., 40., 25.]],
        shape: Shape::Block,
        removals: vec![
            [[5., 5., 20.], [45., 35., 25.]],
            [[10., 0., 0.], [20., 1., 7.]],
        ],
    }
}
#[test]
fn load_from_block_has_grip_and_blocks_under_jaws() {
    let body = block();
    let p = policy();
    let sides = body.loads(&p.vise).unwrap();
    assert!(sides.iter().all(|l| l.jaw_height >= p.vise.min_grip));
    for i in 0..3 {
        for a in [-1., 1.] {
            assert!(sides.iter().any(|l| l.side.axis[i] == a))
        }
    }
    let load = sides
        .into_iter()
        .find(|l| {
            l.side.axis[2] == 1. && l.side.grip.as_ref().unwrap().facts().unwrap().jaw_axis == 1
        })
        .unwrap();
    assert_eq!(load.side.jaws, vec![1]);
    assert_eq!(load.side.loses_grip_after, vec![1]);
    assert!(load.review.is_none());
    let mut j = complete(job());
    j.features.truncate(1);
    j.quotes.retain(|q| q.feature == 0 && q.side == 0);
    let mut one = block();
    one.removals.truncate(1);
    j.sides = vec![
        one.loads(&p.vise)
            .unwrap()
            .into_iter()
            .find(|l| l.side.axis[2] == 1.)
            .unwrap()
            .side,
    ];
    let g = Graph::build(j, p).unwrap();
    assert!(g.pick(State::default(), Side(0)).is_ok());
}
#[test]
fn two_real_flat_pads_and_both_parallel_seats_required() {
    let mut b = block();
    let p = policy();
    let pads = vec![
        Pad {
            face: 1,
            bounds: [[0.; 3], [50., 0., 25.]],
        },
        Pad {
            face: 2,
            bounds: [[0., 40., 0.], [50., 40., 25.]],
        },
        Pad {
            face: 3,
            bounds: [[0.; 3], [50., 3.175, 0.]],
        },
    ];
    b.shape = Shape::Part(pads);
    assert!(b.loads(&p.vise).unwrap().is_empty());
    if let Shape::Part(ref mut pads) = b.shape {
        pads.push(Pad {
            face: 4,
            bounds: [[0., 36.825, 0.], [50., 40., 0.]],
        })
    }
    let loads = b.loads(&p.vise).unwrap();
    assert!(!loads.is_empty() && loads.iter().all(|l| l.side.axis[2] == 1.));
    if let Shape::Part(ref mut pads) = b.shape {
        pads.remove(0);
    }
    assert!(b.loads(&p.vise).unwrap().is_empty());
}
#[test]
fn unconfirmed_parallels_and_high_aspect_need_review() {
    let mut b = block();
    let mut p = policy();
    p.vise.parallels.confirmed = false;
    assert!(b.loads(&p.vise).unwrap().iter().all(|l| l.review.is_some()));
    p.vise.parallels.confirmed = true;
    b.bounds[1][2] = 900.;
    let all = b.loads(&p.vise).unwrap();
    let loads = all
        .iter()
        .filter(|l| l.side.axis[2] != 0.)
        .collect::<Vec<_>>();
    assert!(
        all.iter()
            .any(|l| l.side.axis[2] == 0. && l.review.is_none())
    );
    assert!(
        !loads.is_empty()
            && loads
                .iter()
                .all(|l| l.review.as_ref().is_some_and(|s| s.contains("height")))
    );
    b.bounds[1] = [300., 300., 300.];
    assert!(b.loads(&p.vise).unwrap().is_empty());
}

#[test]
fn comparison_keeps_contact_beside_complete_and_does_not_remove_early() {
    let g = Graph::build(complete(job()), policy()).unwrap();
    let observations = [0., 1.]
        .into_iter()
        .map(|off| crate::Observation {
            side: 0,
            pieces: vec![0],
            tool: Some(0),
            footprint: Some(Work {
                pieces: vec![Hole {
                    xy: [0., 0.],
                    diameter: 4.,
                    bottom: -5.,
                    top: 0.,
                }],
                feeds: vec![[[0., 0., 1.], [0., 0., -4. - off]]],
                radius: 2.,
                flute: 10.,
                tolerance: 0.001,
            }),
        })
        .collect::<Vec<_>>();
    let result = g.compare(&observations).unwrap();
    assert_eq!(result["covered"], 1);
    assert_eq!(result["contact"], 2);
    assert_eq!(result["steps"][3]["covered"], true);
    assert_ne!(result["steps"][3]["rank"], serde_json::Value::Null);
}
#[test]
fn explicit_absence_differs_from_a_missing_dimension() {
    let mut j = complete(job());
    j.features[2].corner_mm = None;
    j.features[2].no_inside_corner = true;
    let g = Graph::build(j, policy()).unwrap();
    assert!(
        g.pick(
            State::default().advance(Side(1)).advance(Feature(2)),
            Tool(3)
        )
        .is_ok()
    );
    let mut j = complete(job());
    j.sides[0].grip = Some(serde_json::from_value(json!({"source":"synthetic only"})).unwrap());
    let g = Graph::build(j, policy()).unwrap();
    assert!(g.pick(State::default(), Side(0)).is_err());
}

#[test]
fn tangent_on_material_side_is_not_a_finished_wall() {
    let mut w = Work {
        pieces: vec![Wall {
            start: [0., 0.],
            end: [10., 0.],
            bottom: 0.,
            top: 4.,
        }],
        feeds: vec![[[0., -1., 0.], [10., -1., 0.]]],
        radius: 1.,
        flute: 4.,
        tolerance: 0.001,
    };
    assert!(!w.measure().unwrap().covered);
    w.feeds[0] = [[10., 1., 0.], [0., 1., 0.]];
    assert!(w.measure().unwrap().covered);
}
#[test]
fn zero_volume_does_not_define_a_removal() {
    let mut b = block();
    b.removals = vec![[[1., 1., 1.], [1., 1., 1.]]];
    assert!(b.loads(&policy().vise).is_err());
}

#[test]
fn local_program_support_reorders_only_eligible_tools() {
    let mut j = complete(job());
    j.features[2].corner_mm = Some(4.);
    j.features[2].programs_by_tool = Some(vec![100, 100, 1, 5]);
    j.tools[2].uses.insert("all".into(), 12);
    let g = Graph::build(j, policy()).unwrap();
    let s = State::default()
        .advance(Pick::Side(1))
        .advance(Pick::Feature(2));
    let list = g.ranked(s);
    assert_eq!(list.len(), 2);
    assert_eq!(list[0], (Pick::Tool(3), true, 5));
    assert_eq!(list[1].0, Pick::Tool(2));
}
#[test]
fn counts_cannot_shift_onto_other_tools() {
    let mut j = complete(job());
    j.features[2].programs_by_tool = Some(vec![1, 2]);
    assert!(Graph::build(j, policy()).is_err());
}
