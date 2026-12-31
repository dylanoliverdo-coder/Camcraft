#!/usr/bin/env bash
# The "Which runs hold" check of the Post-merge hold (docs/process/merge.md),
# read only. It walks the post-merge push runs of main from the newest one and
# stops at the first green run: conclusion success AND job `verdict` success.
# A docs-only push skips the gate and ends `success` with `verdict` skipped
# (#4054, #6117): it tested nothing, so the walk passes over it.
# Exit 0: no run holds. Exit 1: a run holds. Exit 2: a read failed, or the
# list has no green run. Only exit 0 permits a merge, and only for this check:
# the free runner and the listed head are separate checks of the rule.
# Env: REPO (default NeoTech/Camcraft), LIMIT (default 50), GH (gh override,
# tests use a fake).
# Provenance: our own docs/process/merge.md; GitHub's public gh CLI docs.
set -uo pipefail
gh_bin="${GH:-gh}"
repo="${REPO:-NeoTech/Camcraft}"
limit="${LIMIT:-50}"

if ! runs=$("$gh_bin" run list -R "$repo" --workflow post-merge.yml --branch main --event push \
  --limit "$limit" --json databaseId,headSha,status,conclusion \
  --jq '.[] | [(.databaseId | tostring), .headSha, .status, .conclusion] | join("|")'); then
  echo "cannot read the post-merge runs: no merge" >&2
  exit 2
fi

held=0
while IFS='|' read -r id sha status conclusion; do
  [ -n "$id" ] || continue
  # A run that is not finished does not hold.
  [ "$status" = completed ] || continue
  if [ "$conclusion" != success ]; then
    echo "holds: run $id at ${sha:0:10}: $conclusion"
    held=1
    continue
  fi
  if ! verdict=$("$gh_bin" run view "$id" -R "$repo" --json jobs \
    --jq '[.jobs[] | select(.name == "verdict") | .conclusion] | first // ""' </dev/null); then
    echo "cannot read the jobs of run $id: no merge" >&2
    exit 2
  fi
  if [ "$verdict" = success ]; then
    echo "green: run $id at ${sha:0:10}"
    exit "$held"
  fi
  echo "passed over: run $id at ${sha:0:10}: success, but verdict is ${verdict:-missing} (it tested nothing)"
done <<<"$runs"

echo "no green run in the last $limit runs: read again with a higher LIMIT, else no merge" >&2
exit 2
