//! #9264: the own stock of a setup is a laid round bar. The clip to it takes the
//! shoulders at its sides away, and a later setup states them again. The post is
//! held where the block stands out of the round, and only there.
//!
//! Provenance: the jobs of the issue, our own synthetic fixtures; no vendor
//! material.
//!
//! Gate map (#9264): covers app::setup_stock_stated, app::posting,
//! sim::stock_sim (laid_outline).

use super::*;

const H: f64 = std::f64::consts::FRAC_1_SQRT_2;

/// The stock of one setup. The bar has its axis at Z10, and is 80 mm long.
#[derive(Clone, Copy, Debug)]
enum Own {
    /// How wide, how high, and the Z of its bottom.
    Block(f64, f64, f64),
    /// A laid bar with this diameter.
    Bar(f64),
}
use Own::{Bar, Block};

impl Job {
    /// The next setup on its own stock, 80 mm long in X or in Y.
    fn lay(&mut self, name: &str, before: &str, own: Own, along_x: bool) {
        self.h.execute(&self.world, CreateSetup::new(&self.world, Some(name), Some(before)).expect("setup"));
        self.put(name, own, along_x);
    }

    fn put(&mut self, name: &str, own: Own, along_x: bool) {
        self.h.execute(&self.world, ActivateSetup::new(&self.world, Some(name)).expect("activate"));
        let (shape, at) = match own {
            Block(wide, high, z) => {
                let shape = if along_x { sized(80.0, wide, high) } else { sized(wide, 80.0, high) };
                (shape, Location { pos: Point3::new(0.0, 0.0, z), ..Default::default() })
            }
            Bar(diameter) => {
                let (pos, rot) = if along_x {
                    (Point3::new(-40.0, 0.0, 10.0), [0.0, H, 0.0, H])
                } else {
                    (Point3::new(0.0, -40.0, 10.0), [-H, 0.0, 0.0, H])
                };
                (StockShape::Cylinder { diameter, height: 80.0 }, Location { pos, rot })
            }
        };
        self.h.execute(&self.world, SetStock::new(&self.world, shape, at).expect("stock"));
    }

    /// Setup1 with a Face, each of `after` on its own stock, and a Drill in the
    /// last setup.
    fn chain(first: (f64, f64), after: &[Own], along_x: bool) -> Self {
        let mut j = Self::new(FIRST);
        j.put("Setup1", Block(first.0, first.1, 0.0), along_x);
        j.face("Setup1", "Face1", first.1 - 2.0);
        for (i, own) in after.iter().enumerate() {
            j.lay(&format!("Setup{}", i + 2), &format!("Setup{}", i + 1), *own, along_x);
        }
        j.drill(&format!("Setup{}", after.len() + 1), "DrillLast", 20.0);
        j
    }

    /// Holes from Z14.5 to Z6 at `xy`, with the rapids at Z `clearance`. The bar
    /// stands to Z14.36 at Y9, so the feed starts over what is left of it.
    fn drill_row(&mut self, setup: &str, name: &str, clearance: f64, xy: &[(f64, f64)]) {
        self.drill_low(setup, name, clearance, None, 14.5, xy);
    }

    /// The same from Z `top`, with a retract height.
    fn drill_low(&mut self, setup: &str, name: &str, clearance: f64, retract: Option<Height>, top: f64, xy: &[(f64, f64)]) {
        self.h.execute(&self.world, ActivateSetup::new(&self.world, Some(setup)).expect("activate"));
        let hole = |&(x, y): &(f64, f64)| Hole { xy: Point2::new(x, y), radius: 3.0, entry_z: top, floor_z: 6.0, through: false, stepped: false };
        let params = OpParams::Drill {
            clearance_z: Height::fixed(clearance),
            retract_z: retract,
            top_z: Height::fixed(top),
            bottom_z: None,
            cycle: CycleChoice::Drill,
            peck: 0.0,
            dwell: 0.0,
            feed: 300.0,
            plunge_feed: 90.0,
            holes: xy.iter().map(hole).collect(),
            cross: vec![],
            break_through: None,
            break_through_from: Default::default(),
            picks: Default::default(),
            deep_peck: None,
        };
        let op = CreateOperation::new(&self.world, name, DRILL, SrcRef::Entity("part".into()), params).expect("drill");
        self.h.execute(&self.world, op);
    }
}

