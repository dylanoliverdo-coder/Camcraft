//! Usual jobs of a first setup, on a stock of its own: the way that a shop holds a
//! part, placed by the fit of the program or by hand where it belongs. None of them
//! is held. And random jobs: a stock that changes, or a part that turns, takes a
//! fitted vise along to a place that the check calls right.
//! Provenance: our own fixtures over plain clamping practice.

use super::*;
use camcraft_app::commands::{Command, vise_follow::StockInVise, vise_raise::RaiseInVise, vise_refit::TurnInVise};
use camcraft_app::vise::ViseStyle;

const BOX: StockShape = StockShape::Box { dx: 80.0, dy: 50.0, dz: 30.0 };

/// A part 60 x 40 x 26 in `shape`, in Setup1, with nothing round it.
fn job(shape: StockShape) -> (World, History) {
    let mesh = cube(Point3::new(-30.0, -20.0, 1.0), Point3::new(30.0, 20.0, 27.0));
    let (world, mut h) = bare(Some(mesh), None, shape);
    activate(&world, &mut h, "Setup1");
    (world, h)
}

fn fitted(world: &World, h: &mut History, p: &ViseParams, turn: f64) -> Option<String> {
    let cmd = InsertVise::new(world, p, Some("Setup1"), VisePlacement::FitStockTurned(turn)).ok()?;
    let name = cmd.name().to_owned();
    h.execute(world, cmd);
    Some(name)
}

fn add(world: &World, h: &mut History, a: &Accessory, to: AccessoryPlacement) {
    h.execute(world, InsertAccessory::new(world, a, Some("Setup1"), to).expect("accessory"));
}

fn kind(k: &str) -> Accessory {
    Accessory::default_of(k).expect("a kind")
}

/// The holds of Setup1, in words.
fn holds(world: &World) -> Vec<String> {
    of(world, Level::Hold).into_iter().filter(|f| f.setup == "Setup1").map(|f| f.text()).collect()
}

fn free(world: &World, what: &str) {
    assert!(holds(world).is_empty(), "{what}: {:?}", holds(world));
}

/// Jaws with a step `deep` mm high, as of a vise with stamped teeth.
fn stepped(p: &ViseParams, deep: f64) -> ViseParams {
    let mut p = p.clone();
    if let ViseStyle::SelfCentering(sc) = &mut p.style {
        (sc.lip_height, sc.lip_depth, sc.grip_depth, sc.grip_width) = (0.0, 0.0, deep, 1.5);
    }
    p
}

/// Each listed vise, on a block and on a round, in each quarter; self-centering ones
/// with their own jaws and with a step of 3 mm; then on parallels.
#[test]
fn each_listed_vise_fits_and_is_not_held() {
    let mut seen = 0;
    for shape in [BOX, StockShape::Cylinder { diameter: 60.0, height: 30.0 }] {
        for size in vise::presets() {
            for turn in [0.0, 90.0, 180.0, 270.0] {
                let mut kinds = vec![size.half_open()];
                if matches!(size.style, ViseStyle::SelfCentering(_)) {
                    kinds.push(stepped(&size.half_open(), 3.0));
                }
                for p in kinds {
                    let (world, mut h) = job(shape.clone());
                    let Some(name) = fitted(&world, &mut h, &p, turn) else { continue };
                    let what = format!("{} at {turn} on {shape:?}", size.label);
                    free(&world, &what);
                    seen += 1;
                    if let Ok(up) = RaiseInVise::new(&world, Some("Setup1"), &name, 22.0) {
                        h.execute(&world, up);
                        free(&world, &format!("{what}, on parallels"));
                    }
                }
            }
        }
    }
    assert!(seen > 60, "{seen}");
}

/// Held without a vise: clamps on the table, a plate, blocks, a chuck, an imported
/// vise alone and with a stop beside the part.
#[test]
fn a_part_held_without_a_vise_is_not_held_up() {
    let clamp = |world: &World, h: &mut History| {
        for y in [-45.0, 45.0] {
            add(world, h, &kind("strap_clamp"), AccessoryPlacement::At(at(0.0, y, 0.0)));
        }
    };
    let (world, mut h) = job(BOX);
    clamp(&world, &mut h);
    free(&world, "clamps on the table");

    let (world, mut h) = job(BOX);
    let params = plate::preset("12 x 12 in").expect("preset").params();
    h.execute(&world, InsertPlate::new(&world, &params, Some("Setup1"), PlatePlacement::At(at(-150.0, -150.0, 0.0))).expect("plate"));
    clamp(&world, &mut h);
    free(&world, "a plate and clamps");

    let (world, mut h) = job(BOX);
    for x in [-25.0, 25.0] {
        add(&world, &mut h, &Accessory::Block { length: 20.0, width: 40.0, height: 20.0 }, AccessoryPlacement::At(at(x, 0.0, -20.0)));
    }
    clamp(&world, &mut h);
    free(&world, "two blocks and clamps");

    let (world, mut h) = job(StockShape::Cylinder { diameter: 60.0, height: 30.0 });
    add(&world, &mut h, &kind("three_jaw_chuck"), AccessoryPlacement::OnStock);
    free(&world, "a round in a chuck");

    for stop in [false, true] {
        let (world, mut h) = job(BOX);
        for (n, y) in [("jaw back", 25.0), ("jaw front", -45.0)] {
            h.execute(&world, ImportModel::from_mesh(n, cube(Point3::new(-50.0, y, -20.0), Point3::new(50.0, y + 20.0, 12.0))));
            h.execute(&world, TagFixture::new(&world, n, Some("Setup1")).expect("tag"));
        }
        if stop {
            add(&world, &mut h, &Accessory::Block { length: 10.0, width: 20.0, height: 25.0 }, AccessoryPlacement::At(at(45.0, 0.0, 0.0)));
        }
        free(&world, if stop { "an imported vise and a stop" } else { "an imported vise" });
    }
}

