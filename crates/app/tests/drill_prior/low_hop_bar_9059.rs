//! #9059: the job of #9001 with a boring bar. Two bores in front of a block,
//! each before a well that is open at the block's edge. The hole-to-hole rapid
//! rides at Z12, and the holder (diameter 20, from 12 mm over the tip) goes 4 mm
//! into the wall between the wells. A bar with a nose radius must be refused as
//! the same bar with none is, and a hop over the block must post. The same holds
//! for the step off the wall of a fine bore, and at a copy of a pattern folder.
//!
//! Provenance: the job of the issue, our own synthetic fixture (a 100 x 40 x 30
//! block); no vendor material.
//!
//! Gate map (#9059): covers app::operation (rapid_stack, rapid_copies),
//! sim::verify (rapid_stack), app::posting (the gate).
//! Lane shape: all tests here run in seconds.

use camcraft_app::cl::{Move, MoveKind};
use camcraft_app::commands::{AddTool, CreateOperation, CreatePatternFolder, GenerateOperation, History, ImportModel, SetStock};
use camcraft_app::drilling::CycleChoice;
use camcraft_app::geometry::{Point3, cube};
use camcraft_app::model;
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::posting;
use camcraft_app::schema::PatternKind;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::Tool;
use camcraft_app::verify::Warning;

use super::low_hop_beside_9001::{HOLDER, WELLS, catalog_tool, drill, long_mill, slot};

/// One job: the wells ahead (their width and their floor) and the bore.
struct Job {
    wells: Option<(f64, f64)>,
    cycle: CycleChoice,
    y: f64,
    hop: f64,
    /// The bore is in a pattern folder, with copy 2 this far along Y.
    copy: Option<f64>,
}

const ISSUE: Job = Job { wells: Some((26.0, 10.0)), cycle: CycleChoice::Bore, y: 26.0, hop: 12.0, copy: None };

struct Found {
    warns: Vec<Warning>,
    moves: Vec<Move>,
    posted: Result<(), String>,
}

impl Found {
    /// The moves that the holder law names. No other finding is there.
    fn hits(&self) -> Vec<usize> {
        let at = |w: &Warning| if let Warning::ShankHit { at, .. } = *w { at } else { panic!("{w:?}") };
        self.warns.iter().map(at).collect()
    }

    /// The rapids along X for which `of` holds the distance.
    fn rapids(&self, of: impl Fn(f64) -> bool) -> Vec<usize> {
        let is = |m: &Move| m.kind == MoveKind::Rapid && of((m.to.x - m.from.x).abs());
        self.moves.iter().enumerate().filter(|(_, m)| is(m)).map(|(i, _)| i).collect()
    }
}

fn run(nose_radius: f64, job: &Job) -> Found {
    let world = camcraft_app::world::new_world();
    let mut history = History::default();
    let stock = StockShape::Box { dx: 100.0, dy: 40.0, dz: 30.0 };
    history.execute(&world, SetStock::new(&world, stock, Default::default()).expect("stock"));
    let (shank_d, shank_len, holder_d) = HOLDER;
    let bar = Tool { diameter: 10.0, nose_radius, flute_len: 8.0, shank_d, shank_len, holder_d, holder_len: 25.0, ..catalog_tool("BR-1000") };
    for (name, tool) in [("Mill", long_mill()), ("Bar", bar)] {
        history.execute(&world, AddTool::new(&world, name, tool).expect("tool"));
    }
    history.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-50.0, -20.0, 0.0), Point3::new(50.0, 20.0, 6.0))));
    let mut generate = |name: &str| history.execute(&world, GenerateOperation::new(&world, name).unwrap_or_else(|e| panic!("{name}: {e:?}")));
    let create = |name: &str, tool: &str, src: SrcRef, params: OpParams| {
        CreateOperation::new(&world, name, tool, src, params).unwrap_or_else(|e| panic!("{name}: {e:?}"))
    };
    let mut other = History::default();
    for ((width, floor), (name, x, _)) in job.wells.into_iter().flat_map(|w| WELLS.map(|well| (w, well))) {
        let mut well = slot(x, width);
        if let OpParams::Slot { bottom_z, .. } = &mut well {
            *bottom_z = Height::fixed(floor);
        }
        other.execute(&world, create(name, "Mill", SrcRef::Stock, well));
        generate(name);
    }
    let mut bore = drill(job.y, job.hop, 5.0);
    if let OpParams::Drill { cycle, .. } = &mut bore {
        *cycle = job.cycle;
    }
    other.execute(&world, create("Bore1", "Bar", SrcRef::Entity("part".into()), bore));
    if let Some(by) = job.copy {
        let kind = PatternKind::Linear { dir: [0.0, by.signum(), 0.0], count: 2, spacing: by.abs() };
        other.execute(&world, CreatePatternFolder::new(&world, &kind, Default::default(), &["Bore1".to_owned()]).expect("folder"));
    }
    generate("Bore1");
    let tp = model::toolpath_of(&world, &model::find_by_name(&world, "Bore1").expect("op")).expect("path");
    let posted = posting::post_setup_unwritten(&world).map(|_| ()).map_err(|e| format!("{e:?}"));
    Found { warns: tp.warnings.clone(), moves: tp.path.moves.clone(), posted }
}

