//! Any order of steps over one to three vises, parallels and two setups. After each
//! step: nothing that the user placed went along with a stock; what the page says of a
//! hold agrees with the seat check, and with a reading of the box by hand; no two
//! fixtures share a space that did not before; a step that is refused or only planned
//! leaves the saved file as it was, byte for byte.
//! The shadow here is its own: it writes down what CamCraft placed at the time, strikes it
//! out at each touch of the user, and asks no record of the document. Bars are in it from the
//! step that made them, for one vise. So: only a vise, and bars in the shadow, move with a
//! step or are taken out, whatever equal bars stand there; and a good word stands only on a
//! vise in the shadow that holds a plain box and has no finding. "Put the part in the vise"
//! moves the steel in that vise, as before, and takes nothing out.
//! Provenance: our own tests.

use std::collections::BTreeMap;

use super::*;
use camcraft_app::commands::{
    Command, DeleteEntity, DeleteFixture, InsertFixture, InsertPlate, MoveFixture, PlaceOnPlate, PlatePlacement, TurnFixture, UpdateModel, vise_follow::StockInVise, vise_raise::RaiseInVise, vise_refit::TurnInVise, vise_turn_place::TurnAndPlace,
};
use camcraft_app::fixture_library::{DatumChoice, entry_from_model};
use camcraft_app::seat_check::facts::vise_facts;
use camcraft_app::vise::ViseStyle;
use camcraft_app::vise_print::Fit;

#[path = "any_order_alone.rs"]
mod alone;
#[path = "any_order_run.rs"]
mod run;
#[path = "any_order_shadow.rs"]
mod shadow;
use run::{Run, Shadow};
use shadow::{Dice, bars_in, clashes, differ, flanged, imported, picture, ribbed, table_at};

const SETUPS: [&str; 2] = ["Setup1", "Setup2"];

