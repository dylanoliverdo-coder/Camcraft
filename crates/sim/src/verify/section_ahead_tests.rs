//! #7121: the sections of the planes ahead, cut on several threads; the fixture is the engraved letter of this module.
//!
//! Gate map (#7121): covers sim::verify (rest, section_ahead, sample_batch).

use super::*;
use crate::verify::rest::ahead::{CUT_AHEAD, THREADS};

/// One reading of the law on `n` threads, and the sections that other threads cut for it.
fn on(job: &Job, n: usize) -> (Vec<Warning>, ReachStats, usize) {
    THREADS.with(|t| t.set(n));
    CUT_AHEAD.with(|c| c.set(0));
    let (found, stats) = job.law();
    THREADS.with(|t| t.set(0));
    (found, stats, CUT_AHEAD.with(std::cell::Cell::get))
}

#[test]
fn the_law_on_four_threads_reads_what_it_reads_on_one() {
    // Ten levels of the letter, 24 moves each: many planes in one prismatic slab.
    let job = letter_job(O, 600, 10, 20, 24);
    let (one, one_stats, none) = on(&job, 1);
    let (four, four_stats, ahead) = on(&job, 4);
    assert_eq!(none, 0, "one thread cuts each section itself");
    assert!(ahead > one_stats.slices / 2 && ahead > 8, "{ahead} of {} sections were cut ahead", one_stats.slices);
    assert!(!one.is_empty());
    assert_eq!(four, one, "the findings and their order");
    assert_eq!(format!("{four_stats:?}"), format!("{one_stats:?}"), "the same reads");
}

#[test]
fn a_stop_ends_the_scan_before_its_first_batch() {
    let job = letter_job(O, 600, 10, 20, 24);
    let flag = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(true));
    let _scope = crate::stop::Scope::install(flag);
    let (_, stats, ahead) = on(&job, 4);
    assert_eq!((stats.slices, ahead), (0, 0));
    assert!(crate::stop::cut_short());
}

#[test]
fn a_plane_that_cannot_be_sectioned_is_refused_the_same_on_four_threads() {
    let mut job = letter_job(O, 600, 10, 20, 24);
    let Some(wall) = job.model.iter().position(|f| f.normal().z.abs() < 0.5) else { panic!("the letter has walls") };
    job.model.remove(wall);
    let read = |n: usize| {
        THREADS.with(|t| t.set(n));
        let cx = job.cx();
        let path = Toolpath { moves: job.moves.clone(), ..Toolpath::default() };
        let rest = Rest::new(&path, &cx, cx.gouge_tol, &[]);
        let counts = crate::verify::rest::ahead::for_each_grid(&cx, &rest, &mut |_| {});
        THREADS.with(|t| t.set(0));
        (counts, rest.failed_slice())
    };
    let one = read(1);
    assert!(one.1.is_some(), "the open wall fails a plane: {one:?}");
    assert_eq!(read(4), one);
}
