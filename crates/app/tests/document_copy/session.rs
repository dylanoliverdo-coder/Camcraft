// Provenance: our own pins of the document copy on session documents
// (#7054 S1, plan 1.3 and 1.4 steps 2-3).
use camcraft_app::cl::{CompSide, CompSpan, EdgeBreak};
use camcraft_app::commands::{DeleteOperation, GenerateOperation, History};
use camcraft_app::schema::Toolpath;
use camcraft_app::document_copy::{census, Staged};
use camcraft_app::operation::SrcRef;
use camcraft_app::{model, session_files, setup};
use flecs_ecs::prelude::*;

use super::fixtures::{bore, casting, casting_job, op, two_setups, TOOL};
use super::support::{assert_same_post, copy_of, open, repo, Outcome};

/// Each census compare of `live` against its copy: no difference.
fn assert_same_components(label: &str, live: &World, copy: &World) {
    let diffs: Vec<String> = census::rows().iter().filter_map(|r| r.compare).flat_map(|c| c(live, copy)).collect();
    assert!(diffs.is_empty(), "{label}: the copy differs: {diffs:#?}");
}

/// [R1] The session's incoming-stock acknowledgement is not in the file;
/// the copy carries it, so the copy posts with the note, not a gouge.
#[test]
fn a_copy_keeps_the_incoming_stock_acknowledgement() {
    let live = casting_job(true);
    let copy = copy_of(&live);
    let posted = assert_same_post("acknowledged", &live, &copy);
    let Outcome::Posted(files) = posted else { panic!("the acknowledged job is refused: {posted:?}") };
    let note = files[0].not_judged.as_deref().unwrap_or_default();
    assert!(note.starts_with("note: incoming stock 'casting' already has "), "{note}");
    assert_same_components("acknowledged", &live, copy.world());
}

/// A refusal on the copy is the post's own refusal, word for word.
#[test]
fn the_copy_refuses_in_the_posts_own_words() {
    let live = casting_job(false);
    let copy = copy_of(&live);
    match assert_same_post("refused", &live, &copy) {
        Outcome::Refused(why) => assert!(why.contains("gouge"), "refused, but not as a gouge: {why}"),
        posted => panic!("the unacknowledged step posted: {posted:?}"),
    }
}

/// [R2] A document edited in the session: operations made out of name
/// order (the copy is built in name order, so its entity walk differs),
/// an acknowledgement set by a command, and every operation regenerated
/// in place. The copy posts the same, and every collected component and
/// singleton reads the same.
#[test]
fn an_edited_session_document_posts_the_same_on_the_copy() {
    let (live, mut h) = casting(true);
    op(&live, &mut h, "Zeta", TOOL, SrcRef::Entity("part".into()), bore(8.0, 10.0));
    op(&live, &mut h, "Alpha", TOOL, SrcRef::Entity("part".into()), bore(6.0, 12.0));
    // Delete and make again: the new entity takes another id (flecs may recycle one).
    h.execute(&live, DeleteOperation::new(&live, "Zeta").expect("delete Zeta"));
    op(&live, &mut h, "Zeta", TOOL, SrcRef::Entity("part".into()), bore(7.0, 11.0));
    let copy = copy_of(&live);
    assert_same_components("casting", &live, copy.world());
    assert_same_post("edited", &live, &copy);

    let (live, _) = two_setups();
    let copy = copy_of(&live);
    assert_same_components("two setups", &live, copy.world());
    assert_same_post("two-setups", &live, &copy);

    let live = open(&repo("examples/first-part.camproj"));
    let mut h = History::default();
    for (name, _) in setup::operation_order(&live) {
        h.execute(&live, GenerateOperation::new(&live, &name).expect("regenerate"));
    }
    let copy = copy_of(&live);
    assert_same_components("first-part", &live, copy.world());
    assert_same_post("regenerated", &live, &copy);
}

/// [R3] A post or machine open in the session file store is read from
/// this thread's store: the copy cannot see it, so the post stays in the
/// window.
#[test]
fn a_session_post_never_posts_from_the_worker() {
    let live = casting_job(true);
    session_files::add_post("session-only.cps", "// a session post\n").expect("add a session post");
    let refused = Staged::of(&live).err().expect("a document with a session post is not copied");
    assert!(refused.cause.contains("session-only.cps"), "{refused}");
}

