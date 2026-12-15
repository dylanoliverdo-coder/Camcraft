#!/usr/bin/env bash
# Test of cut-branch-check.sh (#5684): builds a throwaway repo with a main
# that moves after the split, and release branches that pass or are refused.
# Usage: bash .github/scripts/test-cut-branch-check.sh   (SCRIPT overrides the script)
# Provenance: our own AGENTS.md "Split point".
set -uo pipefail
here=$(cd "$(dirname "$0")" && pwd)
script="${SCRIPT:-$here/cut-branch-check.sh}"
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT

repo="$tmp/repo"
git init -q -b main "$repo"
cd "$repo" || exit 1
git config user.email t@example.invalid
git config user.name t
git config commit.gpgsign false

# commit <subject> <file>...
commit() {
  local subject=$1 f
  shift
  for f in "$@"; do
    mkdir -p "$(dirname "$f")"
    echo "$subject" >>"$f"
  done
  git add -A && git commit -qm "$subject"
}

commit base Cargo.toml crates/a.rs
split=$(git rev-parse HEAD)
# main moves on: a fix through a merge commit, and unrelated work.
git switch -qc fix
commit "fix on main" crates/fix.rs docs/decisions/7-fix.md
git switch -q main
git merge -q --no-ff fix -m "merge the fix"
fix=$(git rev-parse HEAD)
commit "later work" crates/later.rs docs/decisions/8-later.md

fail=0
# expect <name> <pass|refuse> <tip> <text in the output>
expect() {
  local name=$1 want=$2 tip=$3 text=$4 out rc got
  out=$(bash "$script" "$tip" main 2>&1)
  rc=$?
  if [ "$rc" -eq 0 ]; then got=pass; else got=refuse; fi
  if [ "$got" = "$want" ] && grep -qF -- "$text" <<<"$out"; then
    printf 'ok   %-22s -> %s\n' "$name" "$got"
  else
    printf 'FAIL %-22s -> %s (%s), want %s with "%s"\n' "$name" "$got" "$out" "$want" "$text"
    fail=1
  fi
}

# release <branch>: a new release branch at the split point with one release commit.
release() {
  git switch -qc "$1" "$split"
  commit "chore(release): 9.9.0" Cargo.toml Cargo.lock RELEASE_NOTES.md CHANGELOG.md RECOMMENDED.md \
    assets/ui/contributors.json crates/ui/tests/snapshots/a.png docs/decisions/1-old.md
}

release good
expect release-commits-only pass HEAD "$split"
git cherry-pick -x -m 1 "$fix" >/dev/null
expect copied-fix pass HEAD "$split"

release direct
commit "fix: only on the release branch" crates/direct.rs
expect fix-not-on-main refuse HEAD "is no copy of a commit of main"

release unmarked
git cherry-pick -m 1 "$fix" >/dev/null
expect copy-without-x refuse HEAD "is no copy of a commit of main"

git switch -qc side "$split"
commit "side work" crates/side.rs
side=$(git rev-parse HEAD)
release foreign
git cherry-pick -x "$side" >/dev/null
expect copy-of-unmerged refuse HEAD "a cut fix merges to main first"

release merged
git merge -q --no-ff main -m "merge main into the release branch" -X ours
expect main-merged-in refuse HEAD "merge commit on the release branch"

expect no-release-commit refuse "$split" "already has the tip"
expect unknown-tip refuse nothing "is not a commit"
exit "$fail"
