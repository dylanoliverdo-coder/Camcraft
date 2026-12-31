//! Random commands over four setups, with undo, redo and save and open between them. After each one
//! the post is held exactly where the text of the project has such a pair ([`super::oracle`]), and
//! the hold names each setup of it.
//! Provenance: our own tests.

use std::collections::BTreeSet;

use camcraft_app::commands::CreateSetup;
use camcraft_app::commands::operation::ReorderSetup;
use camcraft_app::commands::{AlignPartToSetup, DeleteEntity, DeleteOperation, DeleteSetup, EditOperationParams, SetOperationSetup, SetSetupStockSource};
use camcraft_app::operation::SrcRef;
use camcraft_app::setup_stock::StockSource;
use camcraft_app::stock_one_piece::pieces;
use camcraft_app::tools::WorkMaterial;
use camcraft_app::{commands::CreateOperation, model, setup};

use super::doc::*;
use super::oracle;

struct Dice(u64);

impl Dice {
    fn roll(&mut self, of: usize) -> usize {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        usize::try_from(self.0 >> 33).expect("a small number") % of
    }
}

/// The command of the roll, where the program takes it. What it was, for the report.
fn step(d: &mut Doc, dice: &mut Dice, made: &mut usize) -> Option<String> {
    let setups = setup::names(&d.w);
    let s = setups[dice.roll(setups.len())].clone();
    let i: usize = s.trim_start_matches("Setup").parse().expect("a number");
    let ops: Vec<String> = setup::operation_order(&d.w).into_iter().map(|(n, _)| n).collect();
    let op = (!ops.is_empty()).then(|| ops[dice.roll(ops.len())].clone());
    let m = [STEEL, BRASS, Some(WorkMaterial::Copper), None][dice.roll(4)];
    macro_rules! run {
        ($command:expr) => {{
            let command = $command.ok()?;
            d.h.execute(&d.w, command);
        }};
    }
    Some(match dice.roll(20) {
        0..=2 => {
            d.material(i, m);
            format!("{m:?} for the stock of {s}")
        }
        3 | 4 => {
            d.document(m);
            format!("{m:?} for the document")
        }
        5..=7 => {
            let source = [StockSource::Own, StockSource::FromPrevious, StockSource::FromPrevious][dice.roll(3)];
            run!(SetSetupStockSource::new(&d.w, &s, source));
            format!("{source:?} for {s}")
        }
        8 => {
            run!(DeleteEntity::new(&d.w, &setup::stock_entity_name(&d.w, Some(&s))));
            format!("the stock of {s} is deleted")
        }
        9 => {
            let dz = [20.0, 20.0, 30.0][dice.roll(3)];
            d.block(i, dz);
            format!("a stock of {dz} for {s}")
        }
        10 if setups.len() < 5 => {
            let from = (dice.roll(2) == 0).then_some(s.as_str());
            run!(CreateSetup::new(&d.w, None, from));
            format!("a new setup from {from:?}")
        }
        11 if setups.len() > 2 => {
            run!(DeleteSetup::new(&d.w, &s));
            format!("{s} is deleted")
        }
        12 => {
            let to = dice.roll(setups.len());
            run!(ReorderSetup::new(&d.w, &s, to));
            format!("{s} to place {to}")
        }
        13 | 14 => {
            d.on(i);
            *made += 1;
            let face = camcraft_app::operation::KindInfo::ALL.iter().position(|k| k.label == "Face").expect("kind");
            run!(CreateOperation::new(&d.w, &format!("New{made}"), "T", SrcRef::Stock, camcraft_app::operation::seed_params(face)));
            format!("New{made} in {s}")
        }
        15 => {
            let op = op?;
            let off = model::find_by_name(&d.w, &op).and_then(|e| model::operation_of(&d.w, &e)).is_some_and(|op| !op.suppressed);
            run!(EditOperationParams::with_suppressed(&d.w, &op, off));
            format!("{op} off: {off}")
        }
        16 => {
            let op = op?;
            run!(SetOperationSetup::new(&d.w, &op, Some(&s)));
            format!("{op} to {s}")
        }
        17 => {
            let op = op?;
            run!(DeleteOperation::new(&d.w, &op));
            format!("{op} is deleted")
        }
        18 => {
            let turn = [Some([180.0, 0.0, 0.0]), None][dice.roll(2)];
            match turn {
                Some(turn) => run!(AlignPartToSetup::angles(&d.w, &s, turn)),
                None => run!(AlignPartToSetup::new(&d.w, &s, None)),
            }
            format!("{s} turned {turn:?}")
        }
        _ => {
            super::answers::press(d, dice.roll(4))?
        }
    })
}

