//! The comparison of two tools of one name shows the tool that would land:
//! each cell of the library's side is what the document has after "Add library
//! tool", for a shipped tool and for one of My tools, on a machine with a low
//! top speed and a default holder, with a material, in mm and in inch.
//! Provenance: our own tests over our own store; no HSMWorks material
//! involved.

use camcraft_app::commands::SetWorkMaterial;
use camcraft_app::tools::{Tool, WorkMaterial};
use camcraft_app::units::Unit;

use super::add::{DEFAULT_HOLDER, FAST, landed, run, slow_mill, status};
use super::*;

/// The labels of the comparison that have `part`.
fn cells(h: &H, part: &str) -> Vec<String> {
    h.query_all_by_label_contains(part).filter_map(|n| n.accesskit_node().value()).collect()
}

/// The document has [`FAST`] as it lands here, with another diameter; the
/// comparison is open on the library's.
fn compared(mine: bool, unit: Unit, material: Option<WorkMaterial>, dir: &std::path::Path) -> H {
    let mut h = shell_harness();
    h.run_steps(2);
    slow_mill(&mut h);
    let tool = camcraft_app::tools::catalog().into_iter().find(|(n, _)| *n == FAST).expect("shipped").1;
    if material.is_some() {
        let s = &mut h.state_mut().state;
        let set = SetWorkMaterial::new(&s.world, material).expect("material");
        s.history.execute(&s.world, set);
        s.doc_version += 1;
    }
    store::add_tool(FAST, tool.clone(), &store::library_path(dir)).expect("saved");
    run(&mut h, CommandKind::AddCatalogTool { name: FAST.into(), tool });
    let (own, body) = landed(&h, FAST);
    assert!(own.rpm == 6000.0 && body.is_some_and(|b| b.machine_default), "{}", status(&h));
    run(&mut h, CommandKind::ChangeTool { name: FAST.into(), tool: Tool { diameter: 2.9, ..own } });
    run(&mut h, CommandKind::SetUnits(unit));
    open(&mut h, dir, ToolSource::Catalog);
    segment(&mut h, ALL);
    select(&mut h, &if mine { format!("mine:{FAST}") } else { FAST.to_owned() });
    click_window_button(&mut h, list::ADD);
    h.run_steps(3);
    assert!(h.state().state.tool_library.as_ref().is_some_and(|v| v.choice.is_some()), "both are shown: {}", status(&h));
    h
}

