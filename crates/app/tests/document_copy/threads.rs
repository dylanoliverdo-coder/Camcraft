// Provenance: our own pins of the document copy across threads (#7054 S1).
use camcraft_app::commands::GenerateOperation;
use camcraft_app::document_copy::{DocumentCopy, Staged};
use camcraft_app::rest::carried_body_computes;
use camcraft_app::stock_sim::{carry_engine, with_carry_engine, Backend, FIELD_BAND};
use camcraft_app::{model, setup_align, world};

use super::fixtures::{casting_job, two_setups};
use super::support::{difference, mounts, Folder};

/// Stage here, build the copy on a thread of its own, and run `f` on it there.
fn on_another_thread<R: Send + 'static>(staged: Staged, f: impl FnOnce(&DocumentCopy) -> R + Send + 'static) -> R {
    std::thread::spawn(move || {
        let copy = staged.into_world().unwrap_or_else(|e| panic!("copy failed: {e}"));
        f(&copy)
    })
    .join()
    .expect("the copy's thread ends")
}

/// The copy is built and posted on another thread, as the post job does:
/// the same bytes, names and words as the live post on this thread.
#[test]
fn a_copy_built_on_another_thread_posts_the_same() {
    let live = casting_job(true);
    let staged = Staged::of(&live).expect("copyable");
    let copied = on_another_thread(staged, |copy| {
        let dir = Folder::new("thread-copy");
        copy.run(|w| mounts(w, &dir.0))
    });
    let dir = Folder::new("thread-live");
    let here = mounts(&live, &dir.0);
    if let Some(d) = difference(&here, &copied) {
        panic!("the copy on another thread posts other output: {d}");
    }
}

/// The carry engine is per thread: the copy runs on the engine of the
/// thread that staged it, not on the default of its own thread.
#[test]
fn the_copy_runs_on_the_callers_carry_engine() {
    let live = casting_job(true);
    let default = carry_engine();
    let other = if default == Backend::Column { Backend::Field { band: FIELD_BAND } } else { Backend::Column };
    let staged = with_carry_engine(other, || Staged::of(&live).expect("copyable"));
    let (inside, outside) = on_another_thread(staged, |copy| (copy.run(|_| carry_engine()), carry_engine()));
    assert_eq!(inside, other, "the copy posts on the caller's engine");
    assert_eq!(outside, default, "the copy's thread keeps its own default");
}

/// A copy built on another thread clears only that thread's carried-body
/// cache: the document's thread keeps its cache and its kept answers.
#[test]
fn a_copy_leaves_the_documents_carried_cache_and_memos() {
    let (live, mut h) = two_setups();
    let part = model::find_by_name(&live, "part").expect("part");
    assert!(setup_align::entity_aabb_in(&live, &part, Some("Setup1")).is_some(), "a kept answer");
    let mesh = std::sync::Arc::downgrade(&model::facets_of(&live, &part).expect("part facets"));
    assert!(world::holds_kept_mesh(&mesh), "the bounds memo holds the part");

    let filled = carried_body_computes();
    assert!(filled >= 1, "Contour2's generation read the carried body");
    h.execute(&live, GenerateOperation::new(&live, "Contour2").expect("regenerate"));
    assert_eq!(carried_body_computes(), filled, "a regenerate reuses the cached carried body");

    let staged = Staged::of(&live).expect("copyable");
    on_another_thread(staged, |_| ());
    assert!(world::holds_kept_mesh(&mesh), "a copy drops a live document's kept answer");
    h.execute(&live, GenerateOperation::new(&live, "Contour2").expect("regenerate"));
    assert_eq!(carried_body_computes(), filled, "a copy on another thread empties the document's cache");

    // The contrast: a copy built on the document's own thread does empty it.
    let staged = Staged::of(&live).expect("copyable");
    drop(staged.into_world().expect("copy"));
    h.execute(&live, GenerateOperation::new(&live, "Contour2").expect("regenerate"));
    assert!(carried_body_computes() > filled, "a copy on this thread starts the cache again");
}
