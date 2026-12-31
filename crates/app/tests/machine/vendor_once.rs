//! #7016: the machine shows its vendor once in the Machine Properties row
//! and the one-line summary. The built-in Picomax 55 names its vendor in
//! both fields of its file; a model without the vendor still gets it.
//!
//! Gate map: covers post::machine (rows, limits).
//! Provenance: our own tests, specced from the issue's "Done means".

use camcraft_app::machine::Machine;
use camcraft_app::units::Unit;

const NAME: &str = "Fehlmann Picomax 55 (iTNC 530)";

fn machine(vendor: &str, model: &str) -> Machine {
    Machine { vendor: vendor.into(), model: model.into(), ..Default::default() }
}

fn row(m: &Machine, key: &str) -> String {
    m.rows(Unit::Millimeters).into_iter().find(|(l, _)| *l == key).map(|(_, v)| v).unwrap_or_default()
}

#[test]
fn the_built_in_picomax_shows_fehlmann_once() {
    let text = camcraft_app::posting::builtin_machine_text(NAME).expect("built-in file");
    let m = camcraft_app::machine::parse_mch(text).expect("parses");
    assert_eq!((m.vendor.as_str(), m.model.as_str()), ("Fehlmann", NAME), "the file data is unchanged");
    assert_eq!(row(&m, "Machine"), NAME);
    assert_eq!(m.display_name(), NAME);
    assert_eq!(m.summary().matches("Fehlmann").count(), 1, "{}", m.summary());
}

#[test]
fn a_model_without_the_vendor_gets_it_and_edge_cases_hold() {
    assert_eq!(row(&machine("Acme", "Mill 5"), "Machine"), "Acme Mill 5");
    assert_eq!(machine("Acme", "ACME Mill 5").display_name(), "ACME Mill 5", "any case");
    assert_eq!(machine("Acme", "Acmetron 5").display_name(), "Acme Acmetron 5", "whole word only");
    assert_eq!(machine("Acme", "Acme").display_name(), "Acme");
    assert_eq!(machine("", "Mill").display_name(), "Mill");
    assert_eq!(machine("Acme", "").display_name(), "Acme");
    assert_eq!(row(&machine("", ""), "Machine"), "not stated");
    assert!(machine("Acme", "Acme Mill").summary().contains("Acme Mill - "));
}
