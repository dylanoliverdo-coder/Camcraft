//! #4889: Bore on the path kernel, read by the independent measure
//! (`bore_measure`, built from the emitted moves only): the smallest holes, both
//! strategies, blind and through, the wall allowance, a hole that was drilled
//! first, deep holes against the shank and the holder, a rib beside a hole,
//! several holes, and the usual jobs beside the old planner.
//!
//! Gate map (#4889): covers camcraft_motion::machining2d::{bore_v2,
//! bore_v2_helix, bore_v2_check}.
//! Provenance: our own tests; the numbers are worked out in the plan of the issue.

use super::bore_measure::{BoreReport, Hole, Rule, measure_bore};
use super::circular_measure::{Job, Patch};
use camcraft_cl::cl::Toolpath;
use camcraft_cl::geo2d::Point2;
use camcraft_motion::entry::Entry3D;
use camcraft_motion::links::Links;
use camcraft_motion::machining2d::{Band, BoreHole, BoreParams, BoreStrategy, BoreV2Job, HoleFacts, Obstacle, PassStart, bore, bore_v2};

pub(super) const RINGS: BoreStrategy = BoreStrategy::Rings;
pub(super) const HELICAL: BoreStrategy = BoreStrategy::Helical { spring_pass: false };
const SPRING: BoreStrategy = BoreStrategy::Helical { spring_pass: true };
const HALF: f64 = 60.0;

/// The bands of the catalog mills of 6 and 10 mm: diameter, flute, shank radius and length, holder radius.
type Tool = (f64, f64, f64, f64, f64);
const T6: Tool = (6.0, 15.0, 4.0, 40.0, 22.0);
const T10: Tool = (10.0, 22.0, 5.0, 40.0, 22.0);

/// One job: the parameters, the block `-HALF..HALF` with its top and bottom, the parts of it with another top, and what is
/// known at each hole.
#[derive(Clone)]
struct Case {
    tool: Tool,
    p: BoreParams,
    top: f64,
    bottom: f64,
    patches: Vec<Patch>,
    /// The stock over each hole and beside it (one height for the shank and one for the holder), and the drilled radius.
    facts: Vec<HoleFacts>,
    jaws: Vec<[f64; 6]>,
}

/// One hole of `d` about the axis from Z`depth` to Z0, through or blind, in a block round it.
fn case(tool: Tool, strategy: BoreStrategy, d: f64, depth: f64, through: bool) -> Case {
    let mut links = Links::PLANAR;
    (links.approach.stock_top, links.approach.center_cutting) = (Some(depth), true);
    let p = BoreParams {
        holes: vec![BoreHole { xy: Point2::new(0.0, 0.0), radius: 0.5 * d, top_z: depth, floor_z: 0.0, through, stepped: false }],
        tool_diameter: tool.0,
        corner_radius: 0.0,
        stock_to_leave: 0.0,
        stepdown: if strategy == RINGS { 5.0 } else { 1.0 },
        through_allowance: 1.0,
        clearance_z: depth + 40.0,
        retract_z: None,
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        tolerance: 0.01,
        entry: Entry3D::Plunge,
        helix_radius: 1.0,
        strategy,
        links,
    };
    let bottom = if through { 0.0 } else { -8.0 };
    Case { tool, p, top: depth, bottom, patches: Vec::new(), facts: vec![HoleFacts { stands: depth, beside: vec![depth; 2], open: 0.0 }], jaws: Vec::new() }
}

