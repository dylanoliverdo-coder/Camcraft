//! #10010: the program goes to a second machine before the vise. The letters of a setup: `b`: on the second machine; `c`:
//! a Face; `p`: a probe; `o`: a Face that is off; `t`: turned over against the setup before; `+`: its own stock is
//! picked; `<`: it takes over; `l`: a lower block; `w`: a wider one. The last one takes the part over and has the vise.
//! Provenance: our own fixtures.

use super::steel::{Job, answer, block_at, boxed, chain, slab};
use super::*;

/// `None`: the program refuses the pick or the path of a cut there, so nobody can make that job.
fn job(all: &[&str]) -> Option<Job> {
    let mut j = chain(all.len(), slab([24.0, 18.0], 3.0, 18.0), RAW);
    let names: Vec<String> = (1..=all.len()).map(|i| format!("Setup{i}")).collect();
    let tool = catalog().into_iter().find(|(n, _)| *n == "PRB-0400").map(|(_, t)| t).expect("tool");
    j.1.execute(&j.0, AddTool::new(&j.0, "PRB-0400", tool).expect("tool"));
    let mut over = false;
    for (name, words) in names.iter().zip(all) {
        over ^= words.contains('t');
        if over {
            j.1.execute(&j.0, AlignPartToSetup::preset(&j.0, name, AlignPreset::FlipX).expect("turn"));
        }
        if words.contains('l') {
            block_at(&mut j, name, boxed(64.0, 53.72, 24.0), 0.0);
        }
        if words.contains('w') {
            block_at(&mut j, name, boxed(66.0, 53.72, 29.0), 0.0);
        }
        if words.contains('b') {
            j.1.execute(&j.0, SetSetupMachine::builtin(&j.0, name, "Tormach 770M").expect("a machine"));
        }
        if words.contains('+') {
            pick(&j.0, &mut j.1, name, StockSource::Own).then_some(())?;
        }
        if words.contains('<') {
            pick(&j.0, &mut j.1, name, StockSource::FromPrevious).then_some(())?;
        }
    }
    for (i, (name, words)) in names.iter().zip(all).enumerate() {
        if !words.contains(['c', 'o', 'p']) {
            continue;
        }
        let top = setup_stock::incoming(&j.0, name).map(|b| b.max[2]).ok().or_else(|| setup_stock::effective_stock_aabb(&j.0, Some(name)).map(|b| b.max.z)).expect("a top");
        if words.contains('c') || words.contains('o') {
            activate(&j.0, &mut j.1, name);
            let mut p = face(top - 1.0);
            if let OpParams::Face { clearance_z, .. } = &mut p {
                *clearance_z = Height::fixed(80.0);
            }
            j.1.execute(&j.0, CreateOperation::new(&j.0, &format!("Op{}", i + 1), TOOL, SrcRef::Stock, p).expect("a Face"));
            j.1.execute(&j.0, GenerateOperation::new(&j.0, &format!("Op{}", i + 1)).ok()?);
        }
        if words.contains('o') {
            j.1.execute(&j.0, EditOperationParams::with_suppressed(&j.0, &format!("Op{}", i + 1), true).expect("off"));
        }
        if words.contains('p') {
            activate(&j.0, &mut j.1, name);
            let mut p = KindInfo::ALL.iter().position(|k| k.label == "Probe").map(seed_params).expect("a probe kind");
            let OpParams::Probe { target, clearance_z, .. } = &mut p else { panic!("a probe") };
            (*target, *clearance_z) = ([0.0, 0.0, top], Height::fixed(80.0));
            j.1.execute(&j.0, CreateOperation::new(&j.0, &format!("Op{}", i + 1), "PRB-0400", SrcRef::Stock, p).expect("a probe"));
            j.1.execute(&j.0, GenerateOperation::new(&j.0, &format!("Op{}", i + 1)).ok()?);
        }
    }
    activate(&j.0, &mut j.1, names.last()?);
    Some(j)
}