/// A sum that repeats: the jobs of a seed are the same on each machine.
struct Dice(u64);

impl Dice {
    fn roll(&mut self, n: u64) -> u64 {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 33) % n
    }

    fn mm(&mut self, low: f64, high: f64) -> f64 {
        low + (high - low) * self.roll(1001) as f64 / 1000.0
    }
}

/// What a fixture is and where it stands, for a comparison to the last bit.
fn picture(world: &World) -> Vec<String> {
    let mut all: Vec<String> =
        fixture::tagged(world, Some("Setup1")).iter().map(|(n, e)| format!("{n} {:?} {:?}", model::transform_of(world, e), fixture::def_of(world, e))).collect();
    all.sort();
    all
}

#[test]
fn a_vise_that_went_along_stands_right_and_one_undo_takes_all_back() {
    let mut d = Dice(27);
    let sizes: Vec<ViseParams> = vise::presets().map(|s| s.half_open()).collect();
    let (mut went, mut stayed, mut refused) = (0, 0, 0);
    for k in 0..160 {
        let block = |d: &mut Dice| StockShape::Box { dx: d.mm(62.0, 110.0), dy: d.mm(42.0, 90.0), dz: d.mm(28.0, 45.0) };
        let (world, mut h) = job(block(&mut d));
        let mut p = sizes[d.roll(sizes.len() as u64) as usize].clone();
        if d.roll(2) == 0 {
            p = stepped(&p, d.mm(0.5, 4.0));
        }
        let turn = 90.0 * d.roll(4) as f64;
        let Some(name) = fitted(&world, &mut h, &p, turn) else { continue };
        if d.roll(2) == 0
            && let Ok(up) = RaiseInVise::new(&world, Some("Setup1"), &name, d.mm(1.0, 25.0))
        {
            h.execute(&world, up);
        }
        free(&world, &format!("job {k} before"));
        let was = picture(&world);
        let step: Box<dyn Command> = if d.roll(2) == 0 {
            let to = at(d.mm(-3.0, 3.0), d.mm(-3.0, 3.0), d.mm(-4.0, 1.0));
            let step = StockInVise::new(&world, Some("Setup1"), SetStock::new(&world, block(&mut d), to).expect("stock"));
            if !step.stayed().is_empty() {
                stayed += 1;
                continue;
            }
            Box::new(step)
        } else {
            let turn = [[0.0, 0.0, 90.0], [0.0, 0.0, 180.0], [180.0, 0.0, 0.0], [0.0, 180.0, 0.0]][d.roll(4) as usize];
            match TurnInVise::new(&world, "Setup1", turn, TurnPivot::PartCentre) {
                Ok(step) => Box::new(step),
                Err(_) => {
                    refused += 1;
                    assert_eq!(picture(&world), was, "job {k}: a refusal changes nothing");
                    continue;
                }
            }
        };
        step.apply(&world);
        went += 1;
        free(&world, &format!("job {k} after"));
        step.invert(&world);
        assert_eq!(picture(&world), was, "job {k}: undo");
        free(&world, &format!("job {k} undone"));
    }
    assert!(went > 60, "went {went}, stayed {stayed}, refused {refused}");
}

/// The part turned over and turned a quarter in the vise of Setup2, on the stock
/// that Setup1 faced: 64 x 53.72 becomes 53.72 x 64, so the vise that was closed on
/// 53.72 opens to 64. Its height does not change, and one undo takes all back.
#[test]
fn a_quarter_turn_in_the_second_setup_closes_the_vise_on_the_machined_stock() {
    let (world, mut h) = bare(None, Some(AlignPreset::FlipX), RAW);
    activate(&world, &mut h, "Setup1");
    op(&world, &mut h, "Top", SrcRef::Stock, face(27.0));
    activate(&world, &mut h, "Setup2");
    let cmd = InsertVise::new(&world, &low_vise(12.0), Some("Setup2"), VisePlacement::FitStock).expect("fits");
    let name = cmd.name().to_owned();
    h.execute(&world, cmd);
    let (before, wide) = (pose(&world, &name), opening(&world, &name));
    assert!(near(wide, 53.72), "{wide}");
    let low = held_stock::held(&world, Some("Setup2")).expect("known").expect("taken over").whole().expect("box").min.z;
    assert!(near(before.z, low), "on the faced side: {} {low}", before.z);
    h.execute(&world, TurnInVise::new(&world, "Setup2", [0.0, 0.0, 90.0], TurnPivot::PartCentre).expect("turns"));
    assert!(near(opening(&world, &name), 64.0), "{}", opening(&world, &name));
    assert!(near(pose(&world, &name).z, before.z), "the same height");
    assert!(of(&world, Level::Hold).is_empty(), "{:?}", seat_check::findings(&world));
    assert!(h.undo(&world));
    assert!(near(opening(&world, &name), 53.72) && near(pose(&world, &name).y, before.y));
}
