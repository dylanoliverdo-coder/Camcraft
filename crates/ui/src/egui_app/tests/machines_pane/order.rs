//! The Machines list order (issue #5987): natural alphabetical order of the
//! machine name, display only.
//! Provenance: our own tests, specced from the issue; no HSMWorks material.
//!
//! Gate map (M4.4): covers ui::egui_app::machines_pane.

use super::super::super::machines_pane::{display_order, natural_cmp};
use super::{blank_harness, open_machines};

/// #5987: the list is in natural alphabetical order of the machine name:
/// case-insensitive, a run of digits by its value.
#[test]
fn natural_order_puts_770m_before_1100mx_and_ignores_case() {
    use std::cmp::Ordering::{Greater, Less};
    assert_eq!(natural_cmp("Tormach 440", "Tormach 770M"), Less);
    assert_eq!(natural_cmp("Tormach 770M", "Tormach 1100MX"), Less);
    assert_eq!(natural_cmp("Tormach 1500MX", "Tormach 1100MX"), Greater);
    assert_eq!(natural_cmp("fehlmann", "Haas"), Less);
    assert_eq!(natural_cmp("VMC 3-axis", "vmc 3-axis"), Less, "same name in another case: text order breaks the tie");
    assert_eq!(natural_cmp("vmc 3-axis", "VMC 3-axis2"), Less);
    assert_eq!(natural_cmp("T2", "T10"), Less);
    assert_eq!(natural_cmp("T007", "T8"), Less);
    assert_eq!(natural_cmp("T007", "T7"), Less, "equal values: text order breaks the tie");
    let mut names = ["Tormach 1100MX", "VMC 3-axis", "tormach 770M", "Fehlmann Picomax 55", "Tormach 440"];
    names.sort_by(|a, b| natural_cmp(a, b));
    assert_eq!(names, ["Fehlmann Picomax 55", "Tormach 440", "tormach 770M", "Tormach 1100MX", "VMC 3-axis"]);
}

/// #5987: the shown rows follow that order under every kind filter, and
/// the list itself (its indices, which the selection holds) keeps load order.
#[test]
fn the_shown_rows_are_in_natural_order_for_every_kind_filter() {
    use camcraft_app::machine::Kind;
    let mut h = blank_harness();
    h.run();
    open_machines(&mut h);
    let list = h.state().state.machines_pane.list.clone().expect("the catalogue was read");
    let loaded: Vec<String> = list.iter().map(|e| e.name.clone()).collect();
    let want: Vec<String> = camcraft_app::posting::MACHINES.iter().map(|(n, _)| (*n).to_owned()).collect();
    assert_eq!(loaded, want, "the sort is display only");
    let kinds = [None, Some(Kind::Mill), Some(Kind::Lathe), Some(Kind::MillTurn), Some(Kind::Plasma),
        Some(Kind::Waterjet), Some(Kind::Laser), Some(Kind::WireEdm), Some(Kind::SinkerEdm)];
    let all: Vec<&str> = display_order(&list, None).iter().filter_map(|&i| list.get(i)).map(|e| e.name.as_str()).collect();
    let at = |n: &str| all.iter().position(|x| *x == n).expect("the library lists it");
    assert!(at("Fehlmann Picomax 55 (iTNC 530)") < at("VMC 3-axis"), "Fehlmann before VMC");
    for k in kinds {
        let rows = display_order(&list, k);
        let shown = list.iter().filter(|e| k.is_none_or(|k| e.kind == Some(k))).count();
        assert_eq!(rows.len(), shown, "every machine of the filter shows once");
        let names: Vec<&str> = rows.iter().filter_map(|&i| list.get(i)).map(|e| e.name.as_str()).collect();
        for w in names.windows(2) {
            assert_ne!(natural_cmp(w[0], w[1]), std::cmp::Ordering::Greater, "{} before {} under {k:?}", w[0], w[1]);
        }
    }
}
