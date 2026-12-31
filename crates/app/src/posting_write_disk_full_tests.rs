//! Tests that a failed temporary write keeps the previous NC program.

use super::create_beside;
use std::io::Write;

#[test]
fn partial_temp_write_with_enospc_leaves_the_previous_program() {
    let dir = tempfile::tempdir().expect("temp folder");
    let path = dir.path().join("part.nc");
    std::fs::write(&path, "OLD").expect("old program");
    let result = create_beside(&path, "new", |file| {
        file.write_all(b"partial new contents")?;
        Err(std::io::Error::from_raw_os_error(28))
    });
    assert_eq!(result.expect_err("disk full").raw_os_error(), Some(28));
    assert_eq!(std::fs::read_to_string(&path).expect("previous program"), "OLD");
    assert_eq!(std::fs::read_dir(dir.path()).expect("list folder").count(), 1);
}
