//! A new part of 20 high lies in Setup2, its own stock is picked, and Setup1 cut its own part lower. What
//! the posted probe cycle does on that part is worked out from the program text and the block, not from the
//! hold. Without a pick the answer of #8770 stays.
//! Provenance: our own tests.

use camcraft_app::commands::{AddTool, EditOperationParams, SetSetupProbeWorkOffset, SetSetupWorkOffset};
use camcraft_app::operation::OpParams;
use camcraft_app::probing::ProbeDir;
use camcraft_app::setup_stock::{self, StockSource};
use camcraft_app::{model, posting, tools::catalog};

use super::doc::*;

/// The top of the new block, mm.
const TOP: f64 = 20.0;

/// Setup1 faced its block to `left`; Setup2 has an equal block, a probe and a Face.
fn job(left: f64, pick: bool) -> Doc {
    let mut d = Doc::blocks(&[STEEL, STEEL]);
    if pick {
        d.own(2);
    }
    d.face_to(1, Some(left));
    probed(d, 2, 12.0)
}

/// A Face to `z` in the setup, behind its probe.
fn probed(mut d: Doc, setup: usize, z: f64) -> Doc {
    d.face_to(setup, Some(z));
    let probe = catalog().into_iter().find(|(n, _)| *n == "PRB-0400").expect("a probe").1;
    d.h.execute(&d.w, AddTool::new(&d.w, "P", probe).expect("tool"));
    d.h.execute(&d.w, SetSetupWorkOffset::new(&d.w, &name(setup), Some(1)).expect("G55"));
    probe_on(&mut d, setup, true);
    d
}

fn probe_on(d: &mut Doc, setup: usize, on: bool) {
    let set = SetSetupProbeWorkOffset::new(&d.w, Some(&name(setup)), on).expect("the probe");
    d.h.execute(&d.w, set);
}

fn edit(d: &mut Doc, change: impl Fn(&mut OpParams)) {
    let mut p = model::find_by_name(&d.w, "ProbeWCS1").and_then(|e| model::operation_of(&d.w, &e)).expect("the probe").params;
    change(&mut p);
    d.h.execute(&d.w, EditOperationParams::new(&d.w, "ProbeWCS1", p).expect("the probe"));
}

fn tolerance(d: &mut Doc, to: f64) {
    edit(d, |p| {
        let OpParams::Probe { tolerance, .. } = p else { panic!("a probe") };
        *tolerance = to;
    });
}