impl Case {
    fn with(mut self, edit: impl Fn(&mut Self)) -> Self {
        edit(&mut self);
        self
    }
    fn bands(&self) -> Vec<(f64, f64, f64)> {
        let (d, flute, rs, ls, rh) = self.tool;
        vec![(0.0, flute, 0.5 * d), (flute, flute + ls, rs), (flute + ls, flute + ls + 35.0, rh)]
    }
    fn plan(&self) -> Result<Toolpath, String> {
        let bands: Vec<Band> = self.bands().iter().zip(["flute", "shank", "holder"]).map(|(b, n)| Band { name: n.into(), lo: b.0, hi: b.1, r: b.2 }).collect();
        let raw_top = self.facts.iter().flat_map(|f| f.beside.iter().copied().chain([f.stands])).fold(self.top, f64::max);
        let steel: Vec<Obstacle> = self.jaws.iter().map(|bx| Obstacle { who: "fixture 'jaw'".into(), bx: *bx }).collect();
        let job = BoreV2Job { raw_top, stock_bottom: self.bottom, flute: bands.first().cloned(), bands: &bands[1..], max_ramp: None, holes: &self.facts, obstacles: &steel, meshes: &[] };
        bore_v2(&self.p, PassStart::Auto, &job).map_err(|e| e.to_string())
    }
    fn holes(&self) -> Vec<Hole> {
        let p = &self.p;
        p.holes
            .iter()
            .map(|h| {
                let tip = if h.through { h.floor_z - p.through_allowance } else { h.floor_z };
                let (r, rc) = (0.5 * p.tool_diameter, h.radius - p.stock_to_leave - 0.5 * p.tool_diameter);
                let job = Job {
                    c: [h.xy.x, h.xy.y],
                    bore: h.radius,
                    leave: p.stock_to_leave,
                    r,
                    stock: [-HALF, -HALF, HALF, HALF],
                    top: self.top,
                    bottom: self.bottom,
                    patches: self.patches.clone(),
                    floor: tip,
                    stepdown: p.stepdown,
                    feed: p.feed,
                    plunge_feed: p.plunge_feed,
                    clearance: p.clearance_z,
                    climb: p.climb,
                    plunge_r: if p.entry == Entry3D::Plunge { r } else { 0.0 },
                    helix_deg: p.links.ramp_angle,
                    slot_mm: 3.0,
                    contact: if rc < r { 180.0 } else { 125.0 },
                    wall_stock: if rc <= 0.3 + 1e-9 { 0.31 } else { 0.2 },
                    jaws: self.jaws.clone(),
                    bands: self.bands(),
                };
                let rule = match p.strategy {
                    BoreStrategy::Rings if p.entry == Entry3D::Helix => Rule::RingsByHelix { deg: if p.links.approach.center_cutting { 10.0 } else { 3.0 } },
                    BoreStrategy::Rings => Rule::Rings,
                    BoreStrategy::Helical { spring_pass } => Rule::Helix { pitch: p.stepdown, circles: 1 + usize::from(spring_pass) },
                };
                Hole { job, rule }
            })
            .collect()
    }
    /// The path and its measure, clean by the measure.
    fn clean(&self, name: &str) -> (Toolpath, BoreReport) {
        let path = self.plan().unwrap_or_else(|e| panic!("{name}: refused: {e}"));
        let holes = self.holes();
        let r = measure_bore(&path.moves, &holes);
        eprintln!("V2 | {name} | {}", r.line());
        assert_eq!(r.problems(&holes), Vec::<String>::new(), "{name}: {}", r.line());
        (path, r)
    }
    fn refused(&self, words: &str) {
        let why = self.plan().map(|_| ()).expect_err(words);
        assert!(why.contains(words) && why.contains("turn DEBUGGING V2 PATHS off"), "{words}: {why}");
    }
    fn old(&self) -> (Toolpath, BoreReport) {
        let path = bore(&self.p).unwrap_or_else(|e| panic!("old: {e}"));
        let r = measure_bore(&path.moves, &self.holes());
        (path, r)
    }
}

/// Jobs 6 and 10: a hole that is almost the tool, with both strategies, and a small counterbore with a spring pass.
#[test]
fn the_smallest_holes_are_cut_exactly() {
    for strategy in [RINGS, HELICAL] {
        let small = |d: f64| case(T10, strategy, d, 12.0, false).with(|c| c.p.stepdown = if strategy == RINGS { 5.0 } else { 0.08 });
        small(10.1).clean("6: D10 in 10.1");
        small(10.3).clean("6: D10 in 10.3");
        small(10.7).clean("6: D10 in 10.7");
        small(10.08).refused("no room for a tool");
    }
    let (_, r) = case(T6, SPRING, 11.0, 7.0, false).clean("10: D6, 11 x 7, spring pass");
    assert!((r.holes[0].1.circles - 2.0).abs() < 1e-9);
    case(T6, RINGS, 11.0, 7.0, false).clean("10: D6, 11 x 7, rings");
    case(T10, HELICAL, 20.0, 12.0, false).clean("as wide as one helix clears");
}

