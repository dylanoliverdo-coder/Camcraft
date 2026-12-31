#!/usr/bin/env bash
# post-merge.yml's skip rule: exit 0 and print the reason when the post-merge
# batch gate has nothing to test, exit 1 (silent) when it should run. A cut is
# no reason to skip (#5684): the script asks GitHub nothing.
# Provenance: our own AGENTS.md "The post-merge gate"; git's public docs.
# Docs-only rule (#4054): on a push, a commit whose diff against its first
# parent touches only docs or process paths changes no code, so there is
# nothing to test. The skipped run is not a green run for the commits before it
# (#6117, post-merge-hold.sh). Site files are gate inputs because
# `site_step::INPUTS` covers `site/`. EVENT_NAME=push turns the rule on; a
# workflow_dispatch (any other value, or none) always runs. A commit with no
# readable parent (a shallow clone of one commit) runs.
set -uo pipefail

# Exit 0 when every changed file is a docs or process path. Code, Cargo.*,
# xtask/, assets/, .github/, build.rs and scripts/ are never docs. A *.md file
# inside crates/ is code too: cli_skill.md is compiled in with include_str!.
# Docs consumed by tests are gate inputs too, even when no Rust file changes.
docs_only() {
  local files f
  files=$(git diff --name-only --no-renames HEAD^ HEAD 2>/dev/null) || return 1
  [ -n "$files" ] || return 1
  while IFS= read -r f; do
    case "$f" in
      crates/* | xtask/* | assets/* | .github/* | scripts/* | Cargo.* | build.rs | */build.rs) return 1 ;;
      README.md | GEMINI.md | .agents/* | .claude/skills/camcraft-mcp/* | docs/agents/* | docs/tester-kits/* | site/* | examples/*) return 1 ;;
      docs/* | .claude/* | *.md) ;;
      *) return 1 ;;
    esac
  done <<<"$files"
  return 0
}

if [ "${EVENT_NAME:-}" = push ] && docs_only; then
  echo "no code changed - this run tests nothing; read the earlier run for the code"
  exit 0
fi

exit 1
