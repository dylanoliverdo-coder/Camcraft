//! #6868: the laws of the "Show machine" box as a display. The same
//! project generates, verifies and posts the same bytes with the box on
//! and off; the model and its lines are kept by their inputs (the
//! frame-cost rule, #2238: a still frame builds nothing, a new mount
//! gives a fresh picture); and the picture is posed by program values,
//! so an inverted axis word (#373) does not turn a slide round. The
//! shipped mill is used for what does not depend on how its part tree
//! is nested (#4124).
//! Provenance: our own tests over our own shell; no vendor material.

use super::machine_view::{MILL, OWN_MILL, mount, mount_text};
use super::*;
use camcraft_app::posting;

use crate::egui_app::world;
use crate::machine_view;

#[test]
fn a_still_frame_builds_nothing_and_a_new_mount_gives_a_fresh_picture() {
    let mut st = State::new();
    world::seed(&mut st);
    st.show_machine = true;
    mount(&st, MILL);
    let first = machine_view::overlay_lines(&st);
    assert_eq!(st.frame_cache.machine.counts(), (1, 1), "one model, one set of lines");
    for _ in 0..3 {
        assert_eq!(machine_view::overlay_lines(&st), first);
        let _ = machine_view::switch(&st);
        let _ = world::collect(&st);
    }
    assert_eq!(st.frame_cache.machine.counts(), (1, 1), "a still frame builds nothing again");
    // A new place (the floor and the origin stay; the playhead comes up) makes new lines only.
    st.sim = Some(crate::state::Sim { t: 0.0, playing: false, speed: 1.0 });
    crate::egui_app::shell::cached_script(&mut st);
    let playing = machine_view::overlay_lines(&st);
    assert_ne!(playing, first);
    assert_eq!(st.frame_cache.machine.counts(), (1, 2));
    st.sim = None;
    assert_eq!(machine_view::overlay_lines(&st), first, "at rest again");
    assert_eq!(st.frame_cache.machine.counts(), (1, 3), "one set of lines is kept: the place is its key");
    // A new mount gives the picture of that machine, equal to a fresh compute.
    mount(&st, "VMC 3-axis");
    let other = machine_view::overlay_lines(&st);
    assert_ne!(other, first);
    assert_eq!(st.frame_cache.machine.counts(), (2, 4));
    let mut fresh = State::new();
    world::seed(&mut fresh);
    fresh.show_machine = true;
    mount(&fresh, "VMC 3-axis");
    assert_eq!(other, machine_view::overlay_lines(&fresh), "the kept answer is the fresh answer");
    // With the box off nothing is read and nothing is built.
    st.show_machine = false;
    mount(&st, MILL);
    assert!(machine_view::overlay_lines(&st).is_empty());
    assert_eq!(st.frame_cache.machine.counts(), (2, 4));
}

/// The seed's contour as a 0.5 mm skim (legal geometry that the gate
/// posts), generated; then the toolpath, the check findings, the record
/// stream and the posted file of the document.
fn generate_verify_post(st: &mut State, tag: &str) -> (String, Vec<String>, String, Vec<u8>) {
    let e = model::find_by_name(&st.world, "Contour1").expect("the seed's op");
    let mut skim = model::operation_of(&st.world, &e).expect("op").params.clone();
    if let OpParams::Contour { bottom_z, .. } = &mut skim {
        *bottom_z = Height::fixed(29.5);
    }
    st.pending.push_back(CommandKind::EditOperationParams { name: "Contour1".into(), params: skim });
    st.pending.push_back(CommandKind::GenerateOperation("Contour1".into()));
    st.settle();
    let e = model::find_by_name(&st.world, "Contour1").expect("the seed's op");
    let path = format!("{:?}", model::toolpath_of(&st.world, &e).expect("the skim generates").path);
    let gate = posting::verification_gate(&st.world);
    let records = format!("{:?}", posting::stream_records(&st.world).expect("the document streams"));
    let file = std::env::temp_dir().join(format!("camcraft-6868-{tag}-{}.nc", std::process::id()));
    let _ = std::fs::remove_file(&file);
    st.pending.push_back(CommandKind::PostProgramFile(file.clone()));
    st.settle();
    assert!(st.status.starts_with("posted"), "the skim posts (status: {})", st.status);
    let bytes = std::fs::read(&file).expect("the posted program");
    let _ = std::fs::remove_file(&file);
    (path, gate, records, bytes)
}

#[test]
fn the_same_project_generates_verifies_and_posts_the_same_bytes_with_the_box_on_and_off() {
    let run = |on: bool| {
        let mut st = State::new();
        world::seed(&mut st);
        mount(&st, MILL);
        st.show_machine = on;
        // Each reader of the picture runs before and between the steps:
        // at rest, and with the transport up.
        let look = |st: &mut State| {
            let _ = machine_view::switch(st);
            let _ = world::collect(st);
            st.sim = Some(crate::state::Sim { t: 1.0, playing: false, speed: 1.0 });
            crate::egui_app::shell::cached_script(st);
            let lines = machine_view::overlay_lines(st);
            let _ = world::collect(st);
            st.sim = None;
            lines.len()
        };
        let drawn = look(&mut st);
        let out = generate_verify_post(&mut st, if on { "on" } else { "off" });
        assert_eq!(look(&mut st), drawn);
        (drawn, out)
    };
    let (drawn_off, off) = run(false);
    let (drawn_on, on) = run(true);
    assert_eq!(drawn_off, 0, "off: nothing is drawn");
    assert!(drawn_on > 0, "on: the machine is drawn");
    assert!(!off.0.is_empty() && !off.2.is_empty() && !off.3.is_empty(), "the program has moves, records and bytes");
    assert_eq!(on.0, off.0, "the same generated toolpath");
    assert_eq!(on.1, off.1, "the same check findings");
    assert_eq!(on.2, off.2, "the same posted records, to the last digit");
    assert_eq!(on.3, off.3, "the same posted file, byte for byte");
}

#[test]
fn an_inverted_axis_word_does_not_change_the_picture() {
    let frame = |text: &str| {
        let mut st = State::new();
        world::seed(&mut st);
        let path = mount_text(&st, "inverted", text);
        st.show_machine = true;
        st.sim = Some(crate::state::Sim { t: 6.0, playing: false, speed: 1.0 });
        crate::egui_app::shell::cached_script(&mut st);
        let placed = machine_view::placed(&st);
        let _ = std::fs::remove_file(path);
        placed
    };
    let inverted = OWN_MILL
        .replace(r#""name": "X", "type": "linear","#, r#""name": "X", "type": "linear", "direction": -1,"#)
        .replace(r#""name": "Z", "type": "linear","#, r#""name": "Z", "type": "linear", "direction": -1,"#);
    assert_eq!(inverted.matches(r#""direction": -1"#).count(), 2, "the X and the Z part are inverted");
    let standard = frame(OWN_MILL);
    assert!(!standard.is_empty());
    assert_eq!(frame(&inverted), standard, "the same bodies at the same places");
}