/// What the machine does with the cycle where the top of the part is at `top`: how far it moves the work
/// offset, or the alarm.
#[derive(Debug, PartialEq)]
enum Machine {
    Moves(f64),
    Alarm(&'static str),
}

/// The Fanuc cycle, block by block: a G31 ends at its height, or at the part.
fn machine(program: &str, top: f64) -> Machine {
    let number = |line: &str, key: &str| -> Option<f64> {
        let text = line.split(key).nth(1)?;
        text.chars().take_while(|c| c.is_ascii_digit() || matches!(c, '.' | '-')).collect::<String>().parse().ok()
    };
    let (mut at, mut trip, mut kept, mut off) = (f64::INFINITY, 0.0_f64, 0.0, 0.0);
    for line in program.lines() {
        if line.contains("G31") {
            let to = number(line, "Z").expect("a height");
            trip = if to < at { to.max(top.min(at)) } else { to };
            at = trip;
        } else if line.contains("G91") && line.contains("Z") {
            at += number(line, "Z").expect("a lift");
        } else if line.contains("HIT ON POSITIONING") {
            if (trip - number(line, "#5063-").expect("the end")).abs() > 0.001 {
                return Machine::Alarm("positioning");
            }
        } else if line.contains("NO CONTACT") {
            if (trip - number(line, "#5063-").expect("the end")).abs() < 0.001 {
                return Machine::Alarm("no contact");
            }
        } else if line.contains("#102=#5063") {
            kept = trip;
        } else if line.contains("#190=#102-") {
            off = kept - number(line, "#102-").expect("the expected height");
        } else if line.contains("OUT OF TOLERANCE") {
            if off.abs() > number(line, "]GT").expect("the tolerance") {
                return Machine::Alarm("tolerance");
            }
        } else if line.contains("G10") && line.contains("#5243+#190") {
            return Machine::Moves(off);
        }
    }
    panic!("no cycle in {program}");
}

/// The program of the same job without the pick: the cycle is the same one, and it posts.
fn cycle(left: f64, typed: Option<f64>) -> String {
    let mut d = job(left, false);
    typed.into_iter().for_each(|t| tolerance(&mut d, t));
    d.program().expect("without a pick it posts as before")
}

fn holds(d: &Doc) -> Vec<String> {
    let gate = posting::verification_report(&d.generated().w);
    let kinds = gate.kind_names();
    gate.problems.iter().zip(kinds).filter(|(_, k)| *k == Some("probe_on_own_stock")).map(|(p, _)| p.clone()).collect()
}

/// Each depth: on the new part the cycle moves the offset, or alarms. In each case the post is held, also
/// where only the script of this post alarms.
#[test]
fn a_probe_on_another_part_does_not_post() {
    let rows = [
        (19.7, None, Machine::Moves(0.3)),
        (19.5, None, Machine::Moves(0.5)),
        (19.0, None, Machine::Alarm("tolerance")),
        (10.0, None, Machine::Alarm("positioning")),
        (19.0, Some(2.0), Machine::Moves(1.0)),
    ];
    for (left, typed, does) in rows {
        match (machine(&cycle(left, typed), TOP), &does) {
            (Machine::Moves(by), Machine::Moves(expect)) => assert!((by - expect).abs() < 1e-6, "{left}: {by}"),
            (found, _) => assert_eq!(found, does, "{left}"),
        }
        // On the part that Setup1 cut the same cycle finds what it expects.
        assert!(matches!(machine(&cycle(left, typed), left), Machine::Moves(by) if by.abs() < 1e-6), "{left}");
        let mut d = job(left, true);
        typed.into_iter().for_each(|t| tolerance(&mut d, t));
        let lines = holds(&d);
        assert_eq!(lines.len(), 1, "{left}: {lines:?}");
        assert!(lines[0].contains(&format!("expects the stock at Z {left} mm")) && lines[0].contains("is at Z 20 mm"), "{}", lines[0]);
        assert!(d.program().is_err_and(|why| why.contains(&lines[0])));
    }
}

/// The two ways out of the line, and each one ends the hold. A block that the user set in Setup2 stands over
/// the part that Setup1 cut, so there the line has one way.
#[test]
fn both_ways_out_end_the_hold() {
    for by_hand in [false, true] {
        let mut d = Doc::blocks(&[STEEL]);
        d.part();
        d.setup(Some(1));
        if by_hand {
            d.stock(2);
            d.material(2, STEEL);
        }
        d.own(2);
        d.face_to(1, Some(19.7));
        let d = probed(d, 2, 16.0);
        let line = holds(&d).remove(0);
        // The same part: Setup2 takes over what Setup1 leaves. The probe expects that height, and it is there.
        assert_eq!(line.contains("if it is the same part, let 'Setup2' take what 'Setup1' leaves behind, or if it is another part, turn off"), !by_hand, "{line}");
        assert!(!line.contains("delete"), "{line}");
        if !by_hand {
            let mut same = Doc::open(&d.text());
            same.takes(2);
            assert!(holds(&same).is_empty());
            assert!(matches!(machine(&same.program().expect("the post"), 19.7), Machine::Moves(by) if by.abs() < 1e-6));
        }
        // Another part: no probe in Setup2.
        assert!(line.ends_with("turn off 'Probe work offset' in 'Setup2'"), "{line}");
        let mut other = Doc::open(&d.text());
        probe_on(&mut other, 2, false);
        assert!(holds(&other).is_empty());
        assert!(!other.program().expect("the post").contains("G31"));
    }
}

/// Another part lies in Setup2, and it lies there in Setup3 too, where nobody picked. The cycle of Setup3
/// expects what the simulation brings: the body of Setup1 with the cuts of Setup2. `real` is the top of the
/// part of Setup2 with the cuts from there on.
#[test]
fn a_pick_before_the_probe_counts_for_it() {
    let job = |second: Option<f64>, pick: bool, takes: bool| {
        let mut d = Doc::blocks(&[STEEL]);
        d.part();
        d.setup(Some(1));
        d.setup(Some(1));
        if pick {
            d.own(2);
        }
        if takes {
            d.takes(3);
        }
        d.face_to(1, Some(19.7));
        second.into_iter().for_each(|z| d.face_to(2, Some(z)));
        probed(d, 3, 16.0)
    };
    for (second, takes, expects, real) in [
        (Some(19.9), false, 19.7, 19.9),
        (None, false, 19.7, 20.0),
        (None, true, 19.7, 20.0),
        (Some(19.9), true, 19.7, 19.9),
        (Some(19.0), false, 19.0, 19.0),
        (Some(19.0), true, 19.0, 19.0),
    ] {
        let row = format!("{second:?} {takes}");
        let free = job(second, false, takes);
        assert!(holds(&free).is_empty(), "{row}");
        let cycle = free.program().expect("without a pick it posts");
        assert!(matches!(machine(&cycle, expects), Machine::Moves(by) if by.abs() < 1e-6), "{row}");
        let moves = machine(&cycle, real);
        let right = matches!(moves, Machine::Moves(by) if by.abs() < 1e-6);
        let mut d = job(second, true, takes);
        let lines = holds(&d);
        assert_eq!(lines.is_empty(), right, "{row}: {moves:?} {lines:?}");
        if right {
            assert!(d.program().is_ok_and(|text| text == cycle), "{row}");
            continue;
        }
        assert!(lines[0].contains(&format!("the own stock of 'Setup2' was picked, and the top of that part is at Z {real} mm")), "{}", lines[0]);
        assert!(lines[0].contains("let 'Setup2' take what 'Setup1' leaves behind") && lines[0].ends_with("in 'Setup3'"), "{}", lines[0]);
        assert!(d.program().is_err(), "{row}");
        d.takes(2);
        assert!(holds(&d).is_empty() && d.program().is_ok(), "{row}: {:?}", d.program());
    }
}

/// Two picks: the part of the last one lies there. It has no cut of the setup with the first pick.
#[test]
fn the_last_pick_counts() {
    let mut d = Doc::blocks(&[STEEL, STEEL, STEEL]);
    d.own(2);
    d.own(3);
    d.face_to(1, Some(19.7));
    d.face_to(2, Some(19.0));
    let mut d = probed(d, 3, 16.0);
    let lines = holds(&d);
    assert!(lines.len() == 1 && lines[0].contains("at Z 19 mm") && lines[0].contains("the own stock of 'Setup3' was picked, and the top of that part is at Z 20 mm"), "{lines:?}");
    assert!(d.program().is_err());
    // No cut in Setup1 and Setup2: the probe expects that part.
    d.suppress(1, true);
    d.suppress(2, true);
    assert!(holds(&d).is_empty() && d.program().is_ok());
}

/// The numbers are compared as the program has them: three decimals.
#[test]
fn a_difference_that_the_program_has_is_held() {
    for (left, by) in [(19.9992, 0.001), (19.9994, 0.001), (19.9997, 0.0)] {
        assert!(matches!(machine(&cycle(left, None), TOP), Machine::Moves(found) if (found - by).abs() < 1e-6), "{left}");
        assert_eq!(holds(&job(left, true)).len(), usize::from(by > 0.0), "{left}");
    }
}

/// #8770: without a pick the part was not moved, and the probe expects what Setup1 left. Nothing is held.
/// And a pick where nothing was cut has nothing to say.
#[test]
fn only_a_pick_with_another_height_is_held() {
    for left in [19.7, 19.0, 10.0] {
        let d = job(left, false);
        assert_eq!((setup_stock::stored(&d.w, "Setup2"), setup_stock::effective(&d.w, "Setup2")), (None, Some(StockSource::Own)));
        assert!(holds(&d).is_empty());
        assert!(d.program().expect("the post").contains(&format!("#190=#102-{left}").trim_end_matches(".0").to_owned()), "{left}");
    }
    // Setup1 has no cut: the probe expects the whole block of Setup2.
    let mut d = job(19.0, true);
    d.suppress(1, true);
    assert!(holds(&d).is_empty() && d.program().is_ok());
    // A touch in X moves the offset in X alone. The user types where it expects the wall.
    let mut d = job(19.0, true);
    edit(&mut d, |p| {
        let OpParams::Probe { dir, .. } = p else { panic!("a probe") };
        *dir = ProbeDir::XPos;
    });
    let made = d.generated();
    let path = model::find_by_name(&made.w, "ProbeWCS1").and_then(|e| model::toolpath_of(&made.w, &e)).expect("a path");
    assert!(!path.path.probes.is_empty(), "it touches");
    assert!(holds(&d).is_empty());
    // Turned over it is a new block, and the probe expects its whole height.
    let mut d = job(19.0, false);
    d.part();
    d.turned(2);
    d.own(2);
    assert!(holds(&d).is_empty());
}