/// Row 1 of the issue: the second Drill goes from X-20 to X20 at Y12 and Z15,
/// through the shoulder of Setup3. The control states a block up to the axis.
#[test]
fn a_rapid_through_a_shoulder_that_is_stated_again_does_not_post() {
    for (high, held) in [(20.0, true), (18.0, true), (10.0, false)] {
        let mut j = Job::new(FIRST);
        j.put("Setup1", Block(20.0, 30.0, 0.0), true);
        j.face("Setup1", "Face1", 28.0);
        j.lay("Setup2", "Setup1", Bar(20.0), true);
        j.lay("Setup3", "Setup2", Block(20.0, high, 0.0), true);
        j.lay("Setup4", "Setup3", Block(18.0, 10.0, 0.0), true);
        j.drill_row("Setup4", "Drill1", 32.0, &[(-20.0, 12.0)]);
        j.drill_row("Setup4", "Drill2", 15.0, &[(-20.0, 12.0), (20.0, 12.0)]);
        let posted = j.post();
        let lines = j.lines();
        assert_eq!(lines.len(), usize::from(held), "{high} high: {lines:?}, post {posted:?}");
        assert_eq!(posted.is_err(), held, "{high} high: {posted:?}");
        assert!(lines.iter().all(|l| ["'Setup2'", "'Setup3'", "'Setup4'", "out from the round side"].iter().all(|s| l.contains(s))), "{lines:?}");
    }
}

/// Setup2 is the bar, Setup3 states a block again, and Setup4 is small. A block
/// that is inside the round lost nothing.
#[test]
fn a_block_that_is_stated_after_a_laid_bar_is_read_by_the_round() {
    for along_x in [true, false] {
        for (what, stated, last, held) in [
            ("as high as the bar", Block(20.0, 20.0, 0.0), Block(18.0, 10.0, 0.0), true),
            ("1 mm over the bar", Block(20.0, 21.0, 0.0), Block(18.0, 10.0, 0.0), true),
            ("up to the axis", Block(20.0, 10.0, 0.0), Block(18.0, 10.0, 0.0), false),
            ("the same bar", Bar(20.0), Block(18.0, 10.0, 0.0), false),
            ("a thinner bar", Bar(16.0), Block(14.0, 10.0, 0.0), false),
            ("a narrow block in the round", Block(8.0, 19.0, 0.0), Block(6.0, 10.0, 0.0), false),
            ("a narrow block out of the round", Block(8.0, 19.5, 0.0), Block(6.0, 10.0, 0.0), true),
            ("a later stock over the lost shoulders", Block(20.0, 30.0, 0.0), Block(20.0, 10.0, 18.0), true),
            ("a later stock over the bar", Block(20.0, 30.0, 0.0), Block(20.0, 10.0, 21.0), true),
            ("a later stock from under the lost part", Block(18.0, 30.0, 0.0), Block(20.0, 16.0, 14.0), false),
            ("a later stock from over its start", Block(18.0, 30.0, 0.0), Block(20.0, 15.0, 15.0), true),
        ] {
            let j = Job::chain((20.0, 30.0), &[Bar(20.0), stated, last], along_x);
            assert_eq!(j.lines().len(), usize::from(held), "{what}, along X {along_x}: {:?}", j.lines());
        }
    }
}

