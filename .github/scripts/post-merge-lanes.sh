#!/usr/bin/env bash
# post-merge.yml's lane join (#6065): the batch tier runs as N lanes
# (`cargo xtask gate batch --lane k/N`, one runner each). This script joins
# the lane outputs into one gate output in the shape that post-merge-report.sh
# reads: first the progress lines of all lanes, then one "== gate summary"
# header, then the summary rows of all lanes. Each FAIL, STALL and ok row, each
# "FAIL in" line and the step TIMEOUT line names its lane and runner, so the
# red-main issue names the lane and the step.
# Inputs (env): LANE_DIR (the downloaded lane artifacts, one directory each,
# named *-lane-<k>), LANES (N), OUT (the joined output file), VERDICT
# (optional: the `cargo xtask gate-verdict` text, appended at the end).
# Each lane artifact holds gate-output.txt, lane-runner.txt and lane-head.txt.
# Exit 1 when the lanes ran different heads (the run then gated no one commit);
# exit 2 on a bad input. A missing lane is a line here; the verdict counts it red.
# Writes runners=<lane=runner, ...> to GITHUB_OUTPUT when that is set.
# Provenance: our own AGENTS.md "Post-merge hold" and issue #6065; GNU sed docs.
set -uo pipefail
dir="${LANE_DIR:?LANE_DIR is required}"
lanes="${LANES:-}"
out="${OUT:?OUT is required}"
case "$lanes" in
  '' | *[!0-9]* | 0) echo "LANES must be a lane count of 1 or more, not '$lanes'" >&2; exit 2 ;;
esac

progress=$(mktemp)
summary=$(mktemp)
trap 'rm -f "$progress" "$summary"' EXIT
runners=""
first_head=""
first_label=""
rc=0

# Escape a text for the replacement side of a sed s command.
esc() { printf '%s' "$1" | sed -e 's/[\/&|]/\\&/g'; }

for k in $(seq 1 "$lanes"); do
  label="lane $k/$lanes"
  d=""
  for c in "$dir"/*-lane-"$k"; do
    [ -d "$c" ] && d="$c"
  done
  f="$d/gate-output.txt"
  if [ -z "$d" ] || [ ! -f "$f" ]; then
    echo "$label: no gate output (the lane did not run, or did not upload its logs)" >> "$summary"
    continue
  fi
  runner=$(head -n 1 "$d/lane-runner.txt" 2>/dev/null || true)
  runner="${runner:-unknown runner}"
  runners="${runners:+$runners, }$label=$runner"
  head_sha=$(head -n 1 "$d/lane-head.txt" 2>/dev/null || true)
  if [ -n "$head_sha" ]; then
    if [ -z "$first_head" ]; then
      first_head="$head_sha"
      first_label="$label"
    elif [ "$head_sha" != "$first_head" ]; then
      echo "$label ran $head_sha, not $first_head of $first_label: the lanes did not gate one commit" >> "$summary"
      rc=1
    fi
  fi
  tag=$(esc "$label ($runner)")
  {
    echo "== $label on $runner"
    sed '/^== gate summary/,$d' "$f" |
      sed -E -e "s|^( +FAIL in .*)$|\1  [$tag]|" -e "s|(last started step: )|\1$tag: |"
  } >> "$progress"
  # The summary rows "  <ok|FAIL|STALL|SKIP>  <secs>s  <step>  <note>": the lane goes in front of the step.
  sed -n '/^== gate summary/,$p' "$f" | sed '1d' |
    sed -E "s|^( +[A-Za-z]+ +[0-9]+s +)|\1$tag: |" >> "$summary"
done

{
  cat "$progress"
  echo "== gate summary (batch, $lanes lanes)"
  cat "$summary"
  if [ -n "${VERDICT:-}" ] && [ -s "$VERDICT" ]; then
    echo
    cat "$VERDICT"
  fi
} > "$out"

if [ -n "${GITHUB_OUTPUT:-}" ]; then
  echo "runners=${runners:-unknown runner}" >> "$GITHUB_OUTPUT"
fi
exit "$rc"
