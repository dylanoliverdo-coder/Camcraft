//! Collector handoffs on the Model page (#4565 review).
//! Provenance: our own viewport and fixture workflow.

use camcraft_app::commands::{ImportModel, TagFixture};
use camcraft_app::fixture_locate::LocateBody;

use super::*;

fn with_fixture() -> H {
    let mut h = tilted_block();
    let st = &mut h.state_mut().state;
    let mesh = camcraft_app::geometry::cube(
        Point3::new(200.0, 200.0, -10.0),
        Point3::new(260.0, 240.0, 0.0),
    );
    st.history
        .execute(&st.world, ImportModel::from_mesh("vise", mesh));
    let tag = TagFixture::new(&st.world, "vise", Some("Setup1")).expect("the vise is a fixture");
    st.history.execute(&st.world, tag);
    crate::actions::target(st, UiTarget::Model("Block".into()));
    h.run_steps(3);
    h
}

#[test]
fn alignment_takes_the_viewport_collector_from_fixture_locating() {
    let mut h = with_fixture();
    let before = doc_pose(h.state());
    let depth = h.state().state.history.done_len();
    let (c, n) = facing_face(&h);
    click(&mut h, "Locate in vise…");
    assert!(
        h.state().state.locate_pick.is_some(),
        "the locate form collects picks"
    );
    click(&mut h, "Pick a face");
    assert!(
        h.state().state.locate_pick.is_none(),
        "alignment retires the locate collector"
    );
    assert!(model_align_pick::collecting(&h.state().state));
    let px = pixel(h.state(), placed(before, c));
    click_viewport(&mut h, px);
    let st = &h.state().state;
    assert_eq!(
        st.model_align.as_ref().expect("alignment draft").picks,
        vec![face_pick(h.state(), n, c)]
    );
    assert!(
        !disabled(&h, "Apply alignment"),
        "the viewport face reaches alignment"
    );
    assert!(model_align_pick::preview_pose(st, "Block").is_some());
    assert_eq!(
        st.history.done_len(),
        depth,
        "switching and preview add no command"
    );
    assert_eq!(bits(doc_pose(h.state())), bits(before));
}

#[test]
fn fixture_locating_takes_the_viewport_collector_from_alignment() {
    let mut h = with_fixture();
    let before = doc_pose(h.state());
    let depth = h.state().state.history.done_len();
    let (c, n) = facing_face(&h);
    click(&mut h, "Pick a face");
    let px = pixel(h.state(), placed(before, c));
    click_viewport(&mut h, px);
    assert!(model_align_pick::preview_pose(&h.state().state, "Block").is_some());
    click(&mut h, "Pick a face");
    assert!(
        model_align_pick::collecting(&h.state().state),
        "alignment collects again with its preview kept"
    );
    click(&mut h, "Locate in vise…");
    assert!(
        h.state().state.model_align.is_none(),
        "locating retires the alignment draft and preview"
    );
    assert!(model_align_pick::preview_pose(&h.state().state, "Block").is_none());
    crate::locate_pick::set_body(&mut h.state_mut().state, LocateBody::Part);
    h.run_steps(2);
    let px = pixel(h.state(), placed(before, c));
    click_viewport(&mut h, px);
    let st = &h.state().state;
    assert_eq!(
        st.locate_pick.as_ref().expect("locate draft").half,
        Some(face_pick(h.state(), n, c)),
        "the viewport face reaches locating: {}",
        st.status
    );
    assert_eq!(
        st.history.done_len(),
        depth,
        "switching and collecting add no command"
    );
    assert_eq!(bits(doc_pose(h.state())), bits(before));
}