#[derive(Component, Debug, Clone)]
struct Unclassified {
    _mark: u8,
}

#[derive(Component, Debug, Clone, Copy)]
struct UnclassifiedTag;

/// [V1] A component of no census row, on any entity, routes the post to
/// the window by name.
#[test]
fn an_unclassified_component_on_the_world_routes_the_post_in_the_frame() {
    let live = casting_job(true);
    assert!(Staged::of(&live).is_ok(), "the plain job is copyable");
    live.entity_named("stray").set(Unclassified { _mark: 1 });
    let refused = Staged::of(&live).err().expect("an unclassified component is not copied");
    assert!(refused.cause.starts_with("unclassified component "), "{refused}");
    assert!(refused.cause.contains("Unclassified"), "{refused}");

    let tagged = casting_job(true);
    tagged.entity_named("stray").add(UnclassifiedTag);
    let refused = Staged::of(&tagged).err().expect("an unclassified tag is not copied");
    assert!(refused.cause.contains("UnclassifiedTag"), "{refused}");
}

/// The guard passes a document that uses many census rows (the catalog
/// pins pass it on every other catalog case through `copy_of`).
#[test]
fn the_guard_passes_a_document_with_many_components() {
    let live = open(&repo("examples/catalog/3d/rest/rest.camproj"));
    if let Err(e) = Staged::of(&live) {
        panic!("the guard refuses a plain document: {e}");
    }
}

/// The fixed point: a copy that does not save as the document is refused.
/// An unsane edge break is saved, and the open drops it with no load note
/// (`break_dto::load` keeps sane breaks only), so the copy saves other
/// text.
#[test]
fn a_copy_that_does_not_collect_the_same_is_refused() {
    let live = casting_job(true);
    let op1 = model::find_by_name(&live, "Op1").expect("Op1");
    let tp = model::toolpath_of(&live, &op1).expect("Op1 toolpath");
    let warnings = tp.warnings;
    let mut path = tp.path;
    path.breaks.push(EdgeBreak { edge: Vec::new(), depth: 0.0, slope: 0.0, volume: None });
    op1.entity_view(&live).set(Toolpath::new(path, warnings));
    let staged = Staged::of(&live).expect("the guard passes");
    let refused = staged.into_world().err().expect("a copy that saves other text is refused");
    assert!(refused.cause.contains("does not save as the document"), "{refused}");
}

/// A copy that opens with load notes is refused before posting (#9714).
/// An unsane compensation span is dropped by `cache_load::load` with a
/// load note naming the operation.
#[test]
fn a_copy_that_opens_with_notes_is_refused() {
    let live = casting_job(true);
    let op1 = model::find_by_name(&live, "Op1").expect("Op1");
    let tp = model::toolpath_of(&live, &op1).expect("Op1 toolpath");
    let warnings = tp.warnings;
    let mut path = tp.path;
    path.comps.push(CompSpan { side: CompSide::Left, radius: 4.0, wear: false, first: 0, last: 0, programmed: Vec::new() });
    op1.entity_view(&live).set(Toolpath::new(path, warnings));
    let staged = Staged::of(&live).expect("the guard passes");
    let refused = staged.into_world().err().expect("a copy that opens with notes is refused");
    assert!(refused.cause.contains("the copy opened with notes"), "{refused}");
    assert!(refused.cause.contains("Op1") && refused.cause.contains("compensation spans"), "{refused}");
}

/// #7480: the post judges kept parts and corner reliefs through `collect_job`, which reads the
/// planner choice (#7382). The file does not hold it, so a copy would judge with the other planner.
#[test]
fn a_planner_choice_on_the_world_keeps_the_post_in_the_window() {
    let live = casting_job(true);
    assert!(Staged::of(&live).is_ok(), "no choice on the world: the document copies");
    for v2 in [true, false] {
        camcraft_app::operation::planner_choice::set_planner_choice(&live, v2);
        let cause = Staged::of(&live).err().expect("a choice on the world is not copied").cause;
        assert!(cause.contains("PlannerChoice"), "v2 {v2}: {cause}");
    }
}