/// The Z of the vise and if the program posts (`P`), one file for each machine; or the fit is refused for the machines.
fn says(job: Option<Job>, last: &str) -> String {
    let Some((world, mut h)) = job else { return "not made".into() };
    let cmd = match InsertVise::new(&world, &low_vise(6.0), Some(last), VisePlacement::FitStockTurned(0.0)) {
        Ok(cmd) => cmd,
        Err(e) if e.to_string().contains("different machines") => return "refused".into(),
        Err(e) => return e.to_string(),
    };
    let (z, open) = seat(&cmd);
    h.execute(&world, cmd);
    let mut p = contour(18.0, z + 7.0);
    if let OpParams::Contour { clearance_z, retract_z, .. } = &mut p {
        (*clearance_z, *retract_z) = (Height::fixed(80.0), Height::fixed(70.0));
    }
    h.execute(&world, CreateOperation::new(&world, "Last", TOOL, part(), p).expect("an outline"));
    let path = GenerateOperation::new(&world, "Last").map(|g| h.execute(&world, g)).is_ok();
    let dir = tempfile::tempdir().expect("a folder");
    let posts = path && posting::post_mounts(&world, &dir.path().join("a.nc")).is_ok();
    assert!(near(open, 53.72), "{open}");
    let held = Some(answer(&world)).filter(|a| a != "nothing").map_or_else(String::new, |a| format!(" {a}"));
    format!("{z:.1} {}{held}", if posts { "P" } else { "x" })
}

/// The setups, the answer of `main` (measured at af409936ce), and the one now. Where the machine of the vise cut nothing
/// before, its own block lies there, and the answer is the one of `main`. Back on a machine that cut before, the part
/// that it cut or the one from the other machine can be in the vise: the simulation refuses the whole program, and the
/// fit is refused too.
#[test]
fn a_vise_after_a_second_machine() {
    let mut other = Vec::new();
    for (all, main, now) in [
        (&["", "bc", "wp", "<"][..], "0.0 P", "0.0 P"),
        (&["", "bc", "w", "<"][..], "0.0 P", "0.0 P"),
        (&["", "bc", "", "<"][..], "0.0 x", "0.0 x"),
        (&["", "bc", "", "t"][..], "-8.0 x", "-8.0 x"),
        (&["", "bc", "lo", "wc<", "t"][..], "-2.0 x", "-2.0 x"),
        (&["", "bc", "l", "ct", "<"][..], "-3.0 P", "-3.0 P"),
        (&["c", "bp", "b<"][..], "0.0 x", "0.0 x"),
        (&["c", "b", "b<"][..], "0.0 x", "0.0 x"),
        (&["c", "b", "bt"][..], "-8.0 x", "-8.0 x"),
        (&["c", "bp", "bt"][..], "-8.0 x", "-8.0 x"),
        (&["c", "bw", "bc", "b<"][..], "0.0 x", "0.0 x"),
        (&["c", "bw", "b", "bt"][..], "-8.0 x", "-8.0 x"),
        (&["c", "bp", "", "<"][..], "0.0 x", "0.0 x"),
        (&["c", "bc", "c", "t"][..], "-7.0 P", "refused"),
        (&["c", "bc", "", "t"][..], "-8.0 x", "refused"),
        (&["c", "bt", "cw", "t"][..], "-7.0 P", "refused"),
        (&["c", "bl", "o", "t"][..], "-8.0 x", "refused"),
        (&["c", "b+", "", "t"][..], "-8.0 P", "-7.0 P"),
        (&["p", "bc", "", "t"][..], "-8.0 x", "-8.0 x"),
        (&["o", "bc", "", "t"][..], "-8.0 x", "-8.0 x"),
        (&["", "bp", "", "t"][..], "-8.0 x", "-8.0 x"),
        (&["", "bc", "+", "t"][..], "-8.0 x", "-8.0 x"),
        (&["c", "bc", "+", "t"][..], "-8.0 x", "-8.0 x"),
        // The way out: the own stock of Setup3 is picked.
        (&["c", "bc", "c+", "t"][..], "-7.0 P", "-7.0 P"),
    ] {
        let says = says(job(all), &format!("Setup{}", all.len()));
        println!("BACK {all:?} | {main} | {says}");
        if says != now {
            other.push(format!("{all:?}: {says}, not {now}"));
        }
        // No program of `main` goes for another reason than the way back.
        assert!(!main.ends_with('P') || now.ends_with('P') || all[0].contains('c') && now == "refused", "{all:?}");
    }
    assert!(other.is_empty(), "{other:#?}");
}