/// The later stock is the bar: the material under its round underside is in no
/// check of that setup.
#[test]
fn a_block_that_is_lost_under_a_later_laid_bar_is_held() {
    for along_x in [true, false] {
        for (what, first, after, held) in [
            ("a block past Setup1", 8.0, vec![Block(20.0, 30.0, 0.0), Bar(20.0)], true),
            ("the same bar past Setup1", 8.0, vec![Bar(20.0), Bar(20.0)], false),
            ("a block in the round, past Setup1", 8.0, vec![Block(8.0, 19.0, 1.0), Bar(20.0)], false),
            ("over a low block, under the axis", 30.0, vec![Block(20.0, 5.0, 0.0), Block(20.0, 30.0, 0.0), Bar(20.0)], true),
            ("over a low block, from the axis", 30.0, vec![Block(20.0, 10.0, 0.0), Block(20.0, 30.0, 0.0), Bar(20.0)], false),
            ("the same bar, over a low block", 30.0, vec![Block(20.0, 5.0, 0.0), Bar(20.0), Bar(20.0)], false),
            ("a bar after a bar", 30.0, vec![Bar(20.0), Block(20.0, 30.0, 0.0), Bar(20.0)], false),
        ] {
            let j = Job::chain((20.0, first), &after, along_x);
            assert_eq!(j.lines().len(), usize::from(held), "{what}, along X {along_x}: {:?}", j.lines());
            assert!(j.lines().iter().all(|l| l.contains("starts over a part of that material")), "{what}: {:?}", j.lines());
        }
    }
}

/// The later stock is a model with a notch in its outline (X10..40, Y-20..20),
/// and the block of Setup2 stands in the notch. The second Drill has a hole on
/// each side of it, and a rapid at Z13.5 between them. The simulation does not
/// clip to a model, so no other check sees that rapid.
#[test]
fn a_later_model_with_a_notch_in_its_outline_does_not_post() {
    let part = |x: (f64, f64), y: (f64, f64)| cube(Point3::new(x.0, y.0, 0.0), Point3::new(x.1, y.1, 12.0)).facets.to_vec();
    let notch = [part((-40.0, 10.0), (-40.0, 40.0)), part((10.0, 40.0), (20.0, 40.0)), part((10.0, 40.0), (-40.0, -20.0))].concat();
    let full = part((-40.0, 40.0), (-40.0, 40.0));
    // The top of the full block has X-20..10 two times, and X10..40 is not there
    // (#9252): the area is right, and the mesh is open.
    let on_top = |f: &Triangle| [f.a, f.b, f.c].iter().all(|p| p.z > 11.0);
    let top = |x: (f64, f64)| part(x, (-40.0, 40.0)).into_iter().filter(on_top).collect::<Vec<_>>();
    let sides: Vec<Triangle> = full.iter().filter(|f| !on_top(f)).copied().collect();
    let open = [sides.clone(), top((-40.0, -20.0)), top((-20.0, 10.0)), top((-20.0, 10.0))].concat();
    let closed = [sides, top((-40.0, -20.0)), top((-20.0, 10.0)), top((10.0, 40.0))].concat();
    for (what, model, first, held) in [
        ("a notch", &notch, 30.0, true),
        ("a notch, over a low Setup1", &notch, 12.0, true),
        ("a full block", &full, 30.0, false),
        ("an open top", &open, 30.0, true),
        ("the same top, closed", &closed, 30.0, false),
    ] {
        let mut j = Job::new(FIRST);
        let left = Location { pos: Point3::new(-15.0, 0.0, 0.0), ..Default::default() };
        j.h.execute(&j.world, SetStock::new(&j.world, sized(50.0, 80.0, first), left).expect("stock"));
        j.face("Setup1", "Face1", first - 1.0);
        j.lay("Setup2", "Setup1", Block(80.0, 30.0, 0.0), true);
        j.h.execute(&j.world, ImportModel::from_mesh("blank", Mesh { facets: model.clone().into(), solids: Default::default() }));
        j.own("Setup3", "Setup2", StockShape::FromModel { source: "blank".into() }, 0.0);
        // In the document, the blank is judged as the part.
        j.h.execute(&j.world, camcraft_app::commands::DeleteEntity::new(&j.world, "blank").expect("delete"));
        j.drill_row("Setup3", "Drill1", 32.0, &[(25.0, -30.0)]);
        j.drill_low("Setup3", "Drill2", 32.0, Some(Height::fixed(13.5)), 13.0, &[(25.0, -30.0), (25.0, 30.0)]);
        let posted = j.post();
        assert_eq!(posted.is_err(), held, "{what}: {posted:?}");
        assert_eq!(j.lines().len(), usize::from(held), "{what}: {:?}", j.lines());
        assert!(j.lines().iter().all(|l| l.contains("is a model that is not a plain full block")), "{what}: {:?}", j.lines());
    }
}

