# Pull requests - a layer of AGENTS.md

This file is a layer of `AGENTS.md` (**Process layers**). Its rules moved
here from `AGENTS.md` without a change of words. Where the text says "this
file", it means `AGENTS.md` and all its layers in `docs/process/`. If a
skill and this layer disagree, this layer is correct.

## Pull Request Law

### Open and update

- **Done on a branch = pushed + PR, never merged to main.** The fixing
  commit ends its body with `Fixes #N` (`Refs #N` for partial work, which
  does not close). When the gate is green:
  1. `git push -u origin issue/N-<slug>`.
  2. `gh pr create --draft --base main --head issue/N-<slug> --title
     "<conventional subject>" --body-file <file>`. The body says what
     changed, the readings, the pinning tests, what was not exercised, a
     `Changelog:` line (the row text, or `none`), the `Agent:` line of the
     author agent, and ends with `Fixes #N`. The body of a UI PR has
     before and after screenshots, unless the maintainer waives them for
     that PR.
  3. Replace `claimed` with `in-review` on the issue. Comment `fix on
     issue/N-<slug> · PR #M · pinned by <test name(s)> · merges when
     reviewed`.

  A review finding is fixed on the same branch with a plain push. The fixer
  adds `claimed` and a claim comment during the work, then sets `in-review`
  again. An issue never has `in-review` without an open PR: a PR closed
  unmerged changes `in-review` to `blocked` (held) or to nothing (dropped),
  with an issue comment. A sub-PR of a side branch uses `--base
  side/<name>` and `Refs #N`, and its issue keeps `in-review` after the
  merge (**Side branch**).
