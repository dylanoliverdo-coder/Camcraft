//! Chains of up to four setups in each shape: each setup with a cut, without, with a cut that is off or
//! with a probe; with each source, picked or not, in the same hold or turned. The metal in each setup is
//! measured one time for a shape ([`super::metal`]), and each way to give steel, brass or no word is
//! compared with [`super::law`]. Each answer is pressed.
//! Provenance: our own tests.

use std::collections::BTreeSet;
use std::sync::atomic::{AtomicUsize, Ordering};

use camcraft_app::commands::piece_material::{give_material, keep_own_stock};
use camcraft_app::commands::{History, SetStockMaterial};
use camcraft_app::stock_one_piece::{Piece, pieces};

use super::doc::*;
use super::law::{Law, Row, law};
use super::metal::{Does, Shape, bodies, document};

type M = Option<camcraft_app::tools::WorkMaterial>;

/// `run` for each number under `n`, on the threads of the machine; the sums.
pub fn on_threads<const N: usize>(n: usize, run: impl Fn(usize) -> [usize; N] + Sync) -> [usize; N] {
    let (next, mut sum) = (AtomicUsize::new(0), [0; N]);
    let part = || {
        let mut sum = [0; N];
        while let Some(i) = Some(next.fetch_add(1, Ordering::Relaxed)).filter(|i| *i < n) {
            sum.iter_mut().zip(run(i)).for_each(|(a, b)| *a += b);
        }
        sum
    };
    std::thread::scope(|s| {
        let threads = std::thread::available_parallelism().map_or(4, |n| n.get().min(16));
        let all: Vec<_> = (0..threads).map(|_| s.spawn(part)).collect();
        for part in all {
            let part = part.join().unwrap_or_else(|e| std::panic::resume_unwind(e));
            sum.iter_mut().zip(part).for_each(|(a, b)| *a += b);
        }
    });
    sum
}

/// Each chain of `n` setups. `all`: each thing that a setup can do, and a block of another height for an
/// empty one; else only a cut and nothing.
fn chains(n: usize, all: bool) -> Vec<Vec<Shape>> {
    let does = if all { vec![Does::Nothing, Does::Cuts, Does::Off, Does::Probes] } else { vec![Does::Nothing, Does::Cuts] };
    let mut out = vec![Vec::new()];
    for i in 0..n {
        let mut links = Vec::new();
        for does in &does {
            let plain = Shape { does: *does, picked: None, turned: false, high: false, copy: false };
            if i == 0 {
                links.push(plain);
                continue;
            }
            for (picked, turned) in [(None, false), (None, true), (Some(true), false), (Some(true), true), (Some(false), false)] {
                links.push(Shape { picked, turned, ..plain });
                if all && *does == Does::Nothing && picked == Some(true) {
                    links.push(Shape { picked, turned, high: true, ..plain });
                }
            }
        }
        out = out.iter().flat_map(|chain: &Vec<Shape>| links.iter().map(|l| [chain.clone(), vec![*l]].concat())).collect();
    }
    out
}

fn rows(chain: &[Shape], words: &[M]) -> Vec<Row> {
    let row = |(i, (s, m)): (usize, (&Shape, &M))| Row {
        says: m.map(|m| m.label().to_owned()),
        has_stock: true,
        cuts: s.does == Does::Cuts,
        own_picked: i > 0 && s.picked == Some(true),
        on_the_page: i > 0 && s.picked.map_or(s.turned, |own| !own),
    };
    chain.iter().zip(words).enumerate().map(row).collect()
}

/// What the check must say.
fn must(chain: &[Shape], words: &[M]) -> Law {
    law(&rows(chain, words), &bodies(chain)).unwrap_or_else(|| panic!("not measured: {chain:#?}: {:?}", bodies(chain)))
}

fn number(setup: &str) -> usize {
    setup.trim_start_matches("Setup").parse::<usize>().expect("a number") - 1
}

/// What the app says, in the same form.
fn found(d: &Doc) -> (Vec<Piece>, Law) {
    let all = pieces(&d.w);
    let held = all.iter().flat_map(|p| p.differing().into_iter().map(|s| (number(&s.setup), number(&p.against(s).expect("a reference").setup)))).collect();
    let warned = all.iter().filter(|p| !p.is_held()).flat_map(|p| p.silent()).map(|s| number(&s.setup)).collect();
    (all, (held, warned))
}

