+++
title = "Releases"
description = "Versions, issues, pull requests and the release cut."
weight = 4
+++

## Versions

Versions follow semantic versioning, derived from the commits of the cut
range (Conventional Commits: `feat:`, `fix:`, `docs:` and so on). The range
runs from the previous tag to the split point, plus the fixes copied into the
cut:

| Commits of the cut range | Release |
|---|---|
| a breaking change (`feat!:`, `fix!:` or a `BREAKING CHANGE:` footer) | major (minor while the major is 0) |
| any `feat` | minor |
| only `fix`, `perf` or `refactor` | no release of its own; ships in the next minor |
| only `docs`, `test`, `ci`, `build` or `chore` | no release |

Only minor and major releases are cut, as `vX.Y.0` tags.

## From issue to main

Work is tracked as GitHub issues, picked by priority from `P1` to `P9`,
lower first (`P1` unsafe or wrong output, a crash or data loss; `P2` a
broken `main` or a regression with no workaround; `P3` wrong behaviour with
a workaround; `P4` to `P9` planned work, enhancements, polish and later
ideas), and weighted by effort (`effort:low` to `effort:max`).

1. **Claim** the issue with a comment before writing code.
2. **Branch** from the latest `main` (`issue/<N>-<short-name>`).
3. **Fix** it with a test that pins the change, and record any decision
   taken in `docs/decisions/<N>-<slug>.md`.
4. **Gate** it with `cargo xtask gate quick`.
5. **Open a draft pull request** that says what changed, how it was
   tested, what was not exercised, a `Changelog:` line, and ends
   `Fixes #N` (or `Refs #N` for partial work).
6. The PR is flagged ready once its gates hold, then **reviewed** by a
   reviewer that did not write it. `main` is protected: every change
   reaches it through a pull request, with merge commits only.

A `fix`, `perf`, `refactor` or `feat` PR merges once its review is clean,
a breaking one too. Some changes also wait for the maintainer, such as one
that loosens a rule of the agents, and some pull requests from outside.

## The release cut

A cut goes split, gate, tag, merge back. `main` keeps merging while it runs.

1. **Cut list.** The maintainer decides which open issues and pull requests
   the cut includes. Each listed pull request that the cut waits for,
   breaking ones included, merges into `main` first.
2. **Split point.** The branch `release/vX.Y.0` starts at one commit of
   `main`. It gets the release commits and the copies of cut fixes. The
   release commits: `cargo xtask decisions
   --version X.Y.0` gathers the decision files into `RECOMMENDED.md`; the
   release notes, `CHANGELOG.md` rows, contributor manifest and snapshot
   goldens are written; then `cargo xtask release --version X.Y.0 --no-tag
   --skip-gate` commits the version bump. A fix that the cut needs merges
   into `main` first and is copied with `git cherry-pick -x`.
3. **Release gate.** The `cut.yml` workflow, stage `gate`, runs the release
   gate tier on the release branch on a self-hosted runner.
4. **Release PR** `chore(release): X.Y.0`, from the release branch into
   `main`. It is reviewed before the tag and held until the tag exists.
5. **Tag.** `cut.yml`, stage `tag`, tags the gated tip of the release branch
   `vX.Y.0` and the split point `split/vX.Y.0`, and starts `release.yml`.
   That workflow builds the release packages, publishes the GitHub release
   with its assets, and builds and publishes this site from the same tagged
   tree.
6. **Merge back.** After the tag, the release pull request merges into
   `main` with a merge commit.

Each release overwrites the site, so it always documents the latest
release; older versions stay on the
[releases page](https://github.com/NeoTech/Camcraft/releases).
