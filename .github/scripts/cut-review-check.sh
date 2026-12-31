#!/usr/bin/env bash
# cut.yml's review rule of the tag stage (#5727): the release PR has a counted
# clean review of exactly the gated tip. A tag is never moved, so the stage
# refuses before the tag, not after it.
# Usage: cut-review-check.sh <owner/repo> <pr number> <tip, full 40-hex sha>
# Prints the counted review (kind, id, login) and exits 0, or names the refusal
# on stderr and exits 1. It reads the reviews and the plain comments of the PR
# and reads each one that
#   - has `<!-- pr-reviewer: <tip> -->` as its first line, and
#   - a collaborator posted (permission admin, maintain or write).
# It refuses when there is none, and when any of them is a change request:
# GitHub state CHANGES_REQUESTED, "Needs changes before merge", or a
# `Findings:` line with a BLOCKER count above 0. A clean record of the same
# tip never hides an earlier change request (review.md "An open change
# request wins"): the request ends only with a clean counted review of a new
# head, or with a withdrawal in prose, which this script cannot read; then
# the tag stays refused and waits for the maintainer. It also refuses when
# the newest of them says "Not built", has no `Findings:` line, has a
# `Findings:` line with a BLOCKER count other than 0, or has no `Agent:`
# line. A marker of an account without write access is a pre-check: it is
# skipped, and it does not count and does not block.
# It does not read the evidence rows of the review level, the agent behind
# the `Agent:` line, or an edit of the record: the merger checks those.
# GH overrides the gh binary (the test uses a fake). Each gh error refuses.
# Provenance: our own docs/process/review.md "Only collaborators' reviews
# count" and .claude/agents/PR-reviewer.md (verdict and `Findings:` lines);
# GitHub's public REST documentation (pull request reviews, issue comments,
# collaborator permission).
set -euo pipefail

die() {
  echo "::error::$*" >&2
  exit 1
}

[ $# -eq 3 ] || die "usage: cut-review-check.sh <owner/repo> <pr number> <tip>"
repo=$1
pr=$2
tip=$3
gh="${GH:-gh}"
[[ "$repo" =~ ^[A-Za-z0-9._-]+/[A-Za-z0-9._-]+$ ]] || die "'$repo' is not owner/repo"
[[ "$pr" =~ ^[0-9]+$ ]] || die "'$pr' is not a PR number"
[[ "$tip" =~ ^[0-9a-f]{40}$ ]] || die "'$tip' is not a full commit sha"
marker="<!-- pr-reviewer: $tip -->"

# One line for each record that starts with a reviewer marker:
# time, login, id, kind, state, body (base64). No field is empty, because a
# tab is whitespace to `read`. The exact marker is compared below, in bash.
row='[(.user.login // "-"), (.id | tostring)]'
pick='select((.body // "") | startswith("<!-- pr-reviewer:"))'
reviews=$("$gh" api --paginate "repos/$repo/pulls/$pr/reviews?per_page=100" --jq \
  ".[] | select(.submitted_at != null and .state != \"PENDING\") | $pick | [.submitted_at] + $row + [\"review\", (.state // \"-\"), (.body | @base64)] | @tsv") ||
  die "cannot read the reviews of PR #$pr of $repo"
comments=$("$gh" api --paginate "repos/$repo/issues/$pr/comments?per_page=100" --jq \
  ".[] | select(.created_at != null) | $pick | [.created_at] + $row + [\"comment\", \"-\", (.body | @base64)] | @tsv") ||
  die "cannot read the comments of PR #$pr of $repo"
rows=$(printf '%s\n%s\n' "$reviews" "$comments" | LC_ALL=C sort -r) ||
  die "cannot sort the records of PR #$pr"

# is_change_request <state> <body>: the record names one or more blockers.
is_change_request() {
  [ "$1" != "CHANGES_REQUESTED" ] || return 0
  ! grep -qF "Needs changes before merge" <<<"$2" || return 0
  grep -qE '^Findings:[[:space:]]+0*[1-9][0-9]*[[:space:]]+BLOCKER' <<<"$2"
}

found=""
skipped=""
# The rows are newest first: the first counted record is the newest one.
# Each counted record is read, so that no clean record hides a change request.
while IFS=$'\t' read -r when login id kind state b64; do
  [ -n "$when" ] || continue
  [ -n "${b64:-}" ] || die "cannot read a record of PR #$pr (time '$when')"
  body=$(printf '%s' "$b64" | base64 -d | tr -d '\r') || die "cannot decode $kind $id of PR #$pr"
  [ "${body%%$'\n'*}" = "$marker" ] || continue
  # A deleted account ("-") or a bot is no collaborator; the login goes into
  # a URL below, so nothing but a plain login gets there.
  if ! [[ "$login" =~ ^[A-Za-z0-9][A-Za-z0-9-]*$ ]]; then
    skipped="$skipped $kind $id by '$login' (no user account)"
    continue
  fi
  perm=$("$gh" api "repos/$repo/collaborators/$login/permission" --jq .permission) ||
    die "cannot read the permission of $login on $repo"
  case "$perm" in
    admin | maintain | write)
      if is_change_request "$state" "$body"; then
        die "PR #$pr has an open change request on the gated tip $tip ($kind $id by $login): a clean record of the same tip does not end it (review.md 'An open change request wins'); it ends with a clean counted review of a new head, or with a withdrawal that this check cannot read, so the tag waits for the maintainer"
      fi
      if [ -z "$found" ]; then
        found=1
        n_kind=$kind
        n_id=$id
        n_login=$login
        n_state=$state
        n_body=$body
      fi
      ;;
    *) skipped="$skipped $kind $id by $login (permission '$perm')" ;;
  esac
done <<<"$rows"

if [ -z "$found" ]; then
  die "PR #$pr has no counted review of the gated tip $tip: no review or comment of a collaborator starts with '$marker'${skipped:+ (not counted:$skipped)}"
fi

kind=$n_kind
id=$n_id
login=$n_login
state=$n_state
body=$n_body
what="the newest counted review of $tip on PR #$pr ($kind $id by $login)"
[ "$state" != "CHANGES_REQUESTED" ] || die "$what requests changes"
if grep -qF "Needs changes before merge" <<<"$body"; then
  die "$what says 'Needs changes before merge'"
fi
if grep -qF "Not built" <<<"$body"; then
  die "$what says 'Not built': that is never a clean counted review"
fi
findings=$(grep -E '^Findings:' <<<"$body" || true)
[ -n "$findings" ] || die "$what has no 'Findings:' line"
while IFS= read -r line; do
  [[ "$line" =~ ^Findings:[[:space:]]+0[[:space:]]+BLOCKER ]] ||
    die "$what is not clean: '$line'"
done <<<"$findings"
if ! grep -qE '^Agent:[[:space:]]+[^[:space:]]' <<<"$body"; then
  die "$what has no 'Agent:' line"
fi
echo "counted clean review of $tip: $kind $id by $login"