/// Jobs 18 to 20 and the usual jobs of the page beside the old planner: no mark on the wall, no slot, no level in the air.
#[test]
fn the_usual_jobs_have_no_mark_and_no_slot_and_the_old_path_has() {
    let blind = |d: f64, stock: f64| case(T10, RINGS, d, 12.0, false).with(|c| (c.top, c.facts[0].stands, c.facts[0].beside) = (stock, stock, vec![stock; 2]));
    let jobs = [
        ("D20 x 12, rings", blind(20.0, 12.0), vec![7.0, 2.0, 0.0]),
        ("18: D20 x 12, stock 2 over it, rings", blind(20.0, 14.0), vec![9.0, 4.0, 0.0]),
        ("19: D16 through 20, rings", case(T10, RINGS, 16.0, 20.0, true), vec![15.0, 10.0, 5.0, -1.0]),
        ("20: D50 through 20, rings", case(T10, RINGS, 50.0, 20.0, true), vec![15.0, 10.0, 5.0, -1.0]),
        ("D11 x 7, D6, rings", case(T6, RINGS, 11.0, 7.0, false), vec![2.0, 0.0]),
        ("D16 through 20, helical", case(T10, HELICAL, 16.0, 20.0, true), vec![-1.0]),
        ("D16 through 20, helical, spring", case(T10, SPRING, 16.0, 20.0, true), vec![-1.0]),
        ("D11 x 7, D6, helical", case(T6, HELICAL, 11.0, 7.0, false), vec![0.0]),
    ];
    for (name, c, levels) in jobs {
        let (_, r) = c.clean(name);
        let (_, was) = c.old();
        eprintln!("old | {name} | {:?} {}", was.problems(&c.holes()), was.line());
        assert_eq!(r.holes[0].0.levels, levels, "{name}");
        assert!(["mark on the wall", "wall mark"].iter().any(|n| was.has(&c.holes(), n)), "{name}: the old path has a corner on the wall or lifts from it");
        eprintln!("TIME | {name} | old {:.1} s, V2 {:.1} s", was.time_s, r.time_s);
        assert!(c.p.strategy == RINGS || r.time_s < was.time_s, "{name}: {} against {}", r.time_s, was.time_s);
    }
}

/// Rings entered by a helix, plates of 12 through, beside the old planner with the same setting. The helix is as wide as
/// the ring or the tool, goes down at 10 degrees and at the cut feed, and no level starts higher than half a pitch over
/// the one above it.
#[test]
fn an_entry_by_helix_takes_no_more_than_the_levels_need() {
    let job = |tool: Tool, d: f64| {
        case(tool, RINGS, d, 12.0, true).with(|c| c.p.entry = Entry3D::Helix)
    };
    for (tool, d, most) in [(T10, 14.0, 2.0), (T10, 16.0, 2.0), (T10, 20.0, 2.1), (T10, 25.0, 3.0), (T10, 40.0, 1.6), (T6, 11.0, 2.0), (T6, 22.0, 1.6)] {
        let c = job(tool, d);
        let was = c.old().1.time_s;
        let straight = c.clone().with(|c| c.p.entry = Entry3D::Plunge);
        let (plunged, old_plunged) = (straight.clean("by a plunge").1.time_s, straight.old().1.time_s);
        let (_, r) = c.clean(&format!("D{d} by a helix"));
        assert!((r.holes[0].0.steepest - 10.0).abs() < 1.5, "D{d}: {}", r.line());
        eprintln!("TIME | D{} in D{d} by helix | old {was:.1} s, V2 {:.1} s ({:.2}), by plunge: old {old_plunged:.1} s, V2 {plunged:.1} s ({:.2})", tool.0, r.time_s, r.time_s / was, plunged / old_plunged);
        assert!(r.time_s <= most * was, "D{d}: {:.1} s for {was:.1} s", r.time_s);
    }
    // A tool that does not cut at its centre keeps 3 degrees and a helix of half its radius or more.
    let dead = job(T10, 20.0).with(|c| c.p.links.approach.center_cutting = false);
    let (_, r) = dead.clean("D20 by a helix, no centre cutting");
    eprintln!("TIME | D10 in D20 by helix, no centre cutting | V2 {:.1} s", r.time_s);
    assert!(r.holes[0].0.steepest <= 3.01 && r.holes[0].0.steepest > 2.6);
}