/// Press each answer of each piece: it takes the hold or the warning away, and an undo brings it back.
/// The own stock is offered for the first setup where the pick ends it, by a job of the shape after it.
fn answers(d: &mut Doc, all: &[Piece], chain: &[Shape], words: &[M]) -> usize {
    let mut pressed = 0;
    for piece in all {
        let on: Vec<usize> = piece.0.iter().map(|s| number(&s.setup)).collect();
        let held = piece.is_held();
        let ends = |(pairs, warned): &Law| !on.iter().any(|i| pairs.contains_key(i) || !held && warned.contains(i));
        for m in piece.materials() {
            give_material(&d.w, &mut d.h, piece, m).expect("a material");
            assert!(ends(&found(d).1), "{} on {words:?}, {chain:#?}", m.label());
            d.undo(1);
            pressed += 1;
        }
        let own = |at: &[usize]| {
            let mut after = chain.to_vec();
            at.iter().for_each(|i| after[*i].picked = Some(true));
            must(&after, words)
        };
        let wrong: Vec<usize> = if held { piece.differing() } else { piece.silent() }.iter().map(|s| number(&s.setup)).collect();
        let page = |at: usize| on.iter().copied().rfind(|i| *i <= at && !(chain[*i].picked.map_or(chain[*i].turned, |own| !own))).unwrap_or(on[0]);
        let turned = |at: usize| on.iter().copied().rev().filter(move |i| *i < at && chain[*i].turned);
        let can: Vec<usize> = wrong.iter().flat_map(|at| [page(*at), *at].into_iter().chain(turned(*at))).filter(|i| *i != on[0] && chain[*i].picked != Some(true)).collect();
        let expect = can.iter().copied().find(|i| ends(&own(&[*i])));
        assert_eq!(piece.with_own_stock().map(number), expect, "{words:?}, {chain:#?}");
        let steps = d.h.done_len();
        if let Some(own) = piece.with_own_stock() {
            keep_own_stock(&d.w, &mut d.h, piece, own).unwrap_or_else(|e| panic!("{own}: {e}, {chain:#?}"));
        } else if piece.problem().contains("for each setup that is another piece") {
            on.iter().skip(1).for_each(|i| d.own(i + 1));
        } else {
            assert!(can.is_empty(), "no word of the own stock: {}, {chain:#?}", piece.problem());
            continue;
        }
        assert!(ends(&found(d).1), "the own stock on {words:?}, {chain:#?}");
        d.undo(d.h.done_len() - steps);
        pressed += 1;
        assert!(pieces(&d.w).contains(piece), "the undo");
    }
    pressed
}

/// Each way to give the words. `every`: the answers on each so many of them.
fn walk(chains: &[Vec<Shape>], every: usize) -> [usize; 5] {
    on_threads(chains.len(), |n| {
        let chain = &chains[n];
        let mut d = document(chain);
        for (i, s) in chain.iter().enumerate() {
            match s.does {
                Does::Nothing => {}
                Does::Cuts | Does::Off => d.face(i + 1),
                Does::Probes => super::metal::probe(&mut d, i + 1),
            }
            if s.does == Does::Off {
                d.suppress(i + 1, true);
            }
        }
        let mut sum = [1, 0, 0, 0, 0];
        for way in 0..3_usize.pow(u32::try_from(chain.len()).expect("a few")) {
            let words: Vec<M> = (0..chain.len()).map(|i| [STEEL, BRASS, None][way / 3_usize.pow(u32::try_from(i).expect("a few")) % 3]).collect();
            for (i, m) in words.iter().enumerate() {
                // A pick of the word that is there is refused.
                if let Ok(pick) = SetStockMaterial::of(&d.w, Some(&name(i + 1)), *m) {
                    d.h.execute(&d.w, pick);
                }
            }
            d.h = History::default();
            let (all, says) = found(&d);
            assert_eq!(says, must(chain, &words), "{words:?} on {chain:#?}, {:?}", bodies(chain));
            sum[1] += 1;
            sum[2] += usize::from(!says.0.is_empty());
            sum[3] += usize::from(!says.1.is_empty());
            if (n + way).is_multiple_of(every) {
                sum[4] += answers(&mut d, &all, chain, &words);
            }
        }
        sum
    })
}

/// All chains of two setups, each 5th one of three with all that a setup can do, and each 40th one of four
/// with a cut or nothing.
#[test]
fn chains_of_up_to_four_setups_by_the_metal_that_is_measured() {
    let some = |n, all, step| chains(n, all).into_iter().step_by(step).collect::<Vec<_>>();
    let all = [some(2, true, 1), some(3, true, 5), some(4, false, 41)].concat();
    let sum = walk(&all, 7);
    println!("shapes, chains, held, with a warning, answers: {sum:?}");
    assert!(sum[0] == all.len() && sum[2] > 1000 && sum[3] > 1000 && sum[4] > 1000, "{sum:?}");
}

/// The same on every chain, and each answer on every one.
#[test]
#[ignore = "half an hour of processor time: run it by hand after a change of the rule"]
fn all_chains_and_all_answers() {
    let all = [chains(2, true), chains(3, true), chains(4, false)].concat();
    let sum = walk(&all, 1);
    println!("shapes, chains, held, with a warning, answers: {sum:?}");
    assert!(sum[0] == all.len() && sum[2] > 10_000 && sum[3] > 10_000 && sum[4] > 10_000, "{sum:?}");
}

/// Each body is measured: the numbers of the first shapes, as the reviews gave them.
#[test]
fn the_metal_is_read_from_the_body() {
    let s = |does, picked, turned| Shape { does, picked, turned, high: false, copy: false };
    let into = |chain: &[Shape], i: usize| bodies(chain)[i].clone().map(|b| (b.block, b.cuts));
    let first = s(Does::Cuts, None, false);
    // Past an empty setup with an own stock: the body that Setup1 cut.
    assert_eq!(into(&[first, s(Does::Nothing, Some(true), false), first], 2), Some((0, BTreeSet::from([0]))));
    // The same, turned: the block of Setup2 that nothing cut.
    assert_eq!(into(&[first, s(Does::Nothing, Some(true), true), first], 2), Some((1, BTreeSet::new())));
    // Two cuts, and the first blank that nothing cut.
    assert_eq!(into(&[first, first, first], 2), Some((0, BTreeSet::from([0, 1]))));
    assert_eq!(into(&[s(Does::Nothing, None, false), first, first], 2), Some((1, BTreeSet::from([1]))));
}
