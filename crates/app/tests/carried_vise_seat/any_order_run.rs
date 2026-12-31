//! One run of `any_order`: the document, and the shadow of what CamCraft placed in it.
//! Provenance: our own tests.

use std::collections::BTreeMap;

use super::super::*;
use super::shadow::{Dice, Picture, Stands, across, bars_in, is_box, is_imported, lowest, picture, stock};
use camcraft_app::commands::Command;
use camcraft_app::seat_check::facts::{On, vise_facts};
use camcraft_app::vise::ViseStyle;

/// A vise that CamCraft placed, the bars in it by name, and the stock, at that time.
pub(super) type Mine = (Stands, Picture, [f64; 6]);

/// What CamCraft placed, and the bars that a step of it made: for which vise, and how they
/// stood then. A thing is in it from the step that made it, and never by its looks.
#[derive(Clone, Default)]
pub(super) struct Shadow {
    pub(super) vises: BTreeMap<String, Mine>,
    pub(super) made: BTreeMap<String, (String, Stands)>,
}

pub(super) struct Run {
    pub(super) w: World,
    pub(super) h: History,
    pub(super) d: Dice,
    pub(super) mine: Shadow,
    /// The shadow of each step that can be undone, and of each that can be redone.
    pub(super) past: Vec<Shadow>,
    pub(super) future: Vec<Shadow>,
    pub(super) seen: BTreeMap<&'static str, usize>,
}

impl Run {
    pub(super) fn count(&mut self, what: &'static str) {
        *self.seen.entry(what).or_default() += 1;
    }

    pub(super) fn now(&self, setup: &str, vise: &str) -> Option<Mine> {
        let p = picture(&self.w, setup);
        let v = p.get(vise)?.clone();
        let bars = bars_in(&p, &v).into_iter().filter_map(|n| p.get(&n).cloned().map(|s| (n, s))).collect();
        Some((v, bars, stock(&self.w, setup)?.0))
    }

    pub(super) fn is_mine(&self, setup: &str, vise: &str) -> bool {
        self.mine.vises.get(vise).is_some_and(|m| self.now(setup, vise).as_ref() == Some(m))
    }

    /// What a step may move or take out beside a vise: the bars that CamCraft made and that
    /// nobody touched.
    pub(super) fn bars_of_mine(&self, before: &Picture) -> Vec<String> {
        self.mine.made.iter().filter(|(n, (_, s))| before.get(*n) == Some(s)).map(|(n, _)| n.clone()).collect()
    }

    /// The user touched `name`: it is the user's, and the vise that had it too.
    pub(super) fn touched(&mut self, name: &str) {
        self.mine.vises.retain(|v, m| v != name && !m.1.contains_key(name));
        self.mine.made.remove(name);
    }

    /// The user moved `name`, and what is mounted on it went along.
    pub(super) fn moved_by_hand(&mut self, name: &str, before: &Picture) {
        let mut all = vec![name.to_owned()];
        while let Some(n) = all.pop() {
            self.touched(&n);
            all.extend(before.iter().filter(|(_, s)| s.on.as_ref() == Some(&n)).map(|(r, _)| r.clone()));
        }
    }

    /// The user deleted `name`: no bars are made for a new vise with its name.
    pub(super) fn deleted(&mut self, name: &str) {
        self.touched(name);
        self.mine.made.retain(|_, (v, _)| v != name);
    }

    /// A step of CamCraft ran over the fixtures `before`: the bars in `own` stand where it
    /// put them, and new bars are made for `vise`.
    pub(super) fn went(&mut self, setup: &str, before: &Picture, own: &[String], vise: Option<&str>) {
        let now = picture(&self.w, setup);
        for n in own {
            match (now.get(n), self.mine.made.get_mut(n)) {
                (Some(s), Some(m)) => m.1 = s.clone(),
                _ => drop(self.mine.made.remove(n)),
            }
        }
        if let Some(v) = vise {
            for (n, s) in now.iter().filter(|(n, s)| s.bars.is_some() && !before.contains_key(*n)) {
                self.mine.made.insert(n.clone(), (v.to_owned(), s.clone()));
            }
        }
    }

