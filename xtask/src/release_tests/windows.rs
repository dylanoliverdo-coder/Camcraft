//! Windows package tests that run PowerShell on a release fixture.
//! Provenance: the `cargo xtask package` contract (#749) and release credits (#5202).

use super::{Command, Cut, Os, ReleaseArgs, args, contributors, pack, pkg, pkg_args, repo, write};

#[test]
fn package_stages_and_zips_on_windows() {
    let r = repo("main", "0.17.0");
    for e in pack::EXES {
        write(&r.0.join("bin"), &format!("{e}.exe"), "exe");
    }
    let mut out = Vec::new();
    let p = pkg::package(&r.0, &pkg_args(Some("0.17.0"), &r.0, false), Os::Windows, &mut |l| {
        out.push(l)
    })
    .expect("package");
    assert_eq!(p.files, 18);
    assert!(p.stage.join("camcraft-sim.exe").is_file());
    assert!(p.stage.join("post.exe").is_file() && p.stage.join("assets/ui/fonts/sans.ttf").is_file());
    assert!(p.zip.is_file(), "{out:?}");
    let expanded = r.0.join("expanded");
    let unzip = Command::new("powershell")
        .args([
            "-NoProfile", "-NonInteractive", "-Command",
            "Expand-Archive -LiteralPath $env:CAMCRAFT_TEST_ZIP -DestinationPath $env:CAMCRAFT_TEST_EXPANDED -ErrorAction Stop",
        ])
        .env("CAMCRAFT_TEST_ZIP", &p.zip)
        .env("CAMCRAFT_TEST_EXPANDED", &expanded)
        .output()
        .expect("start Expand-Archive");
    assert!(unzip.status.success(), "{}", String::from_utf8_lossy(&unzip.stderr));
    let archived = expanded.join(pack::stage_name("0.17.0")).join(contributors::MANIFEST);
    let staged = p.stage.join(contributors::MANIFEST);
    assert_eq!(
        std::fs::read(archived).expect("archived manifest"),
        std::fs::read(staged).expect("staged manifest")
    );
    // The release cut's zip phase is this same function: its dry run prints the same file list.
    let rc = repo("release/v0.17.0", "0.17.0");
    let mut cut = Cut::new(
        &rc.0,
        ReleaseArgs {
            skip_gate: true,
            skip_build: true,
            ..args("0.17.0")
        },
        Os::Windows,
    );
    assert_eq!(cut.phases(), Ok(()));
    let listed: Vec<&String> = cut.out.iter().filter(|l| l.starts_with("[dry-run]   ")).collect();
    assert_eq!(listed.len(), 18, "{:?}", cut.out);
}
