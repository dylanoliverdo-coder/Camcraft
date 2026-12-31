//! Refresh the release's offline contributor manifest (#5202).
//! Provenance: GitHub REST API's public repository contributors endpoint and the maintainer's request in #5202.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;
use std::process::Command;

pub(crate) const MANIFEST: &str = "assets/ui/contributors.json";
pub(crate) const EXCLUDE: &str = "assets/contributors-exclude.txt";

pub(super) fn run(root: &Path, args: &[String]) -> Result<i32, String> {
    if !args.is_empty() {
        return Err("usage: cargo xtask contributors".to_owned());
    }
    let output = Command::new("gh")
        .args([
            "api",
            "--paginate",
            "repos/NeoTech/Camcraft/contributors?per_page=100",
            "--jq",
            ".[] | [.login, .type] | @tsv",
        ])
        .current_dir(root)
        .output()
        .map_err(|e| format!("could not run gh to list CamCraft contributors: {e}"))?;
    if !output.status.success() {
        return Err(format!(
            "could not list CamCraft contributors: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    let contributors =
        std::str::from_utf8(&output.stdout).map_err(|e| format!("invalid gh contributor output: {e}"))?;
    update(root, contributors)?;
    println!("Updated {MANIFEST}");
    Ok(0)
}

pub(crate) fn update(root: &Path, contributors: &str) -> Result<(), String> {
    let excluded = fs::read_to_string(root.join(EXCLUDE)).map_err(|e| format!("read {EXCLUDE}: {e}"))?;
    let excluded: BTreeSet<String> = excluded
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .map(str::to_ascii_lowercase)
        .collect();

    // The key sorts case-insensitively and also deduplicates account names across pages.
    let mut logins = BTreeMap::<String, &str>::new();
    for (i, line) in contributors.lines().enumerate() {
        let (login, account_type) = line
            .split_once('\t')
            .ok_or_else(|| format!("missing account type on gh contributor row {}", i + 1))?;
        let key = login.to_ascii_lowercase();
        if account_type != "User" || key.ends_with("[bot]") {
            continue;
        }
        if login.is_empty() || !login.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-') {
            return Err(format!("invalid GitHub login on gh contributor row {}", i + 1));
        }
        if key == "neotech" || excluded.contains(&key) {
            continue;
        }
        logins
            .entry(key)
            .and_modify(|kept| *kept = (*kept).min(login))
            .or_insert(login);
    }

    // The validated alphabet needs no JSON string escaping.
    let entries = logins
        .values()
        .map(|login| format!("  \"{login}\""))
        .collect::<Vec<_>>()
        .join(",\n");
    let manifest = if entries.is_empty() {
        "[]\n".to_owned()
    } else {
        format!("[\n{entries}\n]\n")
    };
    let path = root.join(MANIFEST);
    let temporary = path.with_extension(format!("{}.tmp", std::process::id()));
    let result = fs::write(&temporary, manifest).and_then(|()| fs::rename(&temporary, path));
    if result.is_err() {
        let _ = fs::remove_file(temporary);
    }
    result.map_err(|e| format!("write {MANIFEST}: {e}"))
}
