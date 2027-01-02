//! Provenance: issues #2740 and #10205 and our gate law: changed fixtures, guide pages and importers
//! select their readers.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Component, Path, PathBuf};

use crate::plan::ALL_CRATES;
use crate::{scan, suites};

fn fixture_component(path: &Path) -> bool {
    path.components().any(|c| {
        matches!(
            c.as_os_str().to_str(),
            Some("testdata" | "fixture" | "fixtures" | "golden" | "goldens" | "snapshots")
        )
    })
}

/// The guide pages of the site: tests read them by path (#10205).
const PAGES: &str = "site/content/";

// Lexical resolution also works for deleted inputs; canonicalize would lose their readers.
fn normalize(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for part in path.components() {
        match part {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

/// Adds the readers of each changed fixture and guide page. Returns the changed fixtures that have a reader.
pub fn map(
    root: &Path,
    changed: &[String],
    libs: &mut BTreeSet<String>,
    whole: &mut BTreeSet<String>,
    why: &mut BTreeMap<String, String>,
) -> Result<BTreeSet<String>, String> {
    let mut read = BTreeSet::new();
    if changed.iter().any(|p| {
        p.starts_with("crates/app/src/geometry/import/")
            || p.starts_with("crates/kernel/src/solidcraft/")
            || matches!(
                p.as_str(),
                "crates/kernel/src/solidcore_step.rs" | "crates/kernel/src/solidcore_import.rs"
            )
    }) {
        for (dir, binary) in [
            ("app", "feature_edge_g1_join"),
            ("kernel", "step_agreement"),
            ("kernel", "machining_mesh"),
        ] {
            if suites::entry(root, dir, binary).is_file() {
                let key = format!("{dir}:{binary}");
                whole.insert(key.clone());
                why.insert(key, "STEP/mesh importer changed".into());
            }
        }
    }

    // A fixture selects the readers of its folder; a guide page, the readers of
    // the page itself or of a folder above it.
    let inputs: Vec<_> = changed
        .iter()
        .filter_map(|file| {
            if file.starts_with(PAGES) {
                return Some((file, normalize(&root.join(file))));
            }
            let path = Path::new(file);
            let parent = path.parent()?;
            fixture_component(parent).then(|| (file, normalize(&root.join(parent))))
        })
        .collect();
    if inputs.is_empty() {
        return Ok(read);
    }
    // A plain text path scan is conservative. It does not try to interpret test I/O.
    let quoted = scan::re(r#""([^"\r\n]+)""#)?;
    // A manifest-directory concat suffix starts with `/`, but remains crate-relative.
    let manifest_prefix = scan::re(r#"concat!\s*\(\s*env!\s*\(\s*"CARGO_MANIFEST_DIR"\s*\)\s*,\s*"[/\\]"#)?;
    for dir in ALL_CRATES {
        let crate_root = root.join("crates").join(dir);
        let mut targets: Vec<_> = scan::binaries(root, dir)
            .into_iter()
            .map(|binary| {
                let entry = suites::entry(root, dir, &binary);
                (Some(binary), entry)
            })
            .collect();
        let lib = crate_root.join("src/lib.rs");
        if lib.is_file() {
            targets.push((None, lib));
        }
        for (binary, entry) in targets {
            let mut hit = None;
            for source in suites::sources(&entry)? {
                let text = std::fs::read_to_string(&source.path)
                    .map_err(|e| format!("fixture reader {}: {e}", source.path.display()))?;
                let text = manifest_prefix.replace_all(&text, "\"");
                for literal in quoted.captures_iter(&text) {
                    let value = literal[1].replace('\\', "/");
                    // A formatted suffix can name any child of its static directory prefix.
                    let prefix = value.split('{').next().unwrap_or(&value);
                    let path = Path::new(prefix);
                    // Bare "..", "tests" or an error message must not select every input.
                    // A literal names a fixture folder, a path of the guide, or both.
                    let fixture = fixture_component(path);
                    let page = prefix.contains("site")
                        && prefix.contains("content")
                        && normalize(path).components().collect::<Vec<_>>().windows(2).any(|w| w[0].as_os_str() == "site" && w[1].as_os_str() == "content");
                    if !page && !fixture {
                        continue;
                    }
                    for base in [
                        root,
                        crate_root.as_path(),
                        source.path.parent().unwrap_or(root),
                    ] {
                        let reference = normalize(&base.join(path));
                        for (file, input) in inputs.iter().filter(|(file, _)| if file.starts_with(PAGES) { page } else { fixture }) {
                            if reference.starts_with(input) || input.starts_with(&reference) {
                                hit.get_or_insert_with(|| (*file).clone());
                                // A fixture that only a literal under `site/content` names gets its
                                // reader, but does not count as read: `wide::map_inputs` then still
                                // runs each suite of its crate.
                                if file.starts_with(PAGES) || !page {
                                    read.insert((*file).clone());
                                }
                            }
                        }
                    }
                }
            }
            if let Some(file) = hit {
                let key = if let Some(binary) = binary {
                    let key = format!("{dir}:{binary}");
                    whole.insert(key.clone());
                    key
                } else {
                    libs.insert((*dir).to_string());
                    format!("{dir}:lib")
                };
                why.entry(key)
                    .or_insert_with(|| {
                    let what = if file.starts_with(PAGES) { "guide page" } else { "fixture directory" };
                    format!("{what} read by suite: {file}")
                });
            }
        }
    }
    Ok(read)
}

#[cfg(test)]
#[path = "page_readers_tests.rs"]
mod page_readers_tests;