/// 0.4 mm is the nose of the catalog's bar.
#[test]
fn the_holder_of_a_boring_bar_through_the_block_holds_the_post() {
    for nose in [0.4, 0.0] {
        let found = run(nose, &ISSUE);
        let link = found.rapids(|dx| dx > 50.0);
        assert_eq!(link.len(), 1, "one hole-to-hole rapid");
        assert_eq!(found.hits(), link, "nose {nose}");
        let refusal = found.posted.expect_err("the holder goes through the wall");
        assert!(refusal.contains(&format!("shank/holder at move {}", link[0])), "nose {nose}: {refusal}");
    }
}

#[test]
fn a_boring_bar_that_hops_over_the_block_posts() {
    let found = run(0.4, &Job { hop: 31.0, ..ISSUE });
    assert_eq!(found.warns, vec![]);
    assert!(found.posted.is_ok(), "{:?}", found.posted);
}

/// A fine bore steps 1.5 mm off the wall at the bottom of the hole, and back. The holder has room for that in a well of 26 mm. In
/// one of 17.6 mm it is 0.8 mm clear before the step, and 0.7 mm in the wall after it. The machine of this job states no spindle
/// orientation, so no fine bore posts here: the findings are read, and the word of the refusal.
#[test]
fn the_step_of_a_fine_bore_puts_the_holder_into_the_wall() {
    let cycle = CycleChoice::fine_bore(1.5, 0.0).expect("shift");
    for nose in [0.4, 0.0] {
        for (width, clear) in [(26.0, true), (17.6, false)] {
            let found = run(nose, &Job { wells: Some((width, 7.0)), cycle, hop: 31.0, ..ISSUE });
            let steps = found.rapids(|dx| (dx - 1.5).abs() < 1e-6);
            assert_eq!(steps.len(), 4, "off the wall and back, for each hole");
            assert_eq!(found.hits(), if clear { vec![] } else { steps }, "nose {nose}, width {width}");
            let refusal = found.posted.expect_err("no spindle orientation");
            assert_eq!(refusal.contains("shank/holder"), !clear, "nose {nose}, width {width}: {refusal}");
        }
    }
}

/// The holder is 0.5 mm clear of the raw block at the first place. Copy 2 is 3 mm nearer: its holder goes 2.5 mm into the
/// block, and its cutter is 2.5 mm clear of it.
#[test]
fn the_holder_of_a_boring_bar_is_read_at_each_copy() {
    let job = |copy: Option<f64>| Job { wells: None, y: 30.5, copy, ..ISSUE };
    for nose in [0.4, 0.0] {
        for copy in [None, Some(3.0)] {
            let found = run(nose, &job(copy));
            assert_eq!(found.warns, vec![], "nose {nose}, copy {copy:?}");
            assert!(found.posted.is_ok(), "nose {nose}, copy {copy:?}: {:?}", found.posted);
        }
        let found = run(nose, &job(Some(-3.0)));
        let link = found.rapids(|dx| dx > 50.0);
        assert!(link.len() == 1 && found.hits().contains(&link[0]), "nose {nose}: {:?}", found.warns);
        // The rapid straight down to the first hole is read at a copy too (#9281).
        let down = found.moves.iter().position(|m| m.kind == MoveKind::Rapid && m.to.z < m.from.z).expect("a rapid down");
        assert!(found.hits().contains(&down), "nose {nose}: {:?}", found.warns);
        assert!(found.posted.expect_err("copy 2 is in the block").contains("shank/holder"), "nose {nose}");
    }
}