/// The words of the refusal, and the pick that the user makes then.
#[test]
fn the_own_stock_ends_the_refusal_after_a_way_back() {
    let mut j = job(&["c", "bc", "c", "t"]).expect("a job");
    let why = InsertVise::new(&j.0, &low_vise(6.0), Some("Setup4"), VisePlacement::FitStockTurned(0.0)).err().expect("not known").to_string();
    assert!(why.contains("into setup 'Setup3': the setups are on different machines"), "{why}");
    assert!(pick(&j.0, &mut j.1, "Setup3", StockSource::Own));
    again(&j.0, &mut j.1);
    assert_eq!(says(Some(j), "Setup4"), "-7.0 P");
}

/// Each form of this class: what the first machine did before (`c`, nothing, `p`, `o`) x the setup before the vise x the
/// place of the other machine, which cuts: between the two, before them, or directly before the vise. Then the answer of
/// `main` (measured at af409936ce) and the one now.
const FORMS: [(&str, &str, &str); 72] = [
    ("c,bc,,t", "-8.0 x", "refused"), ("bc,c,,t", "-8.0 P", "-7.0 P"), ("c,,bc,t", "refused", "refused"), ("c,bc,<,t", "not made", "not made"),
    ("bc,c,<,t", "-7.0 P", "-7.0 P"), ("c,<,bc,t", "refused", "refused"), ("c,bc,+,t", "-8.0 x", "-8.0 x"), ("bc,c,+,t", "-8.0 P", "-8.0 P"),
    ("c,+,bc,t", "refused", "refused"), ("c,bc,c,t", "-7.0 P", "refused"), ("bc,c,c,t", "-7.0 P", "-7.0 P"), ("c,c,bc,t", "refused", "refused"),
    ("c,bc,p,t", "-8.0 x", "refused"), ("bc,c,p,t", "-8.0 P", "-7.0 P"), ("c,p,bc,t", "refused", "refused"), ("c,bc,w,t", "-8.0 P", "refused"),
    ("bc,c,w,t", "-8.0 P", "-7.0 x in the carried stock"), ("c,w,bc,t", "refused", "refused"), (",bc,,t", "-8.0 x", "-8.0 x"),
    ("bc,,,t", "-8.0 x", "-8.0 x"), (",,bc,t", "refused", "refused"), (",bc,<,t", "not made", "not made"), ("bc,,<,t", "-8.0 x", "-8.0 x"),
    (",<,bc,t", "refused", "refused"), (",bc,+,t", "-8.0 x", "-8.0 x"), ("bc,,+,t", "-8.0 x", "-8.0 x"), (",+,bc,t", "refused", "refused"),
    (",bc,c,t", "-7.0 P", "-7.0 P"), ("bc,,c,t", "-7.0 P", "-7.0 P"), (",c,bc,t", "refused", "refused"), (",bc,p,t", "-8.0 x", "-8.0 x"),
    ("bc,,p,t", "-8.0 x", "-8.0 x"), (",p,bc,t", "refused", "refused"), (",bc,w,t", "-8.0 P", "-8.0 P"), ("bc,,w,t", "-8.0 P", "-8.0 P"),
    (",w,bc,t", "refused", "refused"), ("p,bc,,t", "-8.0 x", "-8.0 x"), ("bc,p,,t", "-8.0 x", "-8.0 x"), ("p,,bc,t", "refused", "refused"),
    ("p,bc,<,t", "not made", "not made"), ("bc,p,<,t", "-8.0 x", "-8.0 x"), ("p,<,bc,t", "refused", "refused"), ("p,bc,+,t", "-8.0 x", "-8.0 x"),
    ("bc,p,+,t", "-8.0 x", "-8.0 x"), ("p,+,bc,t", "refused", "refused"), ("p,bc,c,t", "-7.0 P", "-7.0 P"), ("bc,p,c,t", "-7.0 P", "-7.0 P"),
    ("p,c,bc,t", "refused", "refused"), ("p,bc,p,t", "-8.0 x", "-8.0 x"), ("bc,p,p,t", "-8.0 x", "-8.0 x"), ("p,p,bc,t", "refused", "refused"),
    ("p,bc,w,t", "-8.0 P", "-8.0 P"), ("bc,p,w,t", "-8.0 P", "-8.0 P"), ("p,w,bc,t", "refused", "refused"), ("o,bc,,t", "-8.0 x", "-8.0 x"),
    ("bc,o,,t", "-8.0 x", "-8.0 x"), ("o,,bc,t", "refused", "refused"), ("o,bc,<,t", "not made", "not made"), ("bc,o,<,t", "-8.0 x", "-8.0 x"),
    ("o,<,bc,t", "refused", "refused"), ("o,bc,+,t", "-8.0 x", "-8.0 x"), ("bc,o,+,t", "-8.0 x", "-8.0 x"), ("o,+,bc,t", "refused", "refused"),
    ("o,bc,c,t", "-7.0 P", "-7.0 P"), ("bc,o,c,t", "-7.0 P", "-7.0 P"), ("o,c,bc,t", "refused", "refused"), ("o,bc,p,t", "-8.0 x", "-8.0 x"),
    ("bc,o,p,t", "-8.0 x", "-8.0 x"), ("o,p,bc,t", "refused", "refused"), ("o,bc,w,t", "-8.0 P", "-8.0 P"), ("bc,o,w,t", "-8.0 P", "-8.0 P"),
    ("o,w,bc,t", "refused", "refused"),
];

