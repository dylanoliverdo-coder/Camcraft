//! CamCraft and SolidCraft stay two programs that share building blocks and file formats (docs/process/code.md,
//! "Two programs"). The list `xtask/two-programs.txt` names the packages that are the application SolidCraft: the
//! build does not use them. Its line `guard = off` ends the check. Provenance: the decision of the maintainer of 2026-12-30.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

const LIST: &str = "xtask/two-programs.txt";
const HELP: &str = "CamCraft and SolidCraft stay two programs (docs/process/code.md, \"Two programs\"); a change needs the word of the maintainer";

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).parent().map(Path::to_path_buf).unwrap_or_default()
}

/// The names of the list, or `None` when its guard is off. A list without a readable switch is on.
fn app_parts(list: &str) -> Option<BTreeSet<&str>> {
    let lines: Vec<&str> = list.lines().map(|l| l.split('#').next().unwrap_or("").trim()).filter(|l| !l.is_empty()).collect();
    let switch = |l: &&str| l.split_once('=').is_some_and(|(k, _)| k.trim() == "guard");
    if lines.iter().filter(|l| switch(l)).any(|l| l.split_once('=').is_some_and(|(_, v)| v.trim() == "off")) {
        return None;
    }
    Some(lines.into_iter().filter(|l| !switch(l)).collect())
}

/// The names of all packages of a `Cargo.lock`.
fn packages(lock: &str) -> BTreeSet<&str> {
    lock.lines().filter_map(|l| l.strip_prefix("name = \"")?.strip_suffix('"')).collect()
}

/// The packages of the build that are in the list; a name of the list may end with `*`.
fn used<'a>(lock: &'a str, app: &BTreeSet<&str>) -> Vec<&'a str> {
    let hit = |p: &str| app.iter().any(|a| a.strip_suffix('*').map_or(*a == p, |start| p.starts_with(start)));
    packages(lock).into_iter().filter(|p| hit(p)).collect()
}

#[test]
fn the_build_has_no_part_of_the_application_solidcraft() {
    let list = std::fs::read_to_string(root().join(LIST)).expect("the list");
    let lock = std::fs::read_to_string(root().join("Cargo.lock")).expect("Cargo.lock");
    let Some(app) = app_parts(&list) else { return };
    assert!(!app.is_empty(), "the list is empty: write `guard = off` to end the check");
    assert!(packages(&lock).contains("egui"), "Cargo.lock is not read");
    let found = used(&lock, &app);
    assert!(found.is_empty(), "{found:?} is in {LIST}. {HELP}");
}

#[test]
fn a_part_of_the_application_is_found_and_the_switch_ends_it() {
    let lock = "[[package]]\nname = \"solidcraft-engine\"\n\n[[package]]\nname = \"solidcraft-ui-kit\"\n\n[[package]]\nname = \"solidcraft-feature-holes\"\n";
    let app = app_parts("# a\nguard = on # why\nsolidcraft-engine # the session\nsolidcraft-feature-*\nsolidcraft-ui\n").expect("on");
    assert_eq!(used(lock, &app), ["solidcraft-engine", "solidcraft-feature-holes"], "shared parts are welcome");
    assert!(app_parts("solidcraft-engine\n").is_some(), "no switch: the guard is on");
    assert!(app_parts("guard = off # until 1.0\nsolidcraft-engine\n").is_none());
}
