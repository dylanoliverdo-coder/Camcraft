//! Rotary Guided through the CLI's process lane (#6462): the twisted
//! bar's guided passes on the microARC's A, saved, then loaded,
//! generated and posted by `camcraft-cli process` with no special case.
//!
//! Provenance: our own test (#6462); moved out of `cli.rs` to keep the
//! top-level file under its size law.

use camcraft_app::commands::{History, SelectPost};
use camcraft_app::project;
use camcraft_app::schema::PostRef;

use super::{cli_str, code, tmp};

#[allow(dead_code)]
#[path = "../common/twisted_bar.rs"]
mod twisted_bar;

#[test]
fn process_lane_generates_and_posts_rotary_guided_with_no_special_case() {
    // #6462: the twisted bar's guided passes on the microARC's A,
    // through the PathPilot post - the CLI's process lane as is.
    let world = twisted_bar::world_on(0, twisted_bar::hand_change, twisted_bar::guided(0.0, None), "Tormach 770MX + microARC 4");
    twisted_bar::state_pivot(&world);
    let cmd = SelectPost::new(&world, PostRef::Named("Tormach PathPilot".into()));
    History::default().execute(&world, cmd.expect("post"));
    let proj = tmp("guided", "camproj");
    project::save(&world, &proj).expect("save fixture");
    let nc = tmp("guided", "nc");
    let o = cli_str(&["process", proj.to_str().unwrap(), "-o", nc.to_str().unwrap()]);
    assert_eq!(code(&o), 0, "{:?}", String::from_utf8_lossy(&o.stderr));
    let program = std::fs::read_to_string(&nc).expect("the -o lane posts");
    assert!(program.contains("ROTARY GUIDED"), "the section names the kind");
    assert!(program.lines().any(|l| l.starts_with("G93 G1") && l.contains(" A")), "the passes turn A");
    let _ = std::fs::remove_file(&proj);
    let _ = std::fs::remove_file(&nc);
}
