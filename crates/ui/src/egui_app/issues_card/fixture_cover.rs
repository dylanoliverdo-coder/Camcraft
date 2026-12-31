//! #6372: which bodies the Fixture check covered. The check judges every
//! operation's path against the steel of its own setup (the tagged
//! models and the machine table); this lists what that was, beside the
//! verdict. It never claims more than was judged: when the row did not run
//! nothing is covered; a setup with no judged operation covers none of its
//! bodies; a model with no geometry has no box and is named as not checked.
//! Display only: the post gate reads none of this.
//! Provenance: our own code over `camcraft_app::fixture`; no HSMWorks material.

use camcraft_app::{fixture, setup};

use super::checks::Verdict;
use crate::state::State;

/// The count behind the short readout: one `Copy` word pair.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Cover {
    pub checked: usize,
    pub not_checked: usize,
}

impl Cover {
    /// "3 bodies checked", "3 of 5 bodies checked", "no bodies".
    pub(crate) fn short(self) -> String {
        let total = self.checked + self.not_checked;
        match (total, self.not_checked) {
            (0, _) => "no bodies".to_owned(),
            (_, 0) => format!("{} {} checked", total, noun(total)),
            _ => format!("{} of {} {} checked", self.checked, total, noun(total)),
        }
    }
}

fn noun(n: usize) -> &'static str {
    if n == 1 { "body" } else { "bodies" }
}

/// The bodies of one Fixture check, by name.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Coverage {
    pub checked: Vec<String>,
    /// Each body the check did not judge, with the reason.
    pub not_checked: Vec<(String, &'static str)>,
}

impl Coverage {
    pub(crate) fn cover(&self) -> Cover {
        Cover { checked: self.checked.len(), not_checked: self.not_checked.len() }
    }

    /// #6372: the Fixture row's cause when no hit was found but a body was
    /// skipped: each skipped body and why. `None` when every body was checked.
    pub(crate) fn partial_cause(&self) -> Option<String> {
        if self.not_checked.is_empty() {
            return None;
        }
        let list: Vec<String> = self.not_checked.iter().map(|(n, why)| format!("{n} ({why})")).collect();
        Some(format!("Not checked: {}.", list.join(", ")))
    }

    /// The names, for the hover: what was checked, then what was not and why.
    pub(crate) fn names_text(&self) -> String {
        let mut out = String::new();
        if !self.checked.is_empty() {
            out.push_str(&format!("Checked: {}", self.checked.join(", ")));
        }
        for (name, why) in &self.not_checked {
            if !out.is_empty() {
                out.push('\n');
            }
            out.push_str(&format!("Not checked: {name} ({why})"));
        }
        if out.is_empty() {
            out.push_str("No body stands in the fixture check.");
        }
        out
    }
}

/// The coverage of a Fixture row with `verdict`; `judged` holds the setup
/// of each operation the check judged.
pub(crate) fn of(state: &State, judged: &[Option<String>], verdict: Verdict) -> Coverage {
    let w = &state.world;
    let names = setup::names(w);
    let ctxs: Vec<Option<&str>> = if names.is_empty() { vec![None] } else { names.iter().map(|n| Some(n.as_str())).collect() };
    let mut out = Coverage::default();
    for ctx in ctxs {
        let ran = verdict != Verdict::DidNotRun;
        let used = judged.iter().any(|j| setup::effective(w, j.as_deref()) == setup::effective(w, ctx));
        let unreadable = fixture::unreadable_for(w, ctx);
        let table = fixture::table_box(w, ctx).map(|_| match ctx {
            Some(s) if names.len() > 1 => format!("{} ({s})", fixture::MACHINE_TABLE),
            _ => fixture::MACHINE_TABLE.to_owned(),
        });
        let bodies = fixture::tagged(w, ctx).into_iter().map(|(n, _)| n);
        for name in bodies.chain(table.clone()) {
            let why = if !ran {
                Some("the check did not run")
            } else if !used {
                Some("no operation of its setup was judged")
            } else if unreadable.contains(&name) {
                Some("no geometry to read")
            } else {
                None
            };
            match why {
                Some(why) => out.not_checked.push((name, why)),
                None => out.checked.push(name),
            }
        }
    }
    out
}
