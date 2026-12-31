//! #8351: main's decision kept for a turned operation. A nose ride of a
//! tool that leads with -Z cuts toward the chuck; before #8351 every
//! ride cut away from it. Where that changes the program - this op's own
//! ride, or a ride ahead of it whose cuts this op's rapids are judged
//! against - the op is also generated as the walk away from the chuck
//! would make it: the same kernel, picks and laws, against the program
//! ahead walked that way too. Its refusal stands for the op: a
//! generation error in its own words, or a held post (`RapidInStock`
//! read on the nearest rapid of the path that posts, with a path note
//! that names main's own rapid and says whose verdict it is). The posted
//! path is never changed. The shop rule kept is that a rapid never enters uncut
//! material (machine-tool handbooks); our own design, no vendor material
//! consulted.

use super::*;
use crate::rest::TurnedAhead;
use crate::turning::CutWay;

/// The way a shadow job walks a nose ride, and whether it stops at the
/// walk (a ride ahead, read for its cuts only).
#[derive(Clone, Copy, Debug)]
pub(in crate::operation) struct Walk {
    pub(in crate::operation) way: CutWay,
    pub(in crate::operation) only: bool,
}

/// The op as main generates it, and the turning program ahead with each
/// ride toward the chuck replaced by the job that walks it away.
pub(in crate::operation) struct Shadow {
    main: GenJob,
    ahead: Vec<(TurnedAhead, Option<GenJob>)>,
}

/// Whether `params` is a nose ride that `tool` cuts toward the chuck:
/// the rides #8351 changed (the generation stamp's own test).
fn toward_chuck(params: &OpParams, tool: &crate::tools::Tool) -> bool {
    crate::posting::nose::nose_ride_inside(params).is_some()
        && matches!(tool.kind, crate::tools::ToolKind::Turning | crate::tools::ToolKind::Bore)
        && crate::posting::nose::cut_way(tool) == CutWay::TowardChuck
}

/// Leads the path note of a `RapidInStock` that holds the post for main's
/// walk (`held_as_main`); the post names main's rapid by it.
pub const MAIN_KEPT: &str = "Held for safety:";

/// [`super::collect_job`] for a generation: with the shadow of a turned
/// op. Only generation runs it; post-time readers never use it.
pub fn collect_generating(world: &World, op: &Operation, op_name: &str) -> Result<GenJob, GenError> {
    let mut job = super::super::collect_job(world, op, op_name)?;
    job.shadow = of(world, op, op_name, &job);
    Ok(job)
}

/// The note of `path` that holds its rapid move `at` for main's walk.
#[must_use]
pub fn kept_note(path: &Toolpath, at: usize) -> Option<&str> {
    let key = format!("{MAIN_KEPT} rapid move {at} ");
    path.notes.iter().find(|n| n.starts_with(&key)).map(String::as_str)
}

/// The shadow of a turned op `job`, when its own ride or a ride ahead of
/// it cuts toward the chuck; `None` when main's program is this one.
fn of(world: &World, op: &Operation, op_name: &str, job: &GenJob) -> Option<Box<Shadow>> {
    if op.params.kind().info().section != super::super::kinds::Section::Turning {
        return None;
    }
    let away = |only| Some(Walk { way: CutWay::AwayFromChuck, only });
    let order = crate::setup::operation_order(world);
    let mut differs = toward_chuck(&op.params, &job.tool);
    let ahead: Vec<(TurnedAhead, Option<GenJob>)> = crate::rest::turned_ahead_named(world, op_name, op.setup.as_deref())
        .into_iter()
        .map(|(name, head)| {
            let walk = order
                .iter()
                .find(|(n, _)| *n == name)
                .and_then(|(_, e)| crate::model::operation_of(world, e))
                .filter(|a| crate::posting::nose::nose_ride_inside(&a.params).is_some())
                .and_then(|a| super::super::job::collect_walk(world, &a, &name, away(true)).ok())
                .filter(|j| toward_chuck(&j.params, &j.tool));
            differs |= walk.is_some();
            (head, walk)
        })
        .collect();
    if !differs {
        return None;
    }
    let walk = if toward_chuck(&op.params, &job.tool) { away(false) } else { None };
    let main = super::super::job::collect_walk(world, op, op_name, walk).ok()?;
    Some(Box::new(Shadow { main, ahead }))
}

/// Run `job`, then its shadow: main's refusal of the op is the op's.
pub(super) fn dispatch(mut job: GenJob) -> Result<(Toolpath, Vec<Warning>), GenError> {
    let shadow = job.shadow.take();
    let kind = job.params.kind();
    let (mut path, mut warns) = super::v2::dispatch(job)?;
    // Main runs for a head held by its own law too: main's generation
    // refusal replaces the held post (a pick main refuses, say).
    if let Some(s) = shadow {
        s.keep_main(kind, &mut path, &mut warns)?;
    }
    Ok((path, warns))
}

impl Shadow {
    fn keep_main(self: Box<Self>, kind: OpType, path: &mut Toolpath, warns: &mut Vec<Warning>) -> Result<(), GenError> {
        let Shadow { mut main, ahead } = *self;
        main.turned_ahead = ahead
            .into_iter()
            .map(|(head, walk)| match walk.map(super::v2::dispatch) {
                Some(Ok((p, _))) if !p.moves.is_empty() => TurnedAhead { moves: p.moves, ..head },
                _ => head,
            })
            .collect();
        main.settle_prior();
        // Main refuses the op at generation: its words stand.
        let (main_path, main_warns) = super::v2::dispatch(main)?;
        held_as_main(kind, path, warns, &main_path, main_warns)
    }
}