/// One stepped blank from a model is the stock of each setup (a row of a
/// pre-read on #9273). Nothing is lost, so the job posts. A last stock that is the same
/// model 1 mm higher is not the stated block, so it is held.
#[test]
fn one_stepped_model_that_each_setup_states_posts() {
    let part = |x: (f64, f64), top: f64| cube(Point3::new(x.0, -40.0, 0.0), Point3::new(x.1, 40.0, top)).facets.to_vec();
    let blank = [part((-40.0, 0.0), 14.5), part((0.0, 40.0), 10.0)].concat();
    for (z, held) in [(0.0, false), (1.0, true)] {
        let mut j = Job::new(FIRST);
        j.h.execute(&j.world, ImportModel::from_mesh("blank", Mesh { facets: blank.clone().into(), solids: Default::default() }));
        let model = StockShape::FromModel { source: "blank".into() };
        set_stock(&j.world, &mut j.h, "Setup1", model.clone(), 0.0);
        j.own("Setup2", "Setup1", model.clone(), 0.0);
        j.own("Setup3", "Setup2", model, z);
        j.h.execute(&j.world, camcraft_app::commands::DeleteEntity::new(&j.world, "blank").expect("delete"));
        for (setup, name, xy) in [("Setup1", "Drill1", (-30.0, 30.0)), ("Setup2", "Drill2", (-30.0, -30.0)), ("Setup3", "Drill3", (-15.0, 30.0))] {
            j.drill_row(setup, name, 32.0, &[xy]);
        }
        let posted = j.post();
        assert_eq!(j.lines().len(), usize::from(held), "Z{z}: {:?}", j.lines());
        assert_eq!(posted.is_err(), held, "Z{z}: {posted:?}");
    }
}

/// The stated model starts at Z25 over the bar, and at Z0 beside it. A later
/// stock that starts between the top of the bar (Z20) and Z25 is held, as before
/// #9264: the round never makes the lost part start higher than the flat top.
#[test]
fn a_part_that_starts_over_the_bar_does_not_lift_the_start_of_the_lost_part() {
    let part = |y: (f64, f64), z: (f64, f64)| cube(Point3::new(-40.0, y.0, z.0), Point3::new(40.0, y.1, z.1)).facets.to_vec();
    let bridge = [part((10.0, 14.0), (0.0, 30.0)), part((-10.0, 10.0), (25.0, 30.0))].concat();
    for (z, held) in [(23.0, true), (19.0, false)] {
        let mut j = Job::new(FIRST);
        j.put("Setup1", Block(28.0, 30.0, 0.0), true);
        j.face("Setup1", "Face1", 28.0);
        j.lay("Setup2", "Setup1", Bar(20.0), true);
        j.h.execute(&j.world, ImportModel::from_mesh("blank", Mesh { facets: bridge.clone().into(), solids: Default::default() }));
        j.own("Setup3", "Setup2", StockShape::FromModel { source: "blank".into() }, 0.0);
        j.lay("Setup4", "Setup3", Block(28.0, 30.0 - z, z), true);
        j.drill("Setup4", "DrillLast", 30.0);
        let lines = j.lines();
        assert_eq!(lines.len(), usize::from(held), "from Z{z}: {lines:?}");
        assert!(lines.iter().all(|l| l.contains("starts over a part of that material")), "from Z{z}: {lines:?}");
    }
}

