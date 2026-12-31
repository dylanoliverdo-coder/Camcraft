//! #10010: a picked own stock and a change of machine before the vise. Setup1 cuts on the first machine. Setup3 has its
//! own block in the same hold on a second one and cuts there, and Setup4 takes that over, turned: the metal in its vise
//! is the block of Setup3. A setup whose own stock is picked stands somewhere between them.
//! `t`: that setup is turned over. `e`: it has no cut.
//! Provenance: our own fixtures.

use super::steel::{Job, answer, block_at, boxed, chain, face_in, slab, takes, turned};
use super::*;

/// The setups between Setup1 and the last two: `b`: on the second machine, `+`: picked, `n`: 40 deep and not 53.72. The
/// one before the last is the same words.
fn job(between: &[&str], third: &str) -> Job {
    let n = between.len();
    let mut j = chain(n + 3, slab([30.0, 18.0], 0.0, 26.0), RAW);
    let (cuts, last) = (format!("Setup{}", n + 2), format!("Setup{}", n + 3));
    turned(&mut j, &last);
    if third.contains('b') {
        j.1.execute(&j.0, SetSetupMachine::builtin(&j.0, &last, "Tormach 770M").expect("a machine"));
    }
    face_in(&mut j, "Setup1", "Top", 27.0);
    let names: Vec<(String, &str)> = between.iter().enumerate().map(|(i, w)| (format!("Setup{}", i + 2), *w)).chain([(cuts.clone(), third)]).collect();
    for (name, words) in &names {
        if words.contains('b') {
            j.1.execute(&j.0, SetSetupMachine::builtin(&j.0, name, "Tormach 770M").expect("a machine"));
        }
        if words.contains('n') {
            block_at(&mut j, name, boxed(64.0, 40.0, 29.0), 0.0);
        }
        if words.contains('t') {
            turned(&mut j, name);
        }
        if words.contains('+') {
            assert!(pick(&j.0, &mut j.1, name, StockSource::Own));
        }
    }
    if !third.contains('e') {
        face_in(&mut j, &cuts, "Second", 26.0);
    }
    takes(&mut j, &last);
    activate(&j.0, &mut j.1, &last);
    j
}

/// The fit in the last setup: its Z and its opening. Then what the gate says with that vise, and if it posts.
fn says(between: &[&str], third: &str) -> String {
    let (world, mut h) = job(between, third);
    let last = format!("Setup{}", between.len() + 3);
    let cmd = match InsertVise::new(&world, &low_vise(12.0), Some(&last), VisePlacement::FitStockTurned(0.0)) {
        Ok(cmd) => cmd,
        Err(e) if e.to_string().contains("different machines") => return "refused, different machines".into(),
        Err(e) => return format!("refused, {e}"),
    };
    let (z, open) = seat(&cmd);
    h.execute(&world, cmd);
    op(&world, &mut h, "Last", part(), contour(26.0, z + 13.0));
    let dir = tempfile::tempdir().expect("a folder");
    let post = posting::post_mounts(&world, &dir.path().join("a.nc")).is_ok();
    format!("Z {z:.1}, {open:.2} open, {}, {}", answer(&world), if post { "P" } else { "x" })
}

/// The setups between, the one before the last, the Z of the vise on `main` (measured at af409936ce) and now. Setup3
/// takes 3 mm off, so the vise stands at 0; a turned or an empty one leaves the block, at -3; the cut of Setup1 alone is
/// at -1. No row is refused, and each one posts on both.
#[test]
fn a_pick_and_a_change_of_machine_before_the_vise() {
    for (between, third, main, now) in [
        (&[][..], "b", 0.0, 0.0), (&[""][..], "b", 0.0, 0.0), (&["+"][..], "b", 0.0, 0.0), (&["n+"][..], "b", 0.0, 0.0), (&["b"][..], "b", 0.0, 0.0),
        (&["b+"][..], "b", 0.0, 0.0), (&["bn+"][..], "b", 0.0, 0.0), (&["+", "b+"][..], "b", 0.0, 0.0), (&["b+", "+"][..], "b", 0.0, 0.0),
        (&["n+", "bn+"][..], "b", 0.0, 0.0), (&["+"][..], "b+", 0.0, 0.0), (&["bn+"][..], "b+", 0.0, 0.0), (&["+"][..], "bt+", -3.0, -3.0),
        (&["b+"][..], "bt+", -3.0, -3.0), (&["+"][..], "", 0.0, 0.0), (&["b+"][..], "", 0.0, 0.0), (&["+"][..], "e", -3.0, -3.0),
        // The part of the pick is in the vise of the second machine. The simulation has the cut of Setup1 here.
        (&["b+"][..], "e", -3.0, -1.0), (&["b+", "+"][..], "e", -3.0, -3.0),
    ] {
        let says = says(between, third);
        println!("MACHINE {between:?} {third} | {main:.1} | {says}");
        assert_eq!(says, format!("Z {now:.1}, 53.72 open, nothing, P"), "{between:?} {third}");
    }
}

/// Nothing was cut on the second machine, but somebody picked a narrower block there: that part lies in the vise, also
/// past an empty setup with the wide block. The rest chain reads the wide one and holds, as on one machine alone.
#[test]
fn a_picked_narrow_block_on_a_machine_that_cut_nothing() {
    for (between, third, now) in [(&["bn+"][..], "be", "Z -3.0, 40.00 open, in the carried stock, in the uncut stock, x"), (&["n+"][..], "e", "Z -3.0, 40.00 open, in the carried stock, in the uncut stock, x")] {
        println!("NARROW {between:?} {third} | {}", says(between, third));
        assert_eq!(says(between, third), now, "{between:?} {third}");
    }
}