#[test]
fn the_comparison_shows_what_lands_and_nothing_that_is_equal() {
    for (mine, unit, material) in [
        (false, Unit::Millimeters, None),
        (true, Unit::Millimeters, None),
        (false, Unit::Inches, None),
        (true, Unit::Inches, None),
        (false, Unit::Millimeters, Some(WorkMaterial::ALL[0])),
        (true, Unit::Millimeters, Some(WorkMaterial::ALL[0])),
    ] {
        let said = format!("{} {unit:?} {material:?}", if mine { "My tools" } else { "Shipped" });
        let dir = folder("lands");
        let h = compared(mine, unit, material, &dir);
        assert!(cells(&h, "Diameter").iter().any(|c| c == "Diameter"), "{said}: the diameters differ");
        let speeds: Vec<String> = cells(&h, "Speed and feed");
        assert!(speeds.is_empty(), "{said}: the speed that lands is the one of the document: {:?}", cells(&h, " mm/min"));
        assert!(cells(&h, "different shape").is_empty(), "{said}: the two holders are one: {:?}", cells(&h, DEFAULT_HOLDER));
        let holders = cells(&h, "gauge ");
        assert_eq!(holders.len(), 2, "{said}: {holders:?}");
        assert_eq!(holders[0], holders[1], "{said}");
        let suffix = if unit == Unit::Inches { " in" } else { " mm" };
        assert!(holders[0].contains(DEFAULT_HOLDER) && holders[0].contains(suffix) && (unit == Unit::Millimeters || !holders[0].contains(" mm")), "{said}: {holders:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

/// A holder that is not the one that lands is still said to differ.
#[test]
fn a_moved_holder_is_said_beside_the_one_that_lands() {
    let dir = folder("moved");
    let mut h = compared(false, Unit::Millimeters, None, &dir);
    h.get_by_role_and_label(Role::Button, "Cancel").click();
    h.run_steps(3);
    run(&mut h, CommandKind::SetToolHolder { name: FAST.into(), entry: DEFAULT_HOLDER.into(), gauge: None, projection: Some(33.0) });
    click_window_button(&mut h, list::ADD);
    h.run_steps(3);
    let holders = cells(&h, "gauge ");
    assert_eq!(holders.len(), 2, "{holders:?} {}", status(&h));
    assert!(holders.iter().any(|w| w.contains("stick-out 33 mm")) && holders[0] != holders[1], "{holders:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Two holders whose words are the same in the unit of the document are still
/// said to differ.
#[test]
fn two_holders_that_read_the_same_are_said_to_differ() {
    let dir = folder("near");
    let mut h = shell_harness();
    h.run_steps(2);
    let tool = camcraft_app::tools::catalog().into_iter().find(|(n, _)| *n == FAST).expect("shipped").1;
    run(&mut h, CommandKind::AddCatalogTool { name: FAST.into(), tool });
    let hold = |projection| CommandKind::SetToolHolder { name: FAST.into(), entry: DEFAULT_HOLDER.into(), gauge: None, projection: Some(projection) };
    run(&mut h, hold(33.0));
    store::add_from(&h.state().state.world, FAST, &store::library_path(&dir)).expect("saved");
    run(&mut h, hold(33.00001));
    run(&mut h, CommandKind::SetUnits(Unit::Inches));
    open(&mut h, &dir, ToolSource::Catalog);
    segment(&mut h, MY_TOOLS);
    select(&mut h, &format!("mine:{FAST}"));
    click_window_button(&mut h, list::ADD);
    h.run_steps(3);
    let holders = cells(&h, "gauge ");
    assert_eq!(holders.len(), 2, "{holders:?} {}", status(&h));
    assert!(holders.iter().any(|w| w.ends_with(" in (different shape or setting)")), "{holders:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// The shipped tool beside the same tool with a longer flute, on a machine with
/// a limit of 6000 rpm and a default holder: the flute is the one difference. A
/// tool that came in with the longer flute sits 3 mm further out of the holder,
/// and the row of the holder says that and no more.
#[test]
fn a_longer_flute_is_the_one_difference_of_a_shipped_tool() {
    for ground_later in [true, false] {
        let dir = folder("flute");
        let mut h = shell_harness();
        h.run_steps(2);
        slow_mill(&mut h);
        let tool = camcraft_app::tools::catalog().into_iter().find(|(n, _)| *n == FAST).expect("shipped").1;
        let longer = |t: &Tool| Tool { flute_len: t.flute_len + 3.0, ..t.clone() };
        if ground_later {
            run(&mut h, CommandKind::AddCatalogTool { name: FAST.into(), tool });
            let long = longer(&landed(&h, FAST).0);
            run(&mut h, CommandKind::ChangeTool { name: FAST.into(), tool: long });
        } else {
            run(&mut h, CommandKind::AddCatalogTool { name: FAST.into(), tool: longer(&tool) });
        }
        open(&mut h, &dir, ToolSource::Catalog);
        segment(&mut h, ALL);
        select(&mut h, FAST);
        click_window_button(&mut h, list::ADD);
        h.run_steps(3);
        assert!(cells(&h, "Flute length").iter().any(|c| c == "Flute length"), "{}", status(&h));
        assert!(cells(&h, "Speed and feed").is_empty() && cells(&h, "different shape").is_empty(), "{:?}", cells(&h, "mm"));
        let holders = cells(&h, "gauge ");
        assert!(holders.len() == 2 && (holders[0] == holders[1]) == ground_later && holders.iter().all(|w| w.contains(DEFAULT_HOLDER)), "{holders:?}");
        h.get_by_role_and_label(Role::Button, "Add library tool").click();
        h.run_steps(4);
        let (added, body) = landed(&h, &format!("{FAST} (2)"));
        assert!((added.rpm, added.feed) == (6000.0, 360.0) && body.is_some_and(|b| b.machine_default), "{}", status(&h));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