fn job(k: u64, steps: u64) -> BTreeMap<&'static str, usize> {
    let mut d = Dice(k.wrapping_mul(7919).wrapping_add(31));
    let side = [60.0, 80.0, 100.0, 150.0, 240.0];
    // One in six is the model: with a rib under it, or with a flange.
    let block = |d: &mut Dice| {
        let plain = StockShape::Box { dx: d.of(&side).unwrap_or(60.0), dy: d.of(&side).unwrap_or(60.0), dz: d.mm(20, 40) };
        if d.roll(6) == 0 { StockShape::FromModel { source: "part".into() } } else { plain }
    };
    let first = block(&mut d);
    let part = if d.roll(2) == 0 { ribbed() } else { flanged() };
    let (w, h) = bare(Some(part), (d.roll(2) == 0).then_some(AlignPreset::FlipX), first);
    if d.roll(2) == 0 {
        table_at(&w, d.mm(-60, -20));
    }
    let mut r = Run { w, h, d, mine: Shadow::default(), past: Vec::new(), future: Vec::new(), seen: BTreeMap::new() };
    r.h = History::default();
    for _ in 0..steps {
        let setup = SETUPS[usize::from(r.d.roll(4) == 0)];
        activate_quietly(&mut r, setup);
        let before = picture(&r.w, setup);
        let others = picture(&r.w, SETUPS[usize::from(setup == SETUPS[0])]);
        let file = project::save_text(&r.w).expect("saves");
        let bar_stocks = stocks_from(&r.w, &before);
        let vises: Vec<String> = before.iter().filter(|(_, s)| s.vise.is_some()).map(|(n, _)| n.clone()).collect();
        let bars: Vec<String> = before.iter().filter(|(_, s)| s.bars.is_some()).map(|(n, _)| n.clone()).collect();
        let any: Vec<String> = before.keys().cloned().collect();
        let own_bars = r.bars_of_mine(&before);
        let step: &'static str;
        let mut refused = false;
        let mut whole: Option<Vec<String>> = None;
        // Without a vise there is little to do: mostly CamCraft places one.
        let pick = if vises.is_empty() && r.d.roll(3) > 0 { 0 } else { r.d.roll(40) };
        match pick {
            0..=2 if vises.len() < 3 => {
                let all: Vec<ViseParams> = vise::presets().map(|s| s.half_open()).collect();
                let mut p = r.d.of(&all).expect("listed");
                if let ViseStyle::SelfCentering(sc) = &mut p.style
                    && r.d.roll(3) > 0
                {
                    (sc.lip_height, sc.lip_depth, sc.grip_depth, sc.grip_width) = (0.0, 0.0, 3.0, 1.5);
                }
                let turn = 90.0 * r.d.roll(4) as f64;
                if r.d.roll(3) == 0 {
                    step = "a vise by position";
                    let to = at(r.d.mm(-250, 250), r.d.mm(-60, 60), 0.0);
                    let cmd = InsertVise::new(&r.w, &p, Some(setup), VisePlacement::At(to)).expect("a place");
                    r.execute(cmd);
                } else if r.d.roll(3) == 0 {
                    step = "turn and place";
                    match TurnAndPlace::new(&r.w, setup, &p, turn) {
                        Ok(cmd) => {
                            whole = Some(cmd.moved().to_vec());
                            let (new, all) = (cmd.vise().to_owned(), mine_of(&r, setup, &vises));
                            let mine: Vec<String> = cmd.turned().iter().map(|c| c.vise.clone()).filter(|v| all.contains(v)).collect();
                            r.execute(cmd);
                            r.went(setup, &before, &own_bars, None);
                            r.put_down(setup, &mine);
                            r.put_down(setup, &[new]);
                        }
                        Err(_) => refused = true,
                    }
                } else {
                    step = "a fitted vise";
                    match InsertVise::new(&r.w, &p, Some(setup), VisePlacement::FitStockTurned(turn)) {
                        Ok(cmd) => {
                            let name = cmd.name().to_owned();
                            r.execute(cmd);
                            r.put_down(setup, &[name]);
                        }
                        Err(_) => refused = true,
                    }
                }
            }
            3..=6 | 28..=31 => {
                step = "stock";
                let to = at(r.d.mm(-4, 4), r.d.mm(-4, 4), r.d.mm(-2, 2));
                let set = SetStock::new(&r.w, block(&mut r.d), to).expect("a stock");
                let mine = mine_of(&r, setup, &vises);
                let cmd = StockInVise::new(&r.w, Some(setup), set);
                assert_eq!(project::save_text(&r.w).expect("saves"), file, "job {k}: a plan of the stock");
                let moved = cmd.moved().to_vec();
                // Nothing that the user placed: a vise that is not CamCraft's, bars that it did
                // not make.
                let free: Vec<String> = mine.iter().chain(&own_bars).cloned().collect();
                assert!(moved.iter().all(|n| free.contains(n)), "job {k}: {moved:?} went, {free:?} are CamCraft's");
                if !moved.is_empty() {
                    r.count("followed");
                }
                whole = Some(moved.clone());
                r.execute(cmd);
                r.went(setup, &before, &own_bars, None);
                let went: Vec<String> = mine.into_iter().filter(|v| moved.contains(v) || r.now(setup, v).is_some_and(|m| m.0 == r.mine.vises[v].0 && Fit::stands(&r.w, v))).collect();
                r.put_down(setup, &went);
            }
            7..=9 => {
                step = "turn the part";
                let deg = [[0.0, 0.0, 90.0], [0.0, 0.0, 180.0], [180.0, 0.0, 0.0], [0.0, 180.0, 0.0]][r.d.roll(4) as usize];
                let mine = mine_of(&r, setup, &vises);
                match TurnInVise::new(&r.w, setup, deg, TurnPivot::PartCentre) {
                    Ok(cmd) => {
                        whole = Some(cmd.moved().to_vec());
                        let went: Vec<String> = cmd.refitted().iter().map(|c| c.vise.clone()).filter(|v| mine.contains(v)).collect();
                        r.execute(cmd);
                        r.went(setup, &before, &own_bars, None);
                        r.put_down(setup, &went);
                        r.count("turned");
                    }
                    Err(_) => refused = true,
                }
            }
            10 | 11 | 24..=27 => {
                step = "raise";
                // Of the ones that CamCraft placed first: there a raise can go.
                let mine = mine_of(&r, setup, &vises);
                let Some(v) = r.d.of(if mine.is_empty() { &vises } else { &mine }) else { continue };
                let mine = r.is_mine(setup, &v);
                match RaiseInVise::new(&r.w, Some(setup), &v, r.d.mm(0, 20)) {
                    Ok(cmd) => {
                        whole = Some(cmd.moved().to_vec());
                        r.execute(cmd);
                        let now = picture(&r.w, setup);
                        assert!(bars_in(&now, &now[&v]).len() <= 1, "job {k}: a second pair in {v}");
                        r.went(setup, &before, &own_bars, Some(&v));
                        if mine {
                            r.put_down(setup, &[v]);
                        }
                        r.count("raised");
                    }
                    Err(_) => refused = true,
                }
            }
            12 | 13 => {
                step = "place";
                let Some(n) = r.d.of(&any) else { continue };
                let mut to = before[&n].at;
                match r.d.roll(3) {
                    0 => to.pos.x += r.d.mm(-60, 60),
                    1 => to.pos.y += r.d.mm(-5, 5),
                    _ => to.pos.z += r.d.mm(-3, 3),
                }
                let cmd = if r.d.roll(2) == 0 { MoveFixture::new(&r.w, &n, to) } else { MoveFixture::locating(&r.w, &n, to) };
                // Also where it stands already: the user placed it.
                r.execute(cmd.expect("a place"));
                r.moved_by_hand(&n, &before);
            }
            14 => {
                step = "quarter turn of a fixture";
                let Some(n) = r.d.of(&any) else { continue };
                let cmd = TurnFixture::new(&r.w, &n, 2, 90.0).expect("turns");
                r.execute(cmd);
                r.moved_by_hand(&n, &before);
            }
            15 => {
                step = "typed opening";
                let Some(v) = r.d.of(&vises) else { continue };
                let open = r.d.of(&side).unwrap_or(60.0) + r.d.mm(0, 3);
                match SetVise::opening(&r.w, &v, open) {
                    Ok(cmd) => {
                        r.execute(cmd);
                        r.touched(&v);
                    }
                    Err(_) => refused = true,
                }
            }
            16 => {
                step = "import over it";
                let Some(n) = r.d.of(if r.d.0.is_multiple_of(2) { &vises } else { &any }) else { continue };
                let mut steel = before[&n].steel.clone();
                // More steel at the side, only a small block that has no jaws, or the very same.
                let block = cube(Point3::new(200.0, 0.0, 0.0), Point3::new(210.0, 10.0, 10.0));
                match r.d.roll(3) {
                    0 => steel.extend(block.facets.iter().copied()),
                    1 => steel = cube(Point3::new(-5.0, -35.0, -60.0), Point3::new(5.0, -25.0, -50.0)).facets.to_vec(),
                    _ => {}
                }
                let cmd = UpdateModel::new(&r.w, &n, Mesh::from_facets(steel)).expect("imports");
                r.execute(cmd);
                r.touched(&n);
            }
            17 => {
                step = "put the part in the vise";
                let Some(v) = r.d.of(&vises) else { continue };
                match SeatFixture::new(&r.w, &v) {
                    Ok(cmd) => {
                        whole = Some(cmd.moved().to_vec());
                        r.execute(cmd);
                        assert!(!imported(&before).any(|(n, _)| *n == v), "job {k}: the sizes of an imported shape say nothing");
                        r.went(setup, &before, &own_bars, None);
                        // With an imported pair in it nobody knows how it holds.
                        if !bars_in(&before, &before[&v]).iter().any(|n| imported(&before).any(|(i, _)| i == n)) {
                            r.put_down(setup, &[v]);
                        }
                        r.count("seated");
                    }
                    Err(_) => refused = true,
                }
            }
            20 | 21 if r.d.roll(3) == 0 => {
                step = "bars by hand";
                let a = Accessory::Parallels { height: r.d.mm(5, 20), thickness: 3.0, length: r.d.mm(40, 160), spacing: r.d.of(&side).unwrap_or(60.0) - 6.0 };
                let to = at(r.d.mm(-140, 140), r.d.mm(-3, 3), r.d.mm(-20, 45));
                let cmd = InsertAccessory::new(&r.w, &a, Some(setup), AccessoryPlacement::At(to)).expect("bars");
                r.execute(cmd);
            }
            22 | 23 => {
                step = "type and type back";
                let Some(n) = r.d.of(&any) else { continue };
                let (from, mut to) = (before[&n].at, before[&n].at);
                to.pos.x += 7.0;
                for at in [to, from] {
                    let cmd = MoveFixture::new(&r.w, &n, at).expect("a place");
                    r.execute(cmd);
                    r.moved_by_hand(&n, &before);
                }
            }
            38 | 39 => {
                step = "mount on a grid";
                let steel: Vec<String> = any.iter().filter(|n| before[*n].vise.is_some() || before[*n].bars.is_some()).cloned().collect();
                let Some(n) = r.d.of(if own_bars.is_empty() { &steel } else { &own_bars }) else { continue };
                // The hole C3 is 125 mm from the corner on both sides: half of the time it is
                // under the very place where the thing stands already.
                let (on, off) = (before[&n].at.pos, if r.d.roll(2) == 0 { 0.0 } else { 500.0 });
                let p = plate::preset("400 x 300 mm").expect("listed").params();
                let cmd = InsertPlate::new(&r.w, &p, Some(setup), PlatePlacement::At(at(on.x - 125.0 + off, on.y - 125.0, on.z))).expect("a plate");
                let grid = cmd.name().to_owned();
                cmd.apply(&r.w);
                let mount = PlaceOnPlate::new(&r.w, &n, &grid, plate::MountAt::Hole("C3".into()), 0.0);
                cmd.invert(&r.w);
                let Ok(mount) = mount else { continue };
                r.execute(camcraft_app::commands::BatchCommand::new("mount on a grid", vec![Box::new(cmd), Box::new(mount)]));
                r.moved_by_hand(&n, &before);
            }
            18 if r.d.roll(3) == 0 => {
                step = "delete";
                let Some(n) = r.d.of(&any) else { continue };
                let cmd = DeleteFixture::new(&r.w, &n).expect("deletes");
                r.execute(cmd);
                r.deleted(&n);
            }
            32 | 33 => {
                // One that looks the same: beside the first, or in its place with its name.
                let Some(n) = r.d.of(if own_bars.is_empty() { &bars } else { &own_bars }) else { continue };
                let copy = entry_from_model(&r.w, &n, DatumChoice::ModelOrigin, None).expect("an entry");
                if r.d.roll(3) > 0 {
                    let Ok(cmd) = DeleteEntity::unreferenced(&r.w, &n) else { continue };
                    r.execute(cmd);
                    r.deleted(&n);
                }
                if r.d.roll(2) == 0 {
                    step = "equal bars by hand";
                    let a = before[&n].bars.clone().expect("bars");
                    let cmd = InsertAccessory::new(&r.w, &a, Some(setup), AccessoryPlacement::At(before[&n].at)).expect("bars");
                    r.execute(cmd);
                } else {
                    step = "bars from the library";
                    let cmd = InsertFixture::new(&r.w, &copy, Some(setup), before[&n].at).expect("a fixture");
                    r.execute(cmd);
                }
            }
            34 => {
                step = "bars as the stock of the other setup";
                let Some(n) = r.d.of(if own_bars.is_empty() { &bars } else { &own_bars }) else { continue };
                activate_quietly(&mut r, SETUPS[usize::from(setup == SETUPS[0])]);
                let cmd = SetStock::new(&r.w, StockShape::FromModel { source: n }, Location::default()).expect("a stock");
                r.execute(cmd);
                activate_quietly(&mut r, setup);
            }
            _ => {
                let redo = r.d.roll(2) == 0 && !r.future.is_empty();
                step = if redo { "redo" } else { "undo" };
                if redo {
                    assert!(r.h.redo(&r.w));
                    let was = std::mem::replace(&mut r.mine, r.future.pop().unwrap_or_default());
                    r.past.push(was);
                } else if !r.past.is_empty() {
                    assert!(r.h.undo(&r.w), "job {k}");
                    let was = std::mem::replace(&mut r.mine, r.past.pop().unwrap_or_default());
                    r.future.push(was);
                }
            }
        }
        if refused {
            assert_eq!(project::save_text(&r.w).expect("saves"), file, "job {k}: {step} was refused");
            r.count("refused");
            continue;
        }
        r.count(step);
        let now = picture(&r.w, setup);
        if let Some(said) = whole {
            let other = |n: &&String| now.get(*n) != before.get(*n) && before[*n].vise.is_none();
            if step == "put the part in the vise" {
                assert!(before.keys().all(|n| now.contains_key(n)), "job {k}: {step} took something out");
            } else {
                assert!(any.iter().filter(other).all(|n| own_bars.contains(n)), "job {k}: {step} touched steel that CamCraft did not make: {:?}", differ(&before, &now));
                assert_eq!(stocks_from(&r.w, &before), bar_stocks, "job {k}: {step} changed the stock of a setup");
            }
            assert_eq!(differ(&before, &now), said, "job {k}: {step} names each fixture that moved");
            assert!(imported(&before).all(|(n, s)| now.get(n) == Some(s)), "job {k}: {step} moved an imported shape or took it away");
            let was = clashes(&before);
            let new: Vec<_> = clashes(&now).into_iter().filter(|c| !was.contains(c)).collect();
            assert!(new.is_empty(), "job {k}: {step} brings {new:?} into one space");
            // Seen by the boxes: no vise comes over bars that were not in it.
            for v in vises.iter().filter(|_| step != "put the part in the vise") {
                let was = bars_in(&before, &before[v]);
                let over: Vec<String> = bars_in(&now, &now[v]).into_iter().filter(|n| before.contains_key(n) && !was.contains(n) && !own_bars.contains(n)).collect();
                assert!(over.is_empty(), "job {k}: {step} takes {v} over {over:?}");
            }
        }
        if !["undo", "redo"].contains(&step) {
            assert_eq!(picture(&r.w, SETUPS[usize::from(setup == SETUPS[0])]), others, "job {k}: {step} in {setup} moved steel of the other setup");
        }
        for s in SETUPS {
            r.agrees(s, k, step);
        }
    }
    r.seen
}

