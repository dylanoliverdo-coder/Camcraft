#!/usr/bin/env bash
# Test of cut-review-check.sh (#5727): a fake gh answers the three API reads
# from files, one directory per case, and each case checks accept (exit 0) or
# refuse (exit 1, with the expected words in the refusal).
# The fake returns the rows that the script's --jq filters produce; the
# filters themselves run only against the real gh.
# Usage: bash .github/scripts/test-cut-review-check.sh   (SCRIPT overrides the script)
# Provenance: our own docs/process/review.md "Only collaborators' reviews count".
set -uo pipefail
here=$(cd "$(dirname "$0")" && pwd)
script="${SCRIPT:-$here/cut-review-check.sh}"
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT

tip=1111111111111111111111111111111111111111
old=2222222222222222222222222222222222222222

# The fake gh: `api [--paginate] <path> --jq <filter>`. FAKE names the case
# directory. A missing file is an API error (exit 1).
cat >"$tmp/gh" <<'EOF'
#!/usr/bin/env bash
[ "$1" = api ] || exit 2
shift
[ "$1" != --paginate ] || shift
case "$1" in
  repos/o/r/pulls/7/reviews\?*) f=reviews ;;
  repos/o/r/issues/7/comments\?*) f=comments ;;
  repos/o/r/collaborators/*/permission) f=${1#repos/o/r/collaborators/} && f="perm-${f%/permission}" ;;
  *) exit 2 ;;
esac
cat "$FAKE/$f" 2>/dev/null || { echo "HTTP 404" >&2; exit 1; }
EOF
chmod +x "$tmp/gh"

clean_body() { # <sha>
  printf '<!-- pr-reviewer: %s -->\nReady to merge\nFindings: 0 BLOCKER, 1 SHOULD-FIX, 2 NIT (inline)\nlocally\n\nAgent: reviewer-1 · alice\n' "$1"
}
blocker_body() { # <sha>
  printf '<!-- pr-reviewer: %s -->\nNeeds a second look\nFindings: 1 BLOCKER, 0 SHOULD-FIX, 0 NIT (inline)\nBLOCKER: a.rs:1 - wrong\n\nAgent: reviewer-2 · alice\n' "$1"
}

n=0
new_case() { # <name>: an empty PR with the collaborator alice and the reader mallory
  n=$((n + 1))
  name=$1
  FAKE="$tmp/case-$n"
  mkdir -p "$FAKE"
  : >"$FAKE/reviews"
  : >"$FAKE/comments"
  echo write >"$FAKE/perm-alice"
  echo admin >"$FAKE/perm-owner"
  echo read >"$FAKE/perm-mallory"
}
# add <reviews|comments> <time> <login> <id> <state>: the body comes on stdin
add() {
  local kind=review
  [ "$1" = reviews ] || kind=comment
  printf '%s\t%s\t%s\t%s\t%s\t%s\n' "$2" "$3" "$4" "$kind" "$5" "$(base64 | tr -d '\n')" >>"$FAKE/$1"
}

fail=0
# expect <accept|refuse> [words that the output must have]
expect() {
  local want=$1 words=${2:-} out rc got
  out=$(FAKE="$FAKE" GH="$tmp/gh" bash "$script" o/r 7 "$tip" 2>&1)
  rc=$?
  if [ "$rc" -eq 0 ]; then got=accept; else got=refuse; fi
  if [ "$got" = "$want" ] && [ "$rc" -le 1 ] && grep -qF -- "$words" <<<"$out" &&
    { [ "$got" = accept ] || grep -qF "::error::" <<<"$out"; }; then
    printf 'ok   %-34s -> %s\n' "$name" "$got"
  else
    printf 'FAIL %-34s -> %s (exit %s), want %s with "%s"\n     %s\n' "$name" "$got" "$rc" "$want" "$words" "$out"
    fail=1
  fi
}

new_case clean-review-of-the-tip
clean_body "$tip" | add reviews 2026-12-01T10:00:00Z alice 501 COMMENTED
expect accept "review 501 by alice"

new_case clean-review-crlf
clean_body "$tip" | sed 's/$/\r/' | add reviews 2026-12-01T10:00:00Z alice 502 COMMENTED
expect accept "review 502 by alice"

new_case marker-of-an-older-sha
clean_body "$old" | add reviews 2026-12-01T10:00:00Z alice 503 COMMENTED
expect refuse "no counted review of the gated tip $tip"

new_case marker-of-a-short-sha
clean_body "${tip:0:12}" | add reviews 2026-12-01T10:00:00Z alice 504 COMMENTED
expect refuse "no counted review"

new_case marker-not-on-the-first-line
{ echo "A note first."; clean_body "$tip"; } | add reviews 2026-12-01T10:00:00Z alice 505 COMMENTED
expect refuse "no counted review"

new_case non-collaborator
clean_body "$tip" | add reviews 2026-12-01T10:00:00Z mallory 506 COMMENTED
expect refuse "review 506 by mallory (permission 'read')"

new_case non-collaborator-after-clean
clean_body "$tip" | add reviews 2026-12-01T10:00:00Z alice 507 COMMENTED
blocker_body "$tip" | add comments 2026-12-02T10:00:00Z mallory 508 -
expect accept "review 507 by alice"

new_case newest-has-a-blocker
clean_body "$tip" | add reviews 2026-12-01T10:00:00Z alice 509 COMMENTED
blocker_body "$tip" | add reviews 2026-12-02T10:00:00Z owner 510 COMMENTED
expect refuse "open change request on the gated tip $tip (review 510 by owner)"

new_case newest-blocker-is-a-comment
clean_body "$tip" | add reviews 2026-12-01T10:00:00Z alice 511 COMMENTED
blocker_body "$tip" | add comments 2026-12-02T10:00:00Z owner 512 -
expect refuse "comment 512 by owner"

new_case clean-after-a-blocker
blocker_body "$tip" | add reviews 2026-12-01T10:00:00Z owner 513 COMMENTED
clean_body "$tip" | add reviews 2026-12-02T10:00:00Z alice 514 COMMENTED
expect refuse "open change request on the gated tip $tip (review 513 by owner)"

# A withdrawal is prose that the check cannot read: a later clean record of
# the same account on the same tip does not end the request either.
new_case clean-of-same-account-after-blocker
blocker_body "$tip" | add comments 2026-12-01T10:00:00Z alice 530 -
clean_body "$tip" | add reviews 2026-12-02T10:00:00Z alice 531 COMMENTED
expect refuse "comment 530 by alice"

new_case blocker-between-two-clean-records
clean_body "$tip" | add reviews 2026-12-01T10:00:00Z alice 532 COMMENTED
blocker_body "$tip" | add reviews 2026-12-02T10:00:00Z owner 533 COMMENTED
clean_body "$tip" | add comments 2026-12-03T10:00:00Z alice 534 -
expect refuse "review 533 by owner"

new_case non-collaborator-blocker-before-clean
blocker_body "$tip" | add comments 2026-12-01T10:00:00Z mallory 535 -
clean_body "$tip" | add reviews 2026-12-02T10:00:00Z alice 536 COMMENTED
expect accept "review 536 by alice"

new_case older-needs-changes-before-clean
clean_body "$tip" | sed 's/^Ready to merge$/Needs changes before merge/' | add reviews 2026-12-01T10:00:00Z owner 537 COMMENTED
clean_body "$tip" | add reviews 2026-12-02T10:00:00Z alice 538 COMMENTED
expect refuse "review 537 by owner"

new_case older-changes-requested-before-clean
clean_body "$tip" | add reviews 2026-12-01T10:00:00Z owner 539 CHANGES_REQUESTED
clean_body "$tip" | add reviews 2026-12-02T10:00:00Z alice 540 COMMENTED
expect refuse "review 539 by owner"

new_case blocker-of-an-older-sha-is-ignored
clean_body "$tip" | add reviews 2026-12-01T10:00:00Z alice 515 COMMENTED
blocker_body "$old" | add reviews 2026-12-02T10:00:00Z owner 516 COMMENTED
expect accept "review 515 by alice"

new_case needs-changes-verdict
clean_body "$tip" | sed 's/^Ready to merge$/Needs changes before merge/' | add reviews 2026-12-01T10:00:00Z alice 517 COMMENTED
expect refuse "open change request on the gated tip $tip (review 517 by alice)"

new_case changes-requested-state
clean_body "$tip" | add reviews 2026-12-01T10:00:00Z alice 518 CHANGES_REQUESTED
expect refuse "open change request on the gated tip $tip (review 518 by alice)"

new_case not-built
clean_body "$tip" | sed 's/^Ready to merge$/Not built - needs a maintainer look/' | add reviews 2026-12-01T10:00:00Z alice 519 COMMENTED
expect refuse "Not built"

new_case no-review
expect refuse "no counted review of the gated tip $tip"

new_case marker-in-an-issue-comment
clean_body "$tip" | add comments 2026-12-01T10:00:00Z alice 520 -
expect accept "comment 520 by alice"

new_case missing-agent-line
clean_body "$tip" | grep -v '^Agent:' | add reviews 2026-12-01T10:00:00Z alice 521 COMMENTED
expect refuse "no 'Agent:' line"

new_case missing-findings-line
clean_body "$tip" | grep -v '^Findings:' | add reviews 2026-12-01T10:00:00Z alice 522 COMMENTED
expect refuse "no 'Findings:' line"

new_case findings-line-without-a-count
clean_body "$tip" | sed 's/^Findings: 0 BLOCKER/Findings: no BLOCKER/' | add reviews 2026-12-01T10:00:00Z alice 523 COMMENTED
expect refuse "is not clean"

new_case reviews-api-fails
clean_body "$tip" | add comments 2026-12-01T10:00:00Z alice 524 -
rm "$FAKE/reviews"
expect refuse "cannot read the reviews"

new_case comments-api-fails
clean_body "$tip" | add reviews 2026-12-01T10:00:00Z alice 525 COMMENTED
rm "$FAKE/comments"
expect refuse "cannot read the comments"

new_case permission-api-fails
clean_body "$tip" | add reviews 2026-12-01T10:00:00Z alice 526 COMMENTED
rm "$FAKE/perm-alice"
expect refuse "cannot read the permission of alice"

new_case deleted-account
clean_body "$tip" | add reviews 2026-12-01T10:00:00Z - 527 COMMENTED
expect refuse "no user account"

# A tip that is no full sha is refused before any read.
new_case short-tip-argument
out=$(FAKE="$FAKE" GH="$tmp/gh" bash "$script" o/r 7 "${tip:0:12}" 2>&1)
if [ $? -eq 1 ] && grep -qF "is not a full commit sha" <<<"$out"; then
  printf 'ok   %-34s -> refuse\n' "$name"
else
  printf 'FAIL %-34s -> %s\n' "$name" "$out"
  fail=1
fi
exit "$fail"
