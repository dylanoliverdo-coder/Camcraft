//! #6384: the post and the options that the Classic Cut 2S separation check resolves through a setup,
//! driven through the real Post page. Each of these is an input of the cached gap; commands go straight to
//! the history or to the world, so no `doc_version` moves and only the value can tell.
//! Gate map: covers ui::egui_app::issues_card (separation_reason) and ui::egui_app::pages (post_section).
//! Provenance: our own tests over our own synthetic punch example; no HSMWorks material.

use super::super::pane_fold::H;
use super::separation::{Fixture, built, choose_classic, punch, row_of, word_shown};
use crate::egui_app::issues_card::rows::Fix;
use crate::state::{SetupPage, UiTarget, CommandKind};
use camcraft_app::commands::{DeleteSetup, SetOperationSetup, SetSetupPost, SetSetupPostScriptOptions};
use camcraft_app::schema::PostScriptOptions;
use camcraft_app::{post::options::OptionValue, posting::agie, schema::PostRef};

/// A document with one setup, which the operation joins (an operation that names none uses the first).
fn with_setup(h: &mut H) {
    let st = &mut h.state_mut().state;
    st.pending.push_back(CommandKind::CreateSetup { name: None, datum_from: None });
    st.settle();
    // Creating a setup moves the view to the setup's own page: go back to the Post page of the active setup, the one the pane shows.
    let name = camcraft_app::setup::active(&st.world).expect("the setup");
    st.ui_target = UiTarget::SetupNode(name, SetupPage::Post);
    h.run();
}

#[test]
fn a_setups_own_post_is_an_input_of_the_gap() {
    let (_fixture, mut h) = punch("setup-post");
    choose_classic(&mut h);
    let b0 = built(&h);
    with_setup(&mut h);
    assert_eq!(built(&h), b0 + 1, "a new setup is an input (the setup count)");
    assert!(word_shown(&h), "the setup follows the document's Classic 2S post");
    let b = built(&h);
    // The command goes straight to the history: no `doc_version` moves, so only the value can tell.
    let st = &mut h.state_mut().state;
    let name = camcraft_app::setup::first(&st.world).expect("the setup");
    let own = SetSetupPost::new(&st.world, &name, Some(PostRef::Builtin)).expect("a post of its own");
    st.history.execute(&st.world, own);
    h.run();
    assert_eq!(built(&h), b + 1, "the setup's own post is an input");
    assert!(!word_shown(&h), "the setup posts with another post");
    let st = &mut h.state_mut().state;
    let back = SetSetupPost::new(&st.world, &name, None).expect("follows the document again");
    st.history.execute(&st.world, back);
    h.run();
    assert_eq!(built(&h), b + 2);
    assert!(word_shown(&h));
}

#[test]
fn a_setups_own_script_options_are_an_input_of_the_gap() {
    let (_fixture, mut h) = punch("setup-options");
    choose_classic(&mut h);
    with_setup(&mut h);
    assert!(word_shown(&h));
    let b = built(&h);
    let st = &mut h.state_mut().state;
    let name = camcraft_app::setup::first(&st.world).expect("the setup");
    let mut options = PostScriptOptions::default();
    options.set_for_post(
        &camcraft_app::setup_post_options::post_key(&PostRef::Named(agie::POST.into())),
        [("separationLengthMm".to_owned(), OptionValue::Float(1.0))].into(),
    );
    let own = SetSetupPostScriptOptions::for_setup(&st.world, &name, Some(options)).expect("options of its own");
    st.history.execute(&st.world, own);
    h.run();
    assert_eq!(built(&h), b + 1, "the setup's own options are an input");
    assert!(!word_shown(&h), "one millimetre is set for the setup");
}

#[test]
fn the_document_post_and_options_are_inputs_without_an_edit_revision() {
    let (_fixture, mut h) = punch("doc-values");
    choose_classic(&mut h);
    assert!(word_shown(&h));
    let b = built(&h);
    // Commands go straight to the history: no `doc_version` moves, so only the value can tell.
    let st = &mut h.state_mut().state;
    let other = camcraft_app::commands::SelectPost::new(&st.world, PostRef::Builtin).expect("another post");
    st.history.execute(&st.world, other);
    h.run();
    assert_eq!(built(&h), b + 1, "the document's post is an input");
    assert!(!word_shown(&h));
    let st = &mut h.state_mut().state;
    let classic = camcraft_app::commands::SelectPost::new(&st.world, PostRef::Named(agie::POST.into())).expect("the post");
    st.history.execute(&st.world, classic);
    h.run();
    assert_eq!(built(&h), b + 2);
    assert!(word_shown(&h));
    let st = &mut h.state_mut().state;
    let mut options = camcraft_app::setup_post_options::script_document(&st.world);
    options.set_for_post(
        &camcraft_app::setup_post_options::post_key(&PostRef::Named(agie::POST.into())),
        [("separationLengthMm".to_owned(), OptionValue::Float(1.0))].into(),
    );
    camcraft_app::setup_post_options::script_document_set(&st.world, options);
    h.run();
    assert_eq!(built(&h), b + 3, "the document's options are an input");
    assert!(!word_shown(&h));
}