/// The vises that stand as CamCraft placed them, by the shadow.
fn mine_of(r: &Run, setup: &str, vises: &[String]) -> Vec<String> {
    vises.iter().filter(|v| r.is_mine(setup, v)).cloned().collect()
}

/// The stocks that are a copy of one of the fixtures `of`: place and shape.
fn stocks_from(w: &World, of: &shadow::Picture) -> Vec<(String, Location, Vec<Triangle>)> {
    let copy = |e: &flecs_ecs::prelude::Entity| matches!(model::stock_def_of(w, e), Some(StockShape::FromModel { source }) if of.contains_key(&source));
    let all = model::named_entities(w).into_iter().filter(|(_, e)| copy(e));
    all.map(|(n, e)| (n, model::transform_of(w, &e).unwrap_or_default(), model::facets_of(w, &e).map(|f| f.to_vec()).unwrap_or_default())).collect()
}

/// The active setup is where the stock is set; it is not a step of the job.
fn activate_quietly(r: &mut Run, setup: &str) {
    if let Ok(cmd) = ActivateSetup::new(&r.w, Some(setup)) {
        cmd.apply(&r.w);
    }
}

fn run(from: u64, jobs: u64, steps: u64) {
    let mut all: BTreeMap<&'static str, usize> = BTreeMap::new();
    for k in from..from + jobs {
        for (what, n) in job(k, steps) {
            *all.entry(what).or_default() += n;
        }
    }
    println!("{jobs} jobs of {steps} steps from {from}: {all:?}");
    for what in ["bars by hand", "type and type back", "followed", "turned", "raised", "seated", "sound", "refused", "turn and place", "import over it", "imported vise", "mount on a grid", "delete", "equal bars by hand", "bars from the library", "bars as the stock of the other setup", "undo", "redo"] {
        assert!(all.get(what).is_some_and(|n| *n > 0), "no {what}: {all:?}");
    }
}

#[test]
fn steps_in_any_order_keep_the_word_of_the_user_and_of_the_check() {
    run(0, 32, 30);
}

/// The long run: `CAMCRAFT_JOBS` jobs from `CAMCRAFT_FROM`. 400 take six minutes; a gate stops
/// a step that is silent for fifteen.
#[test]
#[ignore = "minutes: the same steps, many more jobs"]
fn many_steps_in_any_order() {
    let of = |k: &str, or: u64| std::env::var(k).ok().and_then(|v| v.parse().ok()).unwrap_or(or);
    run(of("CAMCRAFT_FROM", 1000), of("CAMCRAFT_JOBS", 400), 40);
}
