//! Package-content contract of the release scripts and build workflows: what each package ships.
//! Provenance: our own release law (AGENTS.md "Commits and Releases") and #2590 (camcraft-sim ships
//! beside camcraft-ui).

/// #2590: every packaging file that ships `camcraft-cli` also ships `camcraft-sim`, beside it. A file
/// that names the CLI in N places (build, copy, sign, check) names the simulator at least N times.
#[test]
fn every_package_that_ships_the_cli_ships_camcraft_sim() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let files = [
        ".github/workflows/build-windows.yml",
        ".github/workflows/build-macos.yml",
        ".github/workflows/build-aur.yml",
        "aur/PKGBUILD",
        "scripts/package-linux.sh",
        "scripts/package-appimage.sh",
        "scripts/package-freebsd.sh",
        "scripts/package-macos.sh",
        "scripts/package-flatpak.sh",
        "scripts/package-snap.sh",
    ];
    for f in files {
        let text = std::fs::read_to_string(root.join(f)).unwrap_or_else(|e| panic!("{f}: {e}"));
        let cli = text.matches("camcraft-cli").count();
        let sim = text.matches("camcraft-sim").count();
        assert!(cli > 0, "{f} no longer ships camcraft-cli: update this list");
        assert!(sim >= cli, "{f}: camcraft-cli {cli} times, camcraft-sim {sim} times");
    }
    for f in [".github/workflows/build-linux.yml", ".github/workflows/build-macos.yml", ".github/workflows/build-windows.yml"] {
        let text = std::fs::read_to_string(root.join(f)).unwrap_or_else(|e| panic!("{f}: {e}"));
        let builds: Vec<&str> = text.lines().filter(|l| l.contains("cargo build")).collect();
        assert!(!builds.is_empty(), "{f}: no cargo build line");
        for l in builds {
            assert!(l.contains("-p camcraft-simview"), "{f}: build line without camcraft-simview: {l}");
        }
    }
}
