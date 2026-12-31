//! Where a pair of parallels stands in a vise, in numbers: for a vise with one fixed
//! jaw and a self-centering one, in each quarter, by each way that the setup page
//! moves them. The middle of the pair is the middle of the stock between the jaws,
//! and each bar is against its jaw.
//! Provenance: our own fixtures; a pair against both jaws is plain vise practice.

use super::*;
use camcraft_app::commands::{vise_follow::StockInVise, vise_raise::RaiseInVise, vise_refit::TurnInVise};
use camcraft_app::vise::ViseStyle;

/// The part and a stock 80 x 50 x 30 about X 6, Y 4, on Z 0, in Setup1.
fn job() -> (World, History) {
    let mesh = cube(Point3::new(-24.0, -16.0, 1.0), Point3::new(36.0, 24.0, 27.0));
    let (world, mut h) = bare(Some(mesh), None, StockShape::Box { dx: 80.0, dy: 50.0, dz: 30.0 });
    activate(&world, &mut h, "Setup1");
    h.execute(&world, stock(&world, 80.0, 50.0, at(6.0, 4.0, 0.0)));
    (world, h)
}

fn stock(world: &World, dx: f64, dy: f64, to: Location) -> SetStock {
    SetStock::new(world, StockShape::Box { dx, dy, dz: 30.0 }, to).expect("stock")
}

/// The box of fixture `name` as its steel stands: `[min x, max x, min y, max y, min z, max z]`.
fn steel(world: &World, name: &str) -> [f64; 6] {
    let b = model::entity_world_aabb(world, &model::find_by_name(world, name).expect("there")).expect("steel");
    [b.min.x, b.max.x, b.min.y, b.max.y, b.min.z, b.max.z]
}

/// The pair as it must stand: against the stock's sides across the jaws, on the vise
/// floor, its top under the stock. Else what is wrong.
fn wrong(world: &World, bars: &str, turn: f64) -> Option<String> {
    let s = model::stock_world_aabb_for(world, Some("Setup1")).expect("a stock");
    let across_y = (turn / 90.0).round() as i64 % 2 == 0;
    let (want, k) = if across_y { ((s.min.y, s.max.y), 2) } else { ((s.min.x, s.max.x), 0) };
    let b = steel(world, bars);
    let off = |a: f64, b: f64| (a - b).abs() > 0.02;
    (off(b[k], want.0) || off(b[k + 1], want.1) || off(b[5], s.min.z)).then(|| {
        format!("the pair stands from {:.3} to {:.3}, top {:.3}; the stock from {:.3} to {:.3}, low {:.3}", b[k], b[k + 1], b[5], want.0, want.1, s.min.z)
    })
}

fn rows(centred: bool, door: &str) -> Vec<String> {
    let size = vise::presets().find(|s| matches!(s.style, ViseStyle::SelfCentering(_)) == centred && s.max_opening >= 100.0).expect("a vise");
    let mut out = Vec::new();
    for turn in [0.0, 90.0, 180.0, 270.0] {
        let (world, mut h) = job();
        let cmd = InsertVise::new(&world, &size.half_open(), Some("Setup1"), VisePlacement::FitStockTurned(turn)).expect("fits");
        let name = cmd.name().to_owned();
        h.execute(&world, cmd);
        h.execute(&world, RaiseInVise::new(&world, Some("Setup1"), &name, 20.0).expect("raises"));
        let bars = fixture::tagged(&world, Some("Setup1")).into_iter().map(|(n, _)| n).find(|n| *n != name).expect("a pair");
        let mut lies = turn;
        if door != "above the jaws" {
            assert_eq!(wrong(&world, &bars, turn), None, "the input state: {} at {turn}", size.label);
        }
        match door {
            "above the jaws" => {}
            "put in the vise" => {
                h.execute(&world, stock(&world, 74.0, 56.0, at(9.0, -2.0, 2.0)));
                h.execute(&world, SeatFixture::new(&world, &name).expect("seats"));
            }
            "stock" => {
                let step = StockInVise::new(&world, Some("Setup1"), stock(&world, 74.0, 56.0, at(9.0, -2.0, 2.0)));
                assert!(step.stayed().is_empty(), "{:?}", step.stayed());
                h.execute(&world, step);
            }
            _ => {
                h.execute(&world, TurnInVise::new(&world, "Setup1", [0.0, 0.0, 90.0], TurnPivot::PartCentre).expect("turns"));
                lies = turn;
            }
        }
        let held = of(&world, Level::Hold).len();
        let word = wrong(&world, &bars, lies);
        println!("PAIR {} turn {turn} {door}: vise {:?} opening {:.3} pair {:?} holds {held} {}", size.label, pose(&world, &name), opening(&world, &name), steel(&world, &bars), word.as_deref().unwrap_or("right"));
        out.extend(word.map(|w| format!("{} at {turn}, {door}: {w} (holds {held})", size.label)));
    }
    out
}

#[test]
fn the_ways_of_the_page_take_the_pair_to_the_middle_of_the_jaws() {
    let bad: Vec<String> = [false, true].iter().flat_map(|c| ["put in the vise", "stock", "turn"].into_iter().flat_map(|d| rows(*c, d))).collect();
    assert!(bad.is_empty(), "{bad:#?}");
}

/// #9422: a self-centering vise has its place between the jaws, not at one of them.
#[test]
fn above_the_jaws_puts_the_pair_in_the_middle_of_the_jaws() {
    let bad: Vec<String> = [false, true].iter().flat_map(|c| rows(*c, "above the jaws")).collect();
    assert!(bad.is_empty(), "{bad:#?}");
}