/// Jobs 26, 29 and 23: conventional, the wall allowance, and holes with their own mouth and floor.
#[test]
fn the_hand_the_allowance_and_each_hole_are_as_the_job_says() {
    for strategy in [RINGS, HELICAL] {
        let c = case(T10, strategy, 16.0, 20.0, true);
        let (up, _) = c.clean("climb");
        let (down, _) = c.clone().with(|c| c.p.climb = false).clean("26: conventional");
        assert!(up.moves.len() == down.moves.len() && up.moves.iter().zip(&down.moves).all(|(a, b)| (a.to.x, a.to.y, a.to.z) == (b.to.x, -b.to.y, b.to.z)), "the exact mirror");
        c.clone().with(|c| c.p.stock_to_leave = 0.3).clean("29: wall 0.3");
        c.clone().with(|c| c.p.through_allowance = 0.0).clean("no break-through");
        // Stock that goes on 2 mm under the part (job 21).
        let (_, r) = c.clone().with(|c| c.bottom = -2.0).clean("21: stock under the part");
        assert_eq!(r.holes[0].0.levels.last(), Some(&-1.0));
        let three = c.with(|c| {
            let at = |x: f64, y: f64, d: f64, floor: f64, through: bool| BoreHole { xy: Point2::new(x, y), radius: 0.5 * d, top_z: 20.0, floor_z: floor, through, stepped: false };
            c.p.holes = vec![at(30.0, 10.0, 16.0, 8.0, false), at(-20.0, 5.0, 13.0, 0.0, true), at(0.0, -30.0, 16.0, 3.3, false)];
            c.facts = vec![c.facts[0].clone(); 3];
        });
        let (_, r) = three.clean("23: three holes");
        assert_eq!(r.order, vec![0, 1, 2]);
    }
    let helix = case(T10, RINGS, 20.0, 12.0, false).with(|c| c.p.entry = Entry3D::Helix);
    helix.clean("rings by a helix");
}

/// Jobs 8, 9 and 11: the whole tool in a deep hole, and beside a rib.
#[test]
fn the_shank_and_the_holder_stay_out_of_the_wall_and_of_a_rib() {
    for strategy in [RINGS, HELICAL] {
        let deep = |depth: f64, tool: Tool| case(tool, strategy, 16.0, depth, true);
        deep(60.0, T10).clean("8: D10 through 60");
        deep(61.0, T10).refused("the holder (Ø44.0)");
        deep(62.0, T10).refused("the holder (Ø44.0)");
        let c = case(T6, strategy, 11.0, 24.0, true);
        c.refused("the shank (Ø8.0) is 1.000 mm too wide");
        // The old path of that job strikes the wall, and the measure sees it.
        assert!(c.old().1.has(&c.holes(), "band"));
        // A step of 22 in a block of 30: the shank starts at Z25 with the tip at Z10 and reaches 1 mm past the wall.
        let step = |rib: f64| {
            let c = case(T6, strategy, 11.0, 22.0, false).with(|c| (c.p.holes[0].floor_z, c.p.clearance_z) = (10.0, 70.0));
            let near = if rib < 1.0 { 30.0 } else { 22.0 };
            c.with(|c| (c.patches, c.facts[0].beside) = (vec![Patch::Box([5.5 + rib, -60.0, 60.0, 60.0], 30.0)], vec![near, 30.0]))
        };
        step(2.0).clean("11: a rib 2 mm from the wall");
        step(0.5).refused("the shank (Ø8.0)");
        // The path that is planned without the rib strikes it.
        let blind = step(0.5).with(|c| (c.facts[0].beside) = vec![22.0, 30.0]);
        let r = measure_bore(&blind.plan().expect("blind").moves, &blind.holes());
        assert!(r.has(&blind.holes(), "band"), "{}", r.line());
    }
}

