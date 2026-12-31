//! #987: the thread form at the Thread operation's door and in its gouge readings - the Whitworth depth in each reading, and the kernel's flank law of the lead arcs beside a boss asked when the operation is made.
//!
//! Provenance: BS 84 / ISO 228-1 and ISO 724 / ISO 965-1 depths as
//! `camcraft_tools::thread_form` cites them; the lead law is
//! `machining2d::thread_lead_law`'s. The checks are our own.

use super::tests::thread;
use super::*;

/// Each gouge reading and each door of a Whitworth mill takes the BS 84
/// depth (0.640327 x pitch), not the ISO depth.
#[test]
fn a_whitworth_mill_reads_the_whitworth_depth_in_each_gouge_reading() {
    let h = 0.640327 * 1.5;
    let w = Tool { tip_angle: 55.0, thread_form: form::ThreadForm::Whitworth55, ..form::thread_mill(6.0, 1.5, 0.0, 12.0) };
    assert_eq!(door(&w, &thread(None)), None);
    // The bore grant: the major circle the ride cuts to, no wider.
    let b = bores(&w, &thread(None), true);
    assert!((b[0].major - b[0].minor - h).abs() < 1e-12, "{b:?}");
    // The roots on a boss, the simulated radius on a boss and in a hole.
    let mut boss = thread(None);
    if let OpParams::Thread { external, .. } = &mut boss {
        *external = true;
    }
    assert!((root_cutter(Cutter::of(&w), &w, &boss).radius - (3.0 - h)).abs() < 1e-12);
    assert!((sim_radius(&w, &boss).expect("root") - (3.0 - h)).abs() < 1e-12);
    assert!((sim_radius(&w, &thread(None)).expect("core") - (3.0 - h)).abs() < 1e-12);
    // A tap keeps the ISO core: only a thread mill reads its form.
    let tap = Tool { kind: crate::tools::ToolKind::Tap, ..w.clone() };
    assert_eq!(super::super::tool_law::cutting_radius(&tap), Ok(3.0 - 0.5413 * 1.5));
    // The infeed door: 0.9 mm is past the ISO depth (0.812 mm) and inside the Whitworth depth (0.960 mm).
    let mut deep = thread(None);
    if let OpParams::Thread { infeed, .. } = &mut deep {
        *infeed = 0.9;
    }
    assert_eq!(door(&w, &deep), None);
    let iso = form::thread_mill(6.0, 1.5, 0.0, 12.0);
    assert!(door(&iso, &deep).is_some_and(|m| m.contains("more than the")));
    // A form that the angle does not agree with stays refused by name.
    for bad in [Tool { tip_angle: 55.0, ..iso.clone() }, Tool { tip_angle: 30.0, ..iso.clone() }, Tool { tip_angle: 29.0, ..w.clone() }] {
        assert!(door(&bad, &thread(None)).is_some_and(|m| m.contains("ground to")), "{}", bad.tip_angle);
    }
}

/// The review's boss (pitch 3, a 2.75 mm radius boss, a 6 mm mill,
/// 0.3 mm infeed), `starts` starts.
fn boss(starts: u8) -> OpParams {
    let mut p = thread(Some(3.0));
    if let OpParams::Thread { external, holes, infeed, passes, .. } = &mut p {
        *external = true;
        holes[0].radius = 2.75;
        *infeed = 0.3;
        passes.starts = starts;
    }
    p
}

/// The door refuses the lead the kernel refuses, in the kernel's words,
/// when the operation is made or edited (the review's 8-start Whitworth
/// probe), at the same boundary the kernel pins: ISO takes 7 starts,
/// Whitworth 6. A hole has no such refusal.
#[test]
fn the_door_refuses_a_boss_lead_past_the_flank_law_in_the_kernels_words() {
    let iso = form::thread_mill(6.0, 3.0, 0.0, 12.0);
    let w = Tool { tip_angle: 55.0, thread_form: form::ThreadForm::Whitworth55, ..iso.clone() };
    for (tool, last) in [(&iso, 7), (&w, 6)] {
        for starts in 1..=machining2d::MAX_THREAD_STARTS {
            let got = door(tool, &boss(starts));
            if starts <= last {
                assert_eq!(got, None, "{:?} {starts}", tool.thread_form);
                continue;
            }
            let p = machining2d::ThreadPasses { starts, ..Default::default() };
            let depths = p.depths(tool.thread_form.depth(3.0, true), 0.3);
            let xy = crate::geo2d::Point2::new(5.0, 5.0);
            let kernel = machining2d::boss_lead_refusal(tool.thread_form, 3.0, starts, 6.0, xy, 2.75, &depths);
            assert!(kernel.is_some() && got == kernel, "{:?} {starts}: {got:?} vs {kernel:?}", tool.thread_form);
        }
    }
    let m = door(&w, &boss(8)).unwrap_or_default();
    assert!(m.contains("24 mm lead") && m.contains("Whitworth flank") && m.contains("fewer starts"), "{m}");
    let mut hole = boss(8);
    if let OpParams::Thread { external, holes, .. } = &mut hole {
        *external = false;
        holes[0].radius = 5.0;
    }
    assert_eq!(door(&w, &hole), None);
}