/// A body that stands only beside the bar, but inside its bounds, is held by the
/// bounds, as before #9264: the bar is turned in the plan, and the block is at
/// the corner of its bounds.
#[test]
fn a_body_beside_a_turned_bar_is_still_held_by_the_bounds() {
    let mut j = Job::new(sized(160.0, 160.0, 30.0));
    j.face("Setup1", "Face1", 28.0);
    j.lay("Setup2", "Setup1", Bar(20.0), true);
    // The axis of the cylinder goes to (1, 1, 0): 90 degrees about (-1, 1, 0).
    let turned = Location { pos: Point3::new(-28.0, -28.0, 10.0), rot: [-0.5, 0.5, 0.0, H] };
    j.h.execute(&j.world, SetStock::new(&j.world, StockShape::Cylinder { diameter: 20.0, height: 80.0 }, turned).expect("stock"));
    j.lay("Setup3", "Setup2", Block(20.0, 30.0, 0.0), true);
    let corner = Location { pos: Point3::new(28.0, -28.0, 0.0), ..Default::default() };
    j.h.execute(&j.world, SetStock::new(&j.world, sized(10.0, 10.0, 30.0), corner).expect("stock"));
    j.lay("Setup4", "Setup3", Block(18.0, 10.0, 0.0), true);
    j.drill("Setup4", "DrillLast", 20.0);
    let lines = j.lines();
    assert!(lines.len() == 1 && lines[0].contains("stands 10 mm over the stock of setup 'Setup2'"), "{lines:?}");
}

/// The lower stock is a model with a step in its top, 10 mm lower for Y over 5.
/// The simulation does not clip to a model, so the shoulder is still there and
/// the rapid is refused, also at a low retract height: this clause has nothing
/// to add.
#[test]
fn a_stepped_model_between_takes_no_shoulder_away() {
    let step = |y: (f64, f64), top: f64| cube(Point3::new(-40.0, y.0, 0.0), Point3::new(40.0, y.1, top)).facets.to_vec();
    let facets = [step((-10.0, 5.0), 20.0), step((5.0, 10.0), 10.0)].concat();
    for (face, low) in [(None, false), (Some(19.0), false), (None, true), (Some(19.0), true)] {
        let mut j = Job::new(FIRST);
        j.put("Setup1", Block(20.0, 30.0, 0.0), true);
        j.face("Setup1", "Face1", 28.0);
        j.h.execute(&j.world, ImportModel::from_mesh("blank", Mesh { facets: facets.clone().into(), solids: Default::default() }));
        j.own("Setup2", "Setup1", StockShape::FromModel { source: "blank".into() }, 0.0);
        if let Some(cut) = face {
            j.face("Setup2", "Face2", cut);
        }
        j.lay("Setup3", "Setup2", Block(20.0, 20.0, 0.0), true);
        j.lay("Setup4", "Setup3", Block(18.0, 10.0, 0.0), true);
        let row = [(-20.0, 12.0), (20.0, 12.0)];
        j.drill_row("Setup4", "Drill1", 32.0, &row[..1]);
        let (clearance, retract) = if low { (32.0, Some(Height::fixed(15.0))) } else { (15.0, None) };
        j.drill_low("Setup4", "Drill2", clearance, retract, 14.5, &row);
        let why = j.post().expect_err("the shoulder of Setup3 is in the way");
        let says = "operation Drill2: move 4 rapids at Z15 into stock that the setup before leaves standing";
        assert!(why.contains(says), "{face:?}, low {low}: {why}");
    }
}