/// Jobs 14 and 16 with the drill as a fact: the core and the dead centre are open.
#[test]
fn a_wide_hole_takes_one_helix_after_a_drill() {
    let wide = |open: f64| case(T10, HELICAL, 30.0, 20.0, true).with(|c| (c.facts[0].open, c.patches) = (open, vec![Patch::Disc([0.0, 0.0, open], -20.0)]));
    let (_, r) = wide(5.1).clean("14: D30 after 10.2");
    assert!(r.holes[0].1.helices == 1);
    wide(6.0).clean("14: D30 after 12");
    wide(5.05).refused("a core of 10.000 mm would stay");
    case(T10, HELICAL, 30.0, 20.0, true).refused("a core of 10.000 mm would stay");
}

/// Job 3 and 4 by numbers: steel under the hole and beside it.
#[test]
fn steel_near_the_hole_is_missed_or_the_job_is_refused() {
    for strategy in [RINGS, HELICAL] {
        let c = |bx: [f64; 6]| case(T10, strategy, 16.0, 20.0, true).with(|c| c.jaws = vec![bx]);
        c([-30.0, -30.0, -20.0, 30.0, 30.0, 0.0]).refused("stands under the hole up to Z0.000");
        c([7.9, -30.0, -20.0, 30.0, 30.0, 0.0]).refused("fixture 'jaw'");
        c([8.5, -30.0, -20.0, 30.0, 30.0, 0.0]).clean("3: a parallel 0.5 beside the hole");
        c([-30.0, -30.0, -20.0, 30.0, 30.0, -1.0]).clean("4: a plate at the tip");
        c([-30.0, -30.0, -20.0, 30.0, 30.0, -1.0]).with(|c| c.p.through_allowance = 1.01).refused("stands under the hole up to Z-1.000");
    }
}

/// Jobs 25, 27 and 32: a low clearance plane, inch sizes, and many holes in a short time.
#[test]
fn a_low_clearance_plane_inch_sizes_and_many_holes_are_planned() {
    let (path, _) = case(T10, HELICAL, 16.0, 20.0, false).with(|c| (c.p.clearance_z, c.p.stepdown) = (20.3, 5.0)).clean("25: clearance 0.3 over the stock");
    assert!(path.notes.iter().any(|n| n.contains("a turn and not 5.000 mm")), "{:?}", path.notes);
    let inch = (9.525, 22.0, 4.7625, 40.0, 22.0);
    case(inch, HELICAL, 15.875, 19.05, true).with(|c| (c.p.stepdown, c.p.through_allowance) = (1.190_625, 0.793_75)).clean("27: 5/8 in, 3/8 mill, 3/64 pitch, 1/32 run");
    case(inch, RINGS, 15.875, 19.05, true).with(|c| (c.p.stepdown, c.p.through_allowance) = (3.175, 0.793_75)).clean("27: 5/8 in, rings");
    for strategy in [RINGS, HELICAL] {
        let many = case(T10, strategy, 16.0, 20.0, true).with(|c| {
            let one = c.p.holes[0];
            c.p.holes = (0..200).map(|k| BoreHole { xy: Point2::new(f64::from(k % 20) * 20.0, f64::from(k / 20) * 20.0), ..one }).collect();
            c.facts = vec![c.facts[0].clone(); 200];
        });
        let start = std::time::Instant::now();
        let path = many.plan().unwrap_or_else(|e| panic!("{e}"));
        eprintln!("32: 200 holes by {strategy:?}: {} moves in {:?}", path.moves.len(), start.elapsed());
        assert!(start.elapsed().as_secs() < 60, "200 holes by {strategy:?} in {:?}", start.elapsed());
    }
}
