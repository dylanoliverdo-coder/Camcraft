//! Pins that a changed guide page selects the tests that read it (#10205).
//! Provenance: our own gate law; the red main of #10203.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use crate::quick::{self, Diff, Quick};

fn repo() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).parent().map(Path::to_path_buf).unwrap_or_default()
}

/// The suites that read one of `changed`.
fn readers(root: &Path, changed: &str) -> BTreeSet<String> {
    let (mut libs, mut whole, mut why) = (BTreeSet::new(), BTreeSet::new(), BTreeMap::new());
    super::map(root, &[changed.to_string()], &mut libs, &mut whole, &mut why).expect("readers");
    whole
}

#[test]
fn a_page_change_alone_plans_the_test_that_reads_it() {
    let changed = vec!["site/content/guide/model-to-machine.md".to_string()];
    let hunks = |_: &str| -> Vec<String> { Vec::new() };
    let diff = Diff { changed: &changed, untracked: &[], hunks: &hunks, before: &|_| None };
    for wide in [false, true] {
        let Ok(Quick::Plan(p)) = quick::plan_with(&repo(), &diff, false, wide) else { panic!("no plan") };
        let steps: Vec<String> = p.steps.iter().map(|s| format!("{} {:?}", s.name, s.args)).collect();
        assert!(steps.iter().any(|s| s.contains("docs_troubleshooting")), "wide {wide}: {steps:#?}");
    }
}

#[test]
fn each_known_reader_of_a_guide_page_is_selected() {
    for (page, suite) in [
        ("site/content/guide/model-to-machine.md", "app:docs_troubleshooting"),
        ("site/content/guide/check-and-post/posting.md", "app:docs_troubleshooting"),
        ("site/content/guide/reference/troubleshooting.md", "app:docs_troubleshooting"),
        ("site/content/guide/automate/ai.md", "app:ai_guide"),
        ("site/content/guide/automate/mcp.md", "app:mcp_doc_drift"),
        ("site/content/guide/getting-started/workflows.md", "app:first_router_part"),
        ("site/content/guide/set-up/setups.md", "app:machine_library"),
    ] {
        let got = readers(&repo(), page);
        assert!(got.contains(suite), "{page}: {suite} missing from {got:?}");
    }
    // A page that one test names does not select the reader of a different page.
    let got = readers(&repo(), "site/content/guide/set-up/setups.md");
    assert!(!got.contains("app:ai_guide") && !got.contains("app:docs_troubleshooting"), "{got:?}");
    // A file of the site outside its pages selects nothing here.
    assert!(readers(&repo(), "site/static/images/guide/setup-overview.png").is_empty());
}