- **Every PR opens as a draft.** It stays a draft while work, gates and
  review fixes go onto it.
  - Flag it ready (`gh pr ready <M>`) when the maintainer says so, or when a
    quick pass is good. The quick pass reads the PR and does not build. It
    confirms: the PR merges cleanly with `main`; the author's quick gate is
    green on the final head, with the pinning tests named; the body is
    complete; the PR obeys this file. A heavy lane result is not a
    condition, except the one targeted heavy step of a `P1` PR under the
    safety floor ("Heavy lanes at review").
  - The full independent review comes after that, on the ready PR ("Review
    law").
  - **A review finding does not make a PR a draft again** (#3727). A ready
    PR keeps its ready flag while the author fixes a `needs-rework`
    finding. The author pushes the fix to the same PR and runs the gate
    again. A PR comment says which finding each commit closes and that the
    new head waits for a fresh review. The fix is class NEW CODE: the
    earlier review and the `clean-head` label do not count for the new
    head, and the reviewer removes `clean-head` and `merge-ready` if they
    are still on the PR.
  - A merge-time refresh keeps the ready flag. Class SAME is not new work.
    A refresh with hand edits (MECHANICAL or DELTA) is new work, and it gets
    what its class needs (**A clean merge of main keeps its review**).
  - A PR that is a draft only because of a `conflicts` verdict is flagged
    ready by the merger after its refresh, before the merger reads the
    merge loop conditions, with one PR comment that names the class and the
    review that it relies on. Nothing is pushed after that flag.
  - A PR with an orange `conflicts` verdict is a draft.
  - A train PR opens ready (**Train build**). It holds only reviewed heads,
    and it gets the **Train check**, not a review of its riders.

### Labels

- **Review labels**, one colour for each state and one owner for each label.
  Only a collaborator can set a label.

  | Label | Means | Set by | Removed by |
  |---|---|---|---|
  | `clean-head` (green) | a counted clean review is on this head, and the PR is mergeable | the reviewer, in the step that posts the review; an agent that finds class SAME or MECHANICAL after a removal for a moved head, with one comment that names the class and the review | the account that set it; a reviewer who posts blockers on that head (**An open change request wins**); an agent that reads an open change request of a collaborator on that head; an agent that finds class DELTA or NEW CODE after the reviewed head |
  | `merge-ready` (green) | the PR meets each merge loop condition now (**Merge ready means all conditions**) | the merger of the base branch, after it read each condition at GitHub. Never a reviewer | the merger, when a condition fails; an agent that removes `clean-head` from the PR, in the same step |
  | `needs-rework` (red) | blockers | the reviewer who posts them | that reviewer, when it withdraws them; an agent of that reviewer's account that is independent of the PR, with the reason and the `Agent:` line; the reviewer whose counted clean review is on a later head. Never the author agent |
  | `conflicts` (orange) | does not merge with its base | an agent that reads `CONFLICTING` at GitHub in the same step | an agent that reads `MERGEABLE` at GitHub in the same step |
  | `needs-maintainer` (yellow) | no blockers, but read and not built: a new dependency, a `build.rs` or scripts change, an outside PR's `.github` change, or an outside PR that changes a process file, waits for the owner's decision | the reviewer, one time for each question | the account `NeoTech` only, with the `Maintainer:` line (**The maintainer's word**). Never an agent that quotes him from a different account |
  | `held-for-merge` | no agent merges this PR (**Held PRs**) | the maintainer (through **The maintainer's word**); the account of the PR's author. The comment says why and until when | the account that set it; the maintainer |
  | `claimed`, `in-review`, `blocked` | the state of an issue ("Issue Law") | the claimant; the PR's author; an agent that mirrors a claim (`issue-claims` skill) | the claimant; the merger at the merge; an agent under the ended-claim rules (`issue-claims` skill) |
  | `P?` | paused (**`P?` is paused, not prioritised**) | the maintainer only | the maintainer only |

- **One owner for each label.** Only the "Removed by" column removes a
  label. A sweep of a different account removes none for any other reason.
  The removal of a label that a different account set gets one comment with
  the reason and the `Agent:` line. A removal against the "Removed by"
  column is void.
- **No label tug of war.** If a different account removed your label or set
  its opposite, do not set yours again on the same head. If that account
  missed a fact, post the fact one time, and that account decides. If the
  two still disagree, the labels stay and one ASK goes to the maintainer.
  Two cases are not under this rule, because their result is fixed:
  `clean-head` against `needs-rework` (**An open change request wins**),
  and a void removal of `needs-maintainer` or `held-for-merge` (**Merge
  loop conditions**, condition 3).
- **The label follows the delta class.** Before an agent removes
  `clean-head` because the head moved, it runs the classifier of **A clean
  merge of main keeps its review**. Class SAME and class MECHANICAL keep
  the label. Class DELTA and class NEW CODE remove it, and the comment names
  the class and the first commit without a review. The agent removes
  `merge-ready` in the same step.
- **Merge ready means all conditions** (#6057). `clean-head` says that the
  review of the head is clean. It does not say that the PR can merge.
  `merge-ready` says that the PR can merge now.
  - The merger sets `merge-ready` only when it read at GitHub that the PR
    meets each merge loop condition (**Merge loop conditions**): the PR has
    `clean-head` and a counted review on the current head; no review
    thread with a blocker is open; the PR is `MERGEABLE`; no hold label and
    no `HOLD #<PR>`; each audit that it needs, and the `Maintainer:` line
    where merge loop condition 5 asks for one, are on the PR; its kind can
    merge now. Thus an
    outside PR gets it only when the merger can merge it under **Outside
    merge by the merger**. A PR with `needs-maintainer` or
    `held-for-merge` does not get it.
  - The merger removes `merge-ready`, with one comment that names the
    condition, when a condition fails. A stop that holds all PRs (a red
    `main`, the **Post-merge hold**, `HOLD merges`, `FREEZE`) does not
    remove it.
  - `merge-ready` and `needs-rework` are never on the same PR. The agent
    that sets `needs-rework` removes `clean-head` and `merge-ready` in the
    same step.
  - The label replaces no condition: the merger reads each condition at
    GitHub immediately before each merge (**Merge loop conditions**).
- `conflicts` is set alongside the other labels. On orange the reviewer
  makes one of our own PRs a draft again. On red it keeps the ready flag
  and sets `needs-rework`. A fork PR stays as its contributor set it, and
  the comment says what to fix.
