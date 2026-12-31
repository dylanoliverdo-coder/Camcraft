//! #7055: a program over two machines and posts, with the default Pause
//! between setups, says "one per machine and post" and names each file's
//! setups, machine and post - apart from a split per setup.
//! Provenance: our own fixtures over our own commands; no vendor material.

use super::{generate, mill_and_lathe, tmp};
use camcraft_app::posting::{self, SplitKind};

#[test]
fn two_machines_and_posts_are_named_as_a_split_per_machine_and_post() {
    let (world, mut h) = mill_and_lathe();
    generate(&world, &mut h, "Face1");
    generate(&world, &mut h, "Facing2");
    let files = posting::post_mounts(&world, &tmp("split-note", "nc")).expect("two mounts post");
    assert_eq!(files.len(), 2, "one file per mount");
    let kind = posting::split_kind(&world);
    assert_eq!(kind, SplitKind::PerMachineAndPost, "Between setups is the default Pause");
    let note = posting::posted_files_note(kind, &files, "mm");
    assert!(note.starts_with("posted 2 file(s) in mm, one per machine and post: "), "{note}");
    for f in &files {
        let name = f.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        assert!(note.contains(&format!("{name} = {}", f.mount.label())), "each file with its setups, machine and post: {note}");
        let _ = std::fs::remove_file(&f.path);
    }
    assert!(note.contains("bench-lathe") || note.contains("Fanuc Lathe"), "the lathe file names its machine or post: {note}");
}
