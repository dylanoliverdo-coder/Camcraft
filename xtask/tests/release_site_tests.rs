// Provenance: issues #1832, #3276, #5833, #5844 and the repository's release workflow contract.
use std::{fs, path::Path};

const BUILD_WORKFLOWS: &[(&str, &str)] = &[
    ("build-linux.yml", r#""ubuntu-22.04""#),
    ("build-macos.yml", r#""macos-15""#),
    ("build-windows.yml", r#""windows-latest""#),
    ("build-aur.yml", r#""ubuntu-latest""#),
    ("build-snap.yml", r#""ubuntu-22.04""#),
    ("build-flatpak.yml", r#""ubuntu-22.04""#),
    ("build-wasm.yml", r#""ubuntu-24.04""#),
    ("build-site.yml", r#""ubuntu-latest""#),
];

fn workflow_file(name: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../.github/workflows").join(name);
    fs::read_to_string(&path).unwrap_or_else(|e| panic!("read .github/workflows/{name}: {e}"))
}

fn workflow() -> String {
    workflow_file("release.yml")
}

/// One job of a workflow file: from its `  <name>:` line up to the next job
/// (a line indented two spaces) or the end of the file.
fn job_in(wf: &str, name: &str) -> String {
    let body = wf
        .split_once(&format!("\n  {name}:\n"))
        .unwrap_or_else(|| panic!("workflow has a {name} job"))
        .1;
    body.lines()
        .take_while(|line| line.is_empty() || line.starts_with("   ") || line.starts_with("  #"))
        .collect::<Vec<_>>()
        .join("\n")
}

fn job(name: &str) -> String {
    job_in(&workflow(), name)
}

/// The job's own `if:` condition, trimmed (None when it has none).
fn condition(name: &str) -> Option<String> {
    job(name)
        .lines()
        .find_map(|l| l.strip_prefix("    if: ").map(|c| c.trim().to_string()))
}

fn on_block(wf: &str) -> &str {
    let on = wf.split_once("\non:\n").expect("workflow has an on: block").1;
    on.split_once("\n\n").map_or(on, |(head, _)| head)
}

fn job_steps(job_text: &str) -> Vec<String> {
    let steps = job_text.split_once("\n    steps:\n").expect("job has steps").1;
    steps.split("\n      - ").map(|s| s.trim_start_matches("      - ").to_string()).collect()
}

fn job_permissions(job_text: &str) -> Vec<String> {
    let perms = job_text.split_once("\n    permissions:\n").expect("job has permissions").1;
    perms.lines().take_while(|l| l.starts_with("      ")).map(|l| l.trim().to_string()).collect()
}

#[test]
fn the_site_job_runs_the_site_tests_with_its_pinned_zola() {
    let site_wf = workflow_file("build-site.yml");
    let build = job_in(&site_wf, "build");
    let install = build.find("- name: Install pinned Zola").expect("build-site installs Zola");
    let tests = build.find("- name: Site tests").expect("build-site runs the site tests (#1832)");
    assert!(install < tests, "the site tests run after Zola is installed");
    let step = &build[tests..];
    let step = step[1..].split_once("\n      - ").map_or(step, |(s, _)| s);
    assert!(
        step.lines().any(|l| l.trim() == "run: python3 -m unittest discover -s site/tests -v"),
        "the step runs every site test, the operation reference included:\n{step}"
    );
    assert!(step.lines().any(|l| l.trim() == "ZOLA: /tmp/zola"), "the tests build with the pinned Zola:\n{step}");
    assert!(!step.contains("continue-on-error"), "a red site test fails the site job:\n{step}");
}

#[test]
fn site_only_dispatch_runs_only_site_and_pages() {
    // #3276, #5833, #5844: triggers stay push + workflow_dispatch; wasm runs after publish.
    let wf = workflow();
    let on = on_block(&wf);
    let triggers: Vec<&str> =
        on.lines().filter(|l| l.starts_with("  ") && !l.starts_with("   ")).map(str::trim).collect();
    assert_eq!(triggers, ["push:", "workflow_dispatch:"], "release.yml triggers:\n{on}");
    assert!(on.contains("      site_only:\n"), "workflow_dispatch has the site_only input:\n{on}");
    assert!(
        on.contains("        type: boolean\n        default: false"),
        "site_only is a boolean, off by default:\n{on}"
    );

    for name in ["linux", "macos", "windows"] {
        assert_eq!(condition(name).as_deref(), Some("${{ !inputs.site_only }}"), "{name} skips on site_only");
        assert!(
            job(name).contains(&format!("    uses: ./.github/workflows/build-{name}.yml")),
            "{name} calls build-{name}.yml"
        );
    }
    for name in ["aur", "snap", "flatpak"] {
        let j = job(name);
        assert!(j.contains("    needs: linux"), "{name} follows linux");
        assert!(
            j.contains(&format!("    uses: ./.github/workflows/build-{name}.yml")),
            "{name} calls build-{name}.yml"
        );
        assert_eq!(condition(name), None, "{name} has no condition of its own");
    }

    // publish waits for all six platform builds and stays tag-only.
    assert!(
        job("publish").contains("    needs: [windows, linux, macos, aur, snap, flatpak]"),
        "publish waits for all six platform builds"
    );
    assert_eq!(
        condition("publish").as_deref(),
        Some("${{ !cancelled() && !inputs.site_only && startsWith(github.ref, 'refs/tags/') }}"),
        "publish is tag-only and skips on site_only"
    );

    // #5833, #5844: wasm waits for publish, runs unless cancelled or site_only; site waits for wasm.
    assert!(job("wasm").contains("    needs: publish"), "wasm runs after publish");
    assert!(job("wasm").contains("    uses: ./.github/workflows/build-wasm.yml"), "wasm calls build-wasm.yml");
    assert_eq!(
        condition("wasm").as_deref(),
        Some("${{ !cancelled() && !inputs.site_only }}"),
        "wasm runs after publish and skips on site_only"
    );
    assert!(job("site").contains("    needs: [wasm]"), "site waits for wasm");
    assert!(job("site").contains("    uses: ./.github/workflows/build-site.yml"), "site calls build-site.yml");
    assert_eq!(condition("site").as_deref(), Some("${{ !cancelled() }}"));

    // pages: the tag path as before, or a site_only dispatch from a site/* branch.
    assert!(job("pages").contains("    needs: [site, publish]"), "pages waits for site and publish");
    let pages = condition("pages").expect("pages has a condition");
    assert!(pages.contains("needs.site.result == 'success'"), "{pages}");
    assert!(
        pages.contains("(startsWith(github.ref, 'refs/tags/') && needs.publish.result == 'success')"),
        "the tag path still waits for publish: {pages}"
    );
    assert!(
        pages.contains(
            "(github.event_name == 'workflow_dispatch' && inputs.site_only && startsWith(github.ref, 'refs/heads/site/'))"
        ),
        "a site_only dispatch deploys only from a site/* branch: {pages}"
    );
}

#[test]
fn site_only_dispatch_can_take_the_app_of_an_earlier_run() {
    // #3276, #5844: release.yml accepts wasm_run (and compatibility alias app_run_id)
    // and passes wasm_run + wasm_result to build-site.yml.
    let wf = workflow();
    let on = on_block(&wf);
    for input_name in ["wasm_run", "app_run_id"] {
        let block = on
            .split_once(&format!("      {input_name}:\n"))
            .unwrap_or_else(|| panic!("workflow_dispatch has the {input_name} input"))
            .1;
        assert!(
            block.contains("        type: string\n        default: ''"),
            "{input_name} is a string, empty by default:\n{on}"
        );
    }

    let caller_site = job("site");
    assert_eq!(job_permissions(&caller_site), ["contents: read", "actions: read"], "caller site permissions");
    assert!(caller_site.contains("wasm_result: ${{ needs.wasm.result }}"), "{caller_site}");
    assert!(
        caller_site.contains("wasm_run: ${{ inputs.site_only && (inputs.wasm_run || inputs.app_run_id) || '' }}"),
        "{caller_site}"
    );

    // build-site.yml reads artifacts with least privilege (contents: read, actions: read).
    let site_wf = workflow_file("build-site.yml");
    let build = job_in(&site_wf, "build");
    assert_eq!(job_permissions(&build), ["contents: read", "actions: read"], "build-site permissions");

    let steps = job_steps(&build);
    let downloads: Vec<&String> =
        steps.iter().filter(|s| s.starts_with("uses: actions/download-artifact@v4")).collect();
    assert_eq!(downloads.len(), 2, "one download from this run, one from wasm_run");

    let own = downloads[0];
    assert!(own.contains("if: ${{ inputs.wasm_result == 'success' && inputs.wasm_run == '' }}"), "{own}");
    assert!(own.contains("continue-on-error: true"), "{own}");
    assert!(!own.contains("run-id:"), "{own}");

    let earlier = downloads[1];
    assert!(earlier.contains("if: ${{ inputs.wasm_run != '' }}"), "{earlier}");
    assert!(earlier.contains("name: wasm-app"), "{earlier}");
    assert!(earlier.contains("path: /tmp/wasm-app"), "{earlier}");
    assert!(earlier.contains("run-id: ${{ inputs.wasm_run }}"), "{earlier}");
    assert!(earlier.contains("github-token: ${{ github.token }}"), "{earlier}");
    assert!(
        !earlier.lines().any(|l| l.trim().starts_with("continue-on-error:")),
        "a failed download of the asked-for app fails the site:\n{earlier}"
    );

    let check = steps
        .iter()
        .position(|s| s.starts_with("name: Earlier run of the browser build"))
        .expect("a step checks wasm_run");
    let download_at = steps.iter().position(|s| std::ptr::eq(s, earlier)).expect("the download is a step");
    assert!(check < download_at, "wasm_run is checked before the download");

    let is_app = steps
        .iter()
        .find(|s| s.starts_with("name: Is there a browser build to publish"))
        .expect("build-site decides if there is an app");
    assert!(is_app.contains("WASM_RUN: ${{ inputs.wasm_run }}"), "{is_app}");
    assert!(is_app.contains("bash web/check-app-page.sh /tmp/wasm-app"), "{is_app}");
    assert!(is_app.contains("::error::the wasm-app artifact of run $WASM_RUN"), "{is_app}");

    for step in &steps {
        if let Some((_, script)) = step.split_once("run: |") {
            assert!(!script.contains("${{ inputs."), "an input is interpolated in a script:\n{step}");
        }
    }
}

#[test]
fn release_yml_is_a_short_orchestrator_with_no_build_steps() {
    let wf = workflow();
    let line_count = wf.lines().count();
    assert!(line_count <= 150, "release.yml must stay under 150 lines (got {line_count})");

    for forbidden in [
        "cargo build",
        "scripts/package-",
        "web/build-app-wasm.sh",
        "zola build",
        "makepkg",
        "secrets: inherit",
    ] {
        assert!(!wf.contains(forbidden), "release.yml must not contain {forbidden:?}");
    }

    let workflows_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../.github/workflows");
    assert!(
        !workflows_dir.join("aur-package.yml").exists(),
        "aur-package.yml was replaced by build-aur.yml"
    );
    for (file, _) in BUILD_WORKFLOWS {
        assert!(workflows_dir.join(file).is_file(), "missing .github/workflows/{file}");
        assert!(
            wf.contains(&format!("uses: ./.github/workflows/{file}")),
            "release.yml calls {file}"
        );
    }

    // Only publish has contents: write; only pages has pages: write and id-token: write.
    assert_eq!(wf.matches("contents: write").count(), 1, "only publish has contents: write");
    assert!(job("publish").contains("contents: write"), "publish holds contents: write");
    assert_eq!(wf.matches("pages: write").count(), 1, "only pages has pages: write");
    assert_eq!(wf.matches("id-token: write").count(), 1, "only pages has id-token: write");
    assert!(job("pages").contains("pages: write") && job("pages").contains("id-token: write"));

    // Signing secrets are passed explicitly by name to macos and windows only.
    let macos = job("macos");
    for secret in [
        "CAMCRAFT_MACOS_CERT_P12_BASE64",
        "CAMCRAFT_MACOS_CERT_PASSWORD",
        "CAMCRAFT_MACOS_NOTARY_KEY_BASE64",
        "CAMCRAFT_MACOS_NOTARY_KEY_ID",
        "CAMCRAFT_MACOS_NOTARY_ISSUER_ID",
    ] {
        assert!(macos.contains(&format!("{secret}: ${{{{ secrets.{secret} }}}}")), "macos passes {secret}");
    }
    let windows = job("windows");
    for secret in ["CAMCRAFT_SIGN_CERT_BASE64", "CAMCRAFT_SIGN_CERT_PASSWORD"] {
        assert!(windows.contains(&format!("{secret}: ${{{{ secrets.{secret} }}}}")), "windows passes {secret}");
    }
    for no_secret_job in ["linux", "aur", "snap", "flatpak", "wasm", "site"] {
        assert!(!job(no_secret_job).contains("secrets:"), "{no_secret_job} passes no secrets");
    }
}

#[test]
fn every_build_workflow_supports_call_and_dispatch_with_least_privilege() {
    for (file, default_runner) in BUILD_WORKFLOWS {
        let wf = workflow_file(file);
        let on = on_block(&wf);
        let triggers: Vec<&str> =
            on.lines().filter(|l| l.starts_with("  ") && !l.starts_with("   ")).map(str::trim).collect();
        assert_eq!(triggers, ["workflow_call:", "workflow_dispatch:"], "{file} triggers:\n{on}");

        let (call_part, dispatch_part) =
            on.split_once("\n  workflow_dispatch:\n").expect("workflow_dispatch follows workflow_call");
        for (kind, part) in [("workflow_call", call_part), ("workflow_dispatch", dispatch_part)] {
            assert!(part.contains("      ref:\n"), "{file} {kind} has ref input");
            assert!(part.contains("      runner:\n"), "{file} {kind} has runner input");
            assert!(
                part.contains(&format!("default: '{default_runner}'")),
                "{file} {kind} defaults runner to JSON {default_runner}"
            );
        }

        let job_names: &[&str] = if *file == "build-macos.yml" {
            &["build-arm64", "build-x86_64", "package"]
        } else {
            &["build"]
        };
        for job_name in job_names {
            let j = job_in(&wf, job_name);
            assert!(
                j.contains(&format!("runs-on: ${{{{ fromJSON(inputs.runner || '{default_runner}') }}}}")),
                "{file} ({job_name}) uses JSON runner input with default {default_runner}"
            );
            assert!(j.contains("retention-days:"), "{file} ({job_name}) sets short artifact retention");
            for step in job_steps(&j) {
                if let Some((_, script)) = step.split_once("run: |") {
                    assert!(!script.contains("${{ inputs."), "{file} ({job_name}) interpolates inputs in run script:\n{step}");
                }
            }
        }
        let non_comment_lines: Vec<&str> = wf.lines().filter(|l| !l.trim_start().starts_with('#')).collect();
        for forbidden_perm in ["contents: write", "pages: write", "id-token: write"] {
            assert!(
                !non_comment_lines.iter().any(|l| l.contains(forbidden_perm)),
                "{file} must not request {forbidden_perm}"
            );
        }
        assert!(!wf.contains("softprops/action-gh-release"), "{file} must not publish releases");
        assert!(!wf.contains("actions/deploy-pages"), "{file} must not deploy pages");
    }

    // macOS builds Apple Silicon by default and optional Intel in parallel, joining in package.
    let mac_wf = workflow_file("build-macos.yml");
    let mac_on = on_block(&mac_wf);
    assert_eq!(mac_on.matches("      intel:\n").count(), 2, "build-macos has intel input on both triggers");
    assert_eq!(
        mac_on.matches("        type: boolean\n        default: false").count(),
        2,
        "build-macos intel defaults to false on both triggers"
    );
    let arm = job_in(&mac_wf, "build-arm64");
    let intel = job_in(&mac_wf, "build-x86_64");
    let pkg = job_in(&mac_wf, "package");
    assert!(arm.contains("aarch64-apple-darwin") && !arm.contains("secrets."), "build-arm64 has no secrets");
    assert!(intel.contains("if: ${{ inputs.intel }}") && intel.contains("x86_64-apple-darwin") && !intel.contains("secrets."));
    assert!(pkg.contains("needs: [build-arm64, build-x86_64]"), "package joins parallel slice jobs");
    assert!(pkg.contains("macos-arm64") && pkg.contains("--universal"), "package defaults to arm64 with opt-in universal");

    // Windows re-exports its version output for release.yml's publish job.
    let win_wf = workflow_file("build-windows.yml");
    assert!(win_wf.contains("value: ${{ jobs.build.outputs.version }}"), "build-windows exports version");

    // Linux repackagers support standalone dispatch via linux_run_id.
    for file in ["build-aur.yml", "build-snap.yml", "build-flatpak.yml"] {
        let wf = workflow_file(file);
        assert!(wf.contains("      linux_run_id:\n"), "{file} accepts linux_run_id");
        assert!(wf.contains("run-id: ${{ inputs.linux_run_id }}"), "{file} downloads linux-packages from linux_run_id");
    }

    // Wasm uploads wasm-app and build-site accepts wasm_run on both triggers.
    assert!(workflow_file("build-wasm.yml").contains("name: wasm-app"), "build-wasm uploads wasm-app");
    let site_wf = workflow_file("build-site.yml");
    let site_on = on_block(&site_wf);
    assert_eq!(site_on.matches("      wasm_run:\n").count(), 2, "build-site takes wasm_run on both triggers");
}