/// The lowest Z of the metal by the simulation: of the whole program, or of the setups on the machine of the vise alone
/// where the program does not come back to it after a cut.
fn metal(all: &[&str]) -> Option<f64> {
    let last = format!("Setup{}", all.len());
    let (world, mut h) = job(all)?;
    if let Ok(b) = setup_stock::incoming(&world, &last) {
        return Some(b.min[2]);
    }
    let other = all.iter().position(|w| w.contains('b'))?;
    if all.iter().take(other).any(|w| w.contains('c')) {
        return None;
    }
    let name = format!("Setup{}", other + 1);
    h.execute(&world, camcraft_app::commands::DeleteEntity::new(&world, &format!("Op{}", other + 1)).ok()?);
    h.execute(&world, camcraft_app::commands::DeleteSetup::new(&world, &name).ok()?);
    again(&world, &mut h);
    setup_stock::incoming(&world, &last).ok().map(|b| b.min[2])
}

#[test]
fn each_form_of_another_machine_before_the_vise() {
    let all: Vec<Vec<&str>> = FORMS.iter().map(|f| f.0.split(',').collect()).collect();
    let next = std::sync::atomic::AtomicUsize::new(0);
    let part = || {
        let mut out = Vec::new();
        while let Some(all) = all.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
            out.push((all.join(","), says(job(all), &format!("Setup{}", all.len())), metal(all)));
        }
        out
    };
    let mut found: Vec<(String, String, Option<f64>)> = std::thread::scope(|s| {
        let threads: Vec<_> = (0..std::thread::available_parallelism().map_or(4, |n| n.get().min(12))).map(|_| s.spawn(part)).collect();
        threads.into_iter().flat_map(|t| t.join().unwrap_or_else(|e| std::panic::resume_unwind(e))).collect()
    });
    found.sort_by_key(|f| FORMS.iter().position(|row| row.0 == f.0));
    let mut other = Vec::new();
    for ((form, says, metal), (_, main, now)) in found.iter().zip(FORMS) {
        println!("FORM {form} | {main} | {says} | {metal:?}");
        if says != now {
            other.push(format!("{form}: {says}, not {now}"));
        }
        // The vise stands under the metal, wherever the simulation has it. A picked block is another part (#9854).
        let z = now.split(' ').next().and_then(|z| z.parse::<f64>().ok());
        assert!(form.contains('+') || z.zip(*metal).is_none_or(|(z, low)| near(z, low)), "{form}: {now}, the metal starts at {metal:?}");
        // A program of `main` goes only where its vise is not under the metal, or the program comes back to a machine
        // that cut before, or the other machine is directly before the vise.
        let back = form.starts_with("c,bc") && now == "refused";
        let wrong = main.split(' ').next().and_then(|z| z.parse::<f64>().ok()).zip(*metal).is_some_and(|(z, low)| !near(z, low));
        assert!(!main.ends_with('P') || now.ends_with('P') || back || wrong, "{form}: {main}, now {now}");
    }
    assert!(other.is_empty(), "{other:#?}");
}
