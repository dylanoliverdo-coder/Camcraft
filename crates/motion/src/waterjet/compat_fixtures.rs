//! The waterjet cut before the lead plan (#5107): a set of cuts over the
//! options that existed before the plan - both lead shapes, G41/G42,
//! tabs, the tight-hole rule, the finish, open runs, the reversed
//! direction, arcs as chords and the laser's voice - each fingerprinted
//! (FNV-1a over the whole `Debug` of the result). The fingerprints were
//! recorded on the code before #5107; the default plan must reproduce
//! each byte for byte.
//!
//! Provenance: our own fixtures.

use super::*;
use crate::cl::Toolpath;

fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Loop {
    Loop::new(vec![Point2::new(x0, y0), Point2::new(x1, y0), Point2::new(x1, y1), Point2::new(x0, y1)]).unwrap()
}

fn circle(cx: f64, cy: f64, r: f64, n: u32) -> Loop {
    Loop::new((0..n).map(|k| {
        let t = std::f64::consts::TAU * f64::from(k) / f64::from(n);
        Point2::new(cx + r * t.cos(), cy + r * t.sin())
    }).collect()).unwrap()
}

/// FNV-1a, 64 bits.
pub(super) fn fnv(s: &str) -> u64 {
    s.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0000_0100_0000_01b3))
}

/// Each fixture by name, with the `Debug` of its result.
pub(super) fn cuts(base: &WaterjetParams) -> Vec<(&'static str, String)> {
    let plate = vec![rect(0.0, 0.0, 100.0, 60.0), circle(30.0, 30.0, 15.0, 96), rect(70.0, 25.0, 80.0, 35.0)];
    let part = Region::new(plate.clone()).unwrap();
    let tight = vec![rect(0.0, 0.0, 60.0, 40.0), circle(30.0, 20.0, 1.2, 48)];
    let tight_part = Region::new(tight.clone()).unwrap();
    let run = vec![vec![Point2::new(-20.0, 80.0), Point2::new(40.0, 80.0), Point2::new(60.0, 95.0)]];
    let tabs = JetTabs { count: 2, width: 6.0, at: vec![Point2::new(50.0, 0.0), Point2::new(50.0, 60.0)], ..JetTabs::default() };
    let auto = JetTabs { width: 3.0, auto: Some(AutoTabs::Count(3)), ..JetTabs::default() };
    let finish = crate::sheet::ContourFinish {
        corner_loops: Some(crate::sheet::CornerLoops { size: 2.0, min_angle: 60.0, shape: crate::sheet::LoopShape::Triangle }),
        overcut: 1.5,
    };
    let straight = WaterjetParams { lead_shape: LeadShape::Straight, ..base.clone() };
    let mut out: Vec<(&'static str, Result<Toolpath, GenError>)> = vec![
        ("arc", waterjet_profile(&plate, &[], &part, base)),
        ("straight", waterjet_profile(&plate, &[], &part, &straight)),
        ("arc g41", waterjet_profile(&plate, &[], &part, &WaterjetParams { control_comp: true, lead_in: 3.0, lead_out: 3.0, ..base.clone() })),
        ("straight g41", waterjet_profile(&plate, &[], &part, &WaterjetParams { control_comp: true, lead_in: 3.0, lead_out: 3.0, ..straight.clone() })),
        ("arc tabs", waterjet_profile(&plate, &[], &part, &WaterjetParams { tabs: Some(tabs.clone()), ..base.clone() })),
        ("straight tabs", waterjet_profile(&plate, &[], &part, &WaterjetParams { tabs: Some(tabs.clone()), ..straight.clone() })),
        ("auto tabs g41", waterjet_profile(&plate, &[], &part, &WaterjetParams { tabs: Some(auto), control_comp: true, lead_in: 3.0, lead_out: 3.0, ..base.clone() })),
        ("tight hole", waterjet_profile(&tight, &[], &tight_part, &WaterjetParams { lead_in: 40.0, lead_out: 4.0, ..base.clone() })),
        ("tight hole straight", waterjet_profile(&tight, &[], &tight_part, &WaterjetParams { lead_in: 40.0, lead_out: 4.0, ..straight.clone() })),
        ("finish", waterjet_profile(&plate, &[], &part, &WaterjetParams { finish, ..base.clone() })),
        ("open runs left", waterjet_profile(&plate, &run, &part, &WaterjetParams { open_side: OpenSide::Left, ..base.clone() })),
        ("reversed chords", waterjet_profile(&plate, &[], &part, &WaterjetParams { reversed: true, linearize: Some(0.01), ..base.clone() })),
        ("no silhouette", waterjet_profile(&plate, &[], &Region::empty(), base)),
        ("long lead shortened", waterjet_profile(&plate, &[], &part, &WaterjetParams { lead_in: 80.0, ..straight.clone() })),
        ("zero leads", waterjet_profile(&plate, &[], &part, &WaterjetParams { lead_in: 0.0, lead_out: 0.0, ..base.clone() })),
        ("laser", waterjet_profile(&plate, &[], &part, &WaterjetParams { voice: crate::sheet::Voice::LASER, abrasive_delay: 0.0, ..straight.clone() })),
    ];
    out.drain(..).map(|(name, r)| (name, format!("{r:?}"))).collect()
}

/// The `Debug` of one laser cut through `laser_profile` itself (its door,
/// its power note) over the holed plate with an open run and two tabs.
pub(super) fn laser_cut(base: &crate::laser::LaserParams) -> String {
    let plate = vec![rect(0.0, 0.0, 100.0, 60.0), circle(30.0, 30.0, 15.0, 96), rect(70.0, 25.0, 80.0, 35.0)];
    let part = Region::new(plate.clone()).unwrap();
    let run = vec![vec![Point2::new(-20.0, 80.0), Point2::new(40.0, 80.0)]];
    let tabs = JetTabs { count: 2, width: 3.0, at: vec![Point2::new(50.0, 0.0), Point2::new(50.0, 60.0)], ..JetTabs::default() };
    let p = crate::laser::LaserParams { tabs: Some(tabs), ..base.clone() };
    format!("{:?}", crate::laser::laser_profile(&plate, &run, &part, &p))
}