#[test]
fn an_operations_setup_and_the_number_of_setups_are_inputs_of_the_gap() {
    let (_fixture, mut h) = punch("two-setups");
    choose_classic(&mut h);
    with_setup(&mut h);
    with_setup(&mut h);
    let st = &mut h.state_mut().state;
    assert_eq!(camcraft_app::setup::names(&st.world).len(), 2, "two setups");
    assert_eq!(row_of(&h).expect("the row").fix, Fix::SetSeparation(String::new()), "the operation names no setup");
    let b = built(&h);
    // The operation moves to the second setup: its setup is an input, and the row names it.
    let st = &mut h.state_mut().state;
    let second = camcraft_app::setup::names(&st.world)[1].clone();
    let first = camcraft_app::setup::names(&st.world)[0].clone();
    let mv = SetOperationSetup::new(&st.world, "Punch1", Some(&second)).expect("a move");
    st.history.execute(&st.world, mv);
    st.ui_target = UiTarget::SetupNode(second.clone(), SetupPage::Post);
    h.run();
    assert_eq!(built(&h), b + 1, "the operation's setup is an input");
    assert_eq!(row_of(&h).expect("the row").fix, Fix::SetSeparation(second));
    // Back to the first setup, which leaves the second one empty: deleting the last setup changes only
    // the number of setups, for the positions and values of the rest are the same.
    let st = &mut h.state_mut().state;
    let back = SetOperationSetup::new(&st.world, "Punch1", Some(&first)).expect("a move back");
    st.history.execute(&st.world, back);
    st.ui_target = UiTarget::SetupNode(first.clone(), SetupPage::Post);
    h.run();
    assert_eq!(built(&h), b + 2, "the operation's setup is an input");
    let st = &mut h.state_mut().state;
    let del = DeleteSetup::new(&st.world, &camcraft_app::setup::names(&st.world)[1].clone()).expect("an empty setup");
    st.history.execute(&st.world, del);
    h.run();
    assert_eq!(built(&h), b + 3, "the number of setups is an input");
    assert!(row_of(&h).is_some());
}

/// Two setups: the first has its own Classic 2S post, the second its own other post. The operation names
/// no setup, so it uses the first one.
fn two_setups_first_is_classic(tag: &str) -> (Fixture, H) {
    let (fixture, mut h) = punch(tag);
    with_setup(&mut h);
    with_setup(&mut h);
    let st = &mut h.state_mut().state;
    let names = camcraft_app::setup::names(&st.world);
    assert_eq!(names.len(), 2);
    let a = SetSetupPost::new(&st.world, &names[0], Some(PostRef::Named(agie::POST.into()))).expect("Classic 2S");
    st.history.execute(&st.world, a);
    let b = SetSetupPost::new(&st.world, &names[1], Some(PostRef::Builtin)).expect("another post");
    st.history.execute(&st.world, b);
    h.run();
    assert!(word_shown(&h), "the first setup posts with Classic 2S and the separation is zero");
    (fixture, h)
}

#[test]
fn the_order_of_the_setups_decides_which_one_an_operation_uses() {
    let (_fixture, mut h) = two_setups_first_is_classic("order");
    let b = built(&h);
    // The positions and the values stay: only the order moves, and the other setup is the first now.
    let st = &mut h.state_mut().state;
    let first = camcraft_app::setup::names(&st.world)[0].clone();
    let e = camcraft_app::model::find_by_name(&st.world, &first).expect("the setup");
    let mut def = camcraft_app::setup::def_of(&st.world, &first).expect("its definition");
    def.order = Some(9);
    e.entity_view(&st.world).set(def);
    assert_ne!(camcraft_app::setup::names(&st.world)[0], first, "the other setup is first");
    h.run();
    assert_eq!(built(&h), b + 1, "the order of the setups is an input");
    assert!(!word_shown(&h), "the operation now uses the setup with the other post");
}

#[test]
fn a_rename_that_swaps_two_setups_moves_an_operation_that_names_one() {
    let (_fixture, mut h) = two_setups_first_is_classic("rename");
    let st = &mut h.state_mut().state;
    let names = camcraft_app::setup::names(&st.world);
    // The operation names the Classic 2S setup.
    let mv = SetOperationSetup::new(&st.world, "Punch1", Some(&names[0])).expect("a move");
    st.history.execute(&st.world, mv);
    h.run();
    assert!(word_shown(&h));
    let b = built(&h);
    // Swap the two names: positions, orders and values stay, and the operation's text stays.
    let st = &mut h.state_mut().state;
    let (e0, e1) = (
        camcraft_app::model::find_by_name(&st.world, &names[0]).expect("setup"),
        camcraft_app::model::find_by_name(&st.world, &names[1]).expect("setup"),
    );
    e0.entity_view(&st.world).set(camcraft_app::schema::Name(names[1].clone()));
    e1.entity_view(&st.world).set(camcraft_app::schema::Name(names[0].clone()));
    h.run();
    assert_eq!(built(&h), b + 1, "the names of the setups are an input");
    assert!(!word_shown(&h), "the name now finds the setup with the other post");
}
