//! The hold of #9212: a path that counts on a hole that not each copy has is
//! out of date, also when it was made before the folder. Provenance: our own tests.

use super::*;
use camcraft_app::commands::EditOperationParams;

fn drilled() -> (World, History) {
    let (w, h, _, _) = job(BLOCK, "tap", &drill(5.0, &[0.0], (TOP, TOP, 4.0)), &tap());
    (w, h)
}

#[test]
fn the_folder_its_copies_and_the_drill_are_in_the_stamp() {
    let (w, mut h) = drilled();
    folder(&w, &mut h, &ROW, &[OP]);
    let why = operation::stale_reason(&w, &model::find_by_name(&w, OP).expect("op")).expect("stale");
    assert!(why.contains("pattern folder") && why.contains(AHEAD), "{why}");
    // One copy at the drill, and the folder with the drill in it, are the job that was planned.
    change(&w, OP, |d| d.disabled_instances = vec![2]);
    assert_eq!(status(&w, OP), OpStatus::Ok);
    change(&w, OP, |d| d.disabled_instances = vec![]);
    assert_eq!(status(&w, OP), OpStatus::Stale);
    change(&w, OP, |d| d.members = vec![AHEAD.into(), OP.into()]);
    // #9281: the path is read at each copy, so it is made again.
    assert_eq!(status(&w, OP), OpStatus::Stale);
    for name in [AHEAD, OP] {
        generate(&w, &mut h, name).expect("in one folder");
    }
    assert!(post(&w).is_ok());
    // The drill leaves the folder after Generate.
    change(&w, OP, |d| d.members = vec![OP.into()]);
    assert_eq!(status(&w, OP), OpStatus::Stale);
    assert!(post(&w).is_err());
}

#[test]
fn the_copies_of_the_drill_are_in_the_stamp() {
    let (w, mut h) = drilled();
    folder(&w, &mut h, &ROW, &[AHEAD]);
    folder(&w, &mut h, &ROW, &[OP]);
    assert_eq!(status(&w, OP), OpStatus::Stale, "each place of the drill is in the stamp");
    generate(&w, &mut h, OP).expect("a hole at each copy");
    assert_eq!(status(&w, OP), OpStatus::Ok);
    change(&w, AHEAD, |d| d.disabled_instances = vec![2]);
    assert_eq!(status(&w, OP), OpStatus::Stale);
    change(&w, AHEAD, |d| d.kind = PatternKind::Linear { dir: [1.0, 0.0, 0.0], count: 2, spacing: 50.0 });
    assert_eq!(status(&w, OP), OpStatus::Stale);
    assert!(post(&w).is_err());
}

/// A pre-drilled entry goes back to the helix, and says why. When the drill comes into the folder it is used again.
#[test]
fn a_pre_drilled_entry_goes_back_to_the_helix() {
    let (w, mut h, _, down) = job(BLOCK, "slot", &drill(6.0, &[0.0], (TOP, TOP, 4.0)), &mill(OpType::Slot, TOP, 12.0, true));
    let helix = |p: &Toolpath| p.moves.iter().any(|m| m.arc.is_some() && m.to.z < m.from.z - 1e-6);
    assert!(!helix(&down));
    folder(&w, &mut h, &ROW, &[OP]);
    let path = generate(&w, &mut h, OP).expect("the asked entry");
    assert!(helix(&path));
    assert!(path.notes.iter().any(|n| n.contains("no drilling operation ahead") || n.contains("not used")), "{:?}", path.notes);
    assert!(post(&w).is_ok());
    change(&w, OP, |d| d.members = vec![AHEAD.into(), OP.into()]);
    assert_eq!(status(&w, OP), OpStatus::Stale);
    assert_eq!(generate(&w, &mut h, OP).expect("the drilled hole").moves, down.moves);
    h.execute(&w, EditOperationParams::with_suppressed(&w, AHEAD, true).expect("suppress"));
    assert!(post(&w).is_err(), "the drill is not in the program");
}