    pub(super) fn execute(&mut self, cmd: impl Command + 'static) {
        self.past.push(self.mine.clone());
        self.future.clear();
        self.h.execute(&self.w, cmd);
    }

    pub(super) fn put_down(&mut self, setup: &str, vises: &[String]) {
        for v in vises {
            if let Some(m) = self.now(setup, v) {
                self.mine.vises.insert(v.clone(), m);
            }
        }
    }

    /// The page and the check say the same of every vise.
    pub(super) fn agrees(&mut self, setup: &'static str, k: u64, step: &str) {
        let what = || format!("job {k}, {setup}, after {step}");
        let found = seat_check::findings(&self.w);
        let p = picture(&self.w, setup);
        // What ends below the machine table, by the boxes.
        let table = fixture::table_box(&self.w, Some(setup)).map(|t| t.max.z);
        let low: Vec<String> = p.iter().filter(|(_, s)| table.is_some_and(|t| t - lowest(s) > 1e-3)).map(|(n, _)| n.clone()).collect();
        let mut said: Vec<String> = fixture::below_the_table(&self.w, Some(setup)).into_iter().map(|(n, _)| n).collect();
        said.sort();
        assert_eq!(said, low, "{}: the table at {table:?}", what());
        for f in vise_facts(&self.w, Some(setup)) {
            let v = &p[&f.vise];
            let against = found.iter().any(|s| s.setup == setup && (s.fixture == f.vise || bars_in(&p, v).contains(&s.fixture)));
            assert!(!(against && f.sound().is_some()), "{}: {f:?}", what());
            // Of an imported shape, and beside one between the jaws, there is no word.
            if is_imported(v) {
                assert!(!f.built && f.seat.is_none() && f.wide.is_none() && f.above.is_none(), "{}: {f:?}", what());
                *self.seen.entry("imported vise").or_default() += 1;
                continue;
            }
            assert!(f.sound().is_none() || !bars_in(&p, v).iter().any(|n| is_imported(&p[n])), "{}: {f:?}", what());
            let boxed = held_stock::taken(&self.w, Some(setup)).is_none() && is_box(&self.w, setup);
            assert!(f.sound().is_none() || (boxed && self.is_mine(setup, &f.vise)), "{}: a word on what nobody knows: {f:?}", what());
            let Some((b, _)) = stock(&self.w, setup) else {
                assert!(f.seat.is_none());
                continue;
            };
            let Some(seat) = f.sound() else { continue };
            // By hand: both jaws at the faces of the box, stock along the jaws, and what
            // carries it at its lowest face.
            let q = v.vise.as_ref().expect("a vise");
            let (along, over) = across(&v.at, &b).unwrap_or_else(|| panic!("{}: skew and sound", what()));
            let jaws = if matches!(q.style, ViseStyle::Standard) { (-q.opening, 0.0) } else { (-0.5 * q.opening, 0.5 * q.opening) };
            let near = |a: f64, b: f64| (a - b).abs() <= 1.1e-3;
            assert!(near(over.0, jaws.0) && near(over.1, jaws.1), "{}: {over:?} in {jaws:?}", what());
            assert!(along.1.min(0.5 * q.jaw_width) - along.0.max(-0.5 * q.jaw_width) > 0.0, "{}: nothing along the jaws", what());
            let under = match &seat.on {
                On::Steel { height, .. } => *height,
                _ => 0.0,
            };
            assert!(near(v.at.pos.z + under, b[2]), "{}: {f:?} at {:?}, stock {b:?}", what(), v.at.pos);
            let reach = q.jaw_height - q.seat_height();
            assert!(near(seat.grip, (v.at.pos.z + reach).min(b[5]) - b[2]), "{}: {seat:?}", what());
            assert!(f.above.is_some_and(|a| near(a, b[5] - v.at.pos.z - reach)), "{}", what());
            *self.seen.entry("sound").or_default() += 1;
        }
    }
}