/// Main's held post kept on the head (`warns`, on `path`): nothing when
/// the head is held already; `RapidInStock` on the head's nearest rapid
/// for each of main's, with a note naming main's rapid; a generation
/// refusal quoting main's first held warning when none of them is one.
fn held_as_main(kind: OpType, path: &mut Toolpath, warns: &mut Vec<Warning>, main_path: &Toolpath, main_warns: Vec<Warning>) -> Result<(), GenError> {
    if warns.iter().any(Warning::blocks_post) {
        return Ok(());
    }
    let held: Vec<Warning> = main_warns.into_iter().filter(Warning::blocks_post).collect();
    let mut kept: Vec<(usize, Vec<usize>)> = Vec::new();
    for w in &held {
        if let Warning::RapidInStock { at } = *w {
            let near = nearest_rapid(path, main_path, at);
            match kept.iter_mut().find(|(h, _)| *h == near) {
                Some((_, ats)) if !ats.contains(&at) => ats.push(at),
                Some(_) => {}
                None => kept.push((near, vec![at])),
            }
        }
    }
    for (near, ats) in &kept {
        warns.push(Warning::RapidInStock { at: *near });
        path.notes.push(kept_text(*near, main_path, ats));
    }
    match held.first() {
        Some(w) if !warns.iter().any(Warning::blocks_post) => Err(GenError::Invalid(format!(
            "{kind}: the same ride walked away from the chuck is held ({w}), and this one is held with it"
        ))),
        _ => Ok(()),
    }
}

/// The note for head rapid `near`, held for main's rapids `ats`: main's
/// verdict, with each rapid's role and points (Z, radius; mm).
fn kept_text(near: usize, main: &Toolpath, ats: &[usize]) -> String {
    let cuts: Vec<usize> = main.moves.iter().enumerate().filter(|(_, m)| m.kind != crate::cl::MoveKind::Rapid).map(|(i, _)| i).collect();
    let one = |at: usize| {
        let role = match (cuts.first(), cuts.last()) {
            _ if at == 0 => "opening rapid, move 0".to_owned(),
            (Some(&first), _) if at < first => format!("approach rapid, move {at}"),
            (_, Some(&last)) if at > last => format!("exit rapid, move {at}"),
            _ => format!("rapid move {at} between cuts"),
        };
        let r = |p: Point3| p.x.hypot(p.y);
        match main.moves.get(at) {
            Some(m) => format!("{role} (Z {:.3} r {:.3} -> Z {:.3} r {:.3}, mm)", m.from.z, r(m.from), m.to.z, r(m.to)),
            None => role,
        }
    };
    let named: Vec<String> = ats.iter().map(|a| one(*a)).collect();
    let verb = if named.len() == 1 { "travels" } else { "travel" };
    format!(
        "{MAIN_KEPT} rapid move {near} holds the post, because the same ride cut away from the chuck rapids \
         through stock: its {} {verb} through stock. Move {near} is this path's rapid nearest it; none of this \
         path's own rapids is in stock. Set a start or exit pick in air, or clear that stock with an earlier \
         operation",
        named.join(" and ")
    )
}

/// The rapid of `head` nearest move `at` of `main`: the least of the
/// farthest any point of that move stands from it (move 0 when it has
/// none). Main's opening rapid is the head's opening rapid, which takes
/// its place; a rapid the two paths share keeps main's index; on a tie
/// the shortest rapid stands.
fn nearest_rapid(head: &Toolpath, main: &Toolpath, at: usize) -> usize {
    const TIE: f64 = 1e-9;
    let opening = |p: &Toolpath| p.moves.first().is_some_and(|m| m.kind == crate::cl::MoveKind::Rapid);
    if at == 0 && opening(main) && opening(head) {
        return 0;
    }
    let Some(m) = main.moves.get(at) else { return 0 };
    let same = |a: Point3, b: Point3| (a - b).dot(a - b) <= TIE * TIE;
    if head.moves.get(at).is_some_and(|h| h.kind == m.kind && same(h.from, m.from) && same(h.to, m.to)) {
        return at;
    }
    let lerp = |t: f64| Point3::new(m.from.x + (m.to.x - m.from.x) * t, m.from.y + (m.to.y - m.from.y) * t, m.from.z + (m.to.z - m.from.z) * t);
    let samples: Vec<Point3> = (0..=8).map(|k| lerp(f64::from(k) / 8.0)).collect();
    let dist = |p: Point3, a: Point3, b: Point3| {
        let (v, w) = (b - a, p - a);
        let l2 = v.dot(v);
        let t = if l2 > 0.0 { (w.dot(v) / l2).clamp(0.0, 1.0) } else { 0.0 };
        let d = p - Point3::new(a.x + v.x * t, a.y + v.y * t, a.z + v.z * t);
        d.dot(d).sqrt()
    };
    let len = |h: &crate::cl::Move| (h.to - h.from).dot(h.to - h.from);
    head.moves
        .iter()
        .enumerate()
        .filter(|(_, h)| h.kind == crate::cl::MoveKind::Rapid)
        .map(|(j, h)| (j, samples.iter().map(|p| dist(*p, h.from, h.to)).fold(0.0, f64::max), len(h)))
        .fold(None, |best: Option<(usize, f64, f64)>, (j, d, l)| match best {
            Some((_, bd, bl)) if bd < d - TIE || ((d - bd).abs() <= TIE && bl <= l) => best,
            _ => Some((j, d, l)),
        })
        .map_or(0, |(j, _, _)| j)
}

#[cfg(test)]
#[path = "shadow_tests.rs"]
mod tests;
