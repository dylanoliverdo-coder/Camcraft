//! Flow v2 4.6: the tools of the document stand under the machine that carries
//! them, and a tool that two machines use stands under both.
//! Gate map: covers app::tool_machines.
//! Provenance: our own tests over our own document model.

use camcraft_app::commands::{CreateSetup, SetOperationSetup, SetSetupMachine};
use camcraft_app::tool_machines::of;

use super::*;

#[test]
fn each_tool_stands_under_the_machines_that_use_it() {
    let (world, mut h) = two_tool_job();
    h.execute(&world, AddTool::new(&world, "EM-1000-4FL", tool("EM-1000-4FL")).expect("a tool that no operation uses"));
    let one = of(&world);
    assert_eq!(one.len(), 1, "a document without setups is one machine");
    assert_eq!(one[0].tools, ["EM-0400-2FL", "EM-0600-4FL"], "a tool that no operation uses stands under no machine");

    h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup1"));
    h.execute(&world, CreateSetup::new(&world, None, Some("Setup1")).expect("Setup2"));
    assert_eq!(of(&world)[0].label(), "no machine \u{b7} Setup1, Setup2", "one machine, its two setups");
    h.execute(&world, SetSetupMachine::builtin(&world, "Setup2", "VMC 3-axis").expect("its own machine"));
    assert_eq!(of(&world).len(), 1, "a machine that carries no tool is left out");
    h.execute(&world, SetOperationSetup::new(&world, "Face2", Some("Setup2")).expect("Face2 moves"));
    let two = of(&world);
    assert_eq!(two.iter().map(|c| c.tools.clone()).collect::<Vec<_>>(), [["EM-0400-2FL"], ["EM-0600-4FL"]]);
    assert!(two[1].label().ends_with("\u{b7} Setup2"), "{}", two[1].label());

    // The same tool on both machines stands under both.
    let e = model::find_by_name(&world, "Face2").expect("Face2");
    let op = model::operation_of(&world, &e).expect("an operation");
    h.execute(&world, CreateOperation::new(&world, "Face3", "EM-0600-4FL", op.src.clone(), op.params.clone()).expect("Face3"));
    h.execute(&world, SetOperationSetup::new(&world, "Face3", Some("Setup1")).expect("into Setup1"));
    let both = of(&world);
    assert!(both.iter().all(|c| c.tools.iter().any(|t| t == "EM-0600-4FL")), "{both:?}");
    assert!(both.iter().all(|c| c.tools.iter().all(|t| t != "EM-1000-4FL")), "{both:?}");

    // A second operation with the same tool on the same machine adds no second entry.
    h.execute(&world, CreateOperation::new(&world, "Face4", "EM-0600-4FL", op.src.clone(), op.params.clone()).expect("Face4"));
    h.execute(&world, SetOperationSetup::new(&world, "Face4", Some("Setup1")).expect("into Setup1"));
    let again = of(&world);
    assert_eq!(again[0].tools, ["EM-0400-2FL", "EM-0600-4FL"], "{again:?}");
}
