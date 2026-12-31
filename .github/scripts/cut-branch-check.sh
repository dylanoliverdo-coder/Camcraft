#!/usr/bin/env bash
# cut.yml's release branch rule (#5684): a release branch is a split point of
# main plus release commits and copies of cut fixes that main already has.
# Usage: cut-branch-check.sh <tip> [main ref, default origin/main]
# Prints the split point (the merge base of the tip and main) and exits 0, or
# names the refusal on stderr and exits 1. It refuses:
#   - a tip that main already has (nothing to cut, or merged back too early);
#   - a merge commit after the split point (main is never merged in);
#   - a commit after the split point that is neither a release commit (only
#     the release files below) nor a `git cherry-pick -x` of a commit that
#     main has ("main first, then copy").
# It needs the full history of the tip and of main.
# Provenance: our own AGENTS.md "Split point"; git's public documentation
# (merge-base, cherry-pick -x).
set -uo pipefail

die() {
  echo "::error::$*" >&2
  exit 1
}

[ $# -ge 1 ] || die "usage: cut-branch-check.sh <tip> [main ref]"
main_ref="${2:-origin/main}"
tip=$(git rev-parse -q --verify "$1^{commit}") || die "'$1' is not a commit"
git rev-parse -q --verify "$main_ref^{commit}" >/dev/null || die "'$main_ref' is not a commit"
split=$(git merge-base "$tip" "$main_ref") || die "$tip has no common commit with $main_ref"
[ "$split" != "$tip" ] || die "$main_ref already has the tip $tip: the branch has no release commit, or it went back to main before the tag"
merges=$(git rev-list --merges "$split..$tip") || die "cannot list the commits $split..$tip"
[ -z "$merges" ] || die "merge commit on the release branch after the split point: $(head -n 1 <<<"$merges") (copy a fix with git cherry-pick -x, never merge)"

# The files that the release steps themselves write.
release_file() {
  case "$1" in
    Cargo.toml | Cargo.lock | RELEASE_NOTES.md | CHANGELOG.md | RECOMMENDED.md | TESTING.md) return 0 ;;
    docs/decisions/* | assets/ui/contributors.json | crates/ui/tests/snapshots/*.png) return 0 ;;
    *) return 1 ;;
  esac
}

commits=$(git rev-list --reverse "$split..$tip") || die "cannot list the commits $split..$tip"
for c in $commits; do
  body=$(git log -1 --format=%B "$c") || die "cannot read commit $c"
  # The last line that cherry-pick -x wrote names the commit this one copies.
  source=$(sed -n 's/^(cherry picked from commit \([0-9a-f]\{40\}\))$/\1/p' <<<"$body" | tail -n 1)
  if [ -n "$source" ]; then
    git merge-base --is-ancestor "$source" "$main_ref" 2>/dev/null ||
      die "commit $c copies $source, which $main_ref does not have: a cut fix merges to main first"
    continue
  fi
  paths=$(git diff-tree --no-commit-id --name-only -r --no-renames "$c") || die "cannot read the paths of $c"
  while IFS= read -r p; do
    [ -z "$p" ] || release_file "$p" ||
      die "commit $c changes $p and is no copy of a commit of $main_ref: merge the fix to main, then git cherry-pick -x"
  done <<<"$paths"
done
echo "$split"