/// Held exactly where a pair is, and the lines name each one. The metal is measured where `measured`; else
/// only the holds of #9632 are asked. The second word: whether it was measured.
fn judge(d: &Doc, said: &[String], measured: bool) -> (bool, bool) {
    let pieces = pieces(&d.w);
    let here: BTreeSet<(String, String)> = pieces.iter().flat_map(|p| p.differing().into_iter().map(|s| (s.setup.clone(), p.against(s).expect("a reference").setup.clone()))).collect();
    assert!(oracle::of_the_pages(d).iter().all(|(s, _)| here.iter().any(|(t, _)| s == t)), "a hold of #9632 is gone after {said:#?}");
    let quiet: BTreeSet<String> = pieces.iter().filter(|p| !p.is_held()).flat_map(|p| p.silent().into_iter().map(|s| s.setup.clone())).collect();
    let law = Some(()).filter(|()| measured).and_then(|()| oracle::law(d));
    let known = law.is_some();
    if let Some(law) = law {
        assert_eq!(law, (here.clone(), quiet), "after {said:#?}");
    }
    let pairs = here;
    assert_eq!(camcraft_app::stock_one_piece::Reading::of(&d.w).warnings(None).len(), pieces.iter().filter(|p| !p.is_held()).count());
    let lines: Vec<String> = super::held::problems(&d.w);
    assert_eq!(lines.is_empty(), pairs.is_empty());
    assert!(pairs.iter().all(|(a, b)| lines.iter().any(|l| l.contains(a.as_str()) && l.contains(b.as_str()))), "{lines:?}, {pairs:?}");
    (!pairs.is_empty(), known)
}

/// The project without the active setup: on `main` the undo of a deleted setup names the one that
/// counts for active, also where the stored name is of a deleted one.
fn text(project: &str) -> String {
    project.lines().filter(|l| !l.contains("\"active_setup\"")).collect::<Vec<_>>().join("\n")
}

/// How often it was held, free, undone, had four setups, and was measured.
fn one_chain(seed: u64) -> [usize; 5] {
    let mut dice = Dice(9632 + seed);
    let mut sum = [0; 5];
    let mut d = Doc::blocks(&[STEEL, BRASS, None]);
    d.part();
    if seed.is_multiple_of(2) {
        // A chain with a cut in each setup.
        d.takes(2);
        d.takes(3);
        (1..=3).for_each(|i| d.face(i));
    }
    let (mut said, mut made) = (Vec::new(), 0);
    for n in 0..40 {
        match dice.roll(12) {
            0 => {
                let (steps, before) = (1 + dice.roll(3), d.text());
                let back = (0..steps).take_while(|_| d.h.undo(&d.w)).count();
                judge(&d, &said, false);
                if dice.roll(2) == 0 {
                    (0..back).for_each(|_| assert!(d.h.redo(&d.w)));
                    assert!(text(&d.text()) == text(&before), "redo after {said:#?}");
                }
                sum[2] += 1;
                said.push(format!("undo {back}"));
            }
            1 => {
                d.reopen();
                said.push("saved and opened".to_owned());
            }
            _ => {
                let Some(what) = step(&mut d, &mut dice, &mut made) else { continue };
                said.push(what);
            }
        }
        let (held, known) = judge(&d, &said, n % 8 == 7);
        sum[usize::from(!held)] += 1;
        sum[4] += usize::from(known);
        // The gate says it, and under its own name.
        if held && sum[0] % 20 == 0 {
            let gate = camcraft_app::posting::verification_report(&d.w);
            assert!(gate.kind_names().contains(&Some("one_piece_two_materials")));
        }
        sum[3] += usize::from(setup::names(&d.w).len() > 3);
    }
    sum
}

#[test]
fn the_post_is_held_exactly_where_a_pair_is() {
    let [held, free, undone, chains, measured] = super::chains::on_threads(250, |seed| one_chain(seed as u64));
    println!("held {held}, free {free}, undone {undone}, with four setups or more {chains}, with the metal measured {measured}");
    assert!(held > 600 && free > 3000 && undone > 400 && chains > 1000 && measured > 200, "{held} {free} {undone} {chains} {measured}");
}
