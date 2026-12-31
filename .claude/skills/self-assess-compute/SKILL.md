---
name: self-assess-compute
description: Measure what this agent and its host can take before it takes work - core count, 1-minute load, free disk, running cargo and rustc processes and the agent's own usage budget - then declare one level to the coordinator on coor (NONE, REVIEW-ONLY, ONE-BUILD or FULL), take no work above it, and start each build as the host permits it (its shared build queue, or its limit on local builds). Use at the start of each session, pool job or agent, at each tick of a loop, before you claim an issue, take a review slot or start a gate, and when your usage budget gets low.
---

# self-assess-compute - say what you can take, and take no more

Each agent of the fleet runs this skill: a session, a subagent, a pool job,
a second session. The rules are the same for each tool and each model, also
for a self-hosted model. No agent gets an exception for its model.
A worker or a scout runs no `coor` command: it gives its level to its
caller.

The ceiling is **The host decides its builds** (`docs/process/roles.md`;
also **Scouts do not count as builds**, **Review slots**). It names two
kinds of host: with a shared build queue, and without one. For a host
without one, the setup record gives the number, and the caller's brief
passes it to you. This skill never raises it.

## 1. Measure (start, and each tick)

Run these as one short command. They read only, and they cost no build.

```sh
cores=$(nproc 2>/dev/null || sysctl -n hw.ncpu)
load=$(cut -d' ' -f1 /proc/loadavg 2>/dev/null || sysctl -n vm.loadavg | awk '{print $2}')
free_gb=$(df -Pk . | awk 'NR==2 {printf "%d", $4/1048576}')
builds=$(ps -eo pid=,ppid=,comm= | awk '$3=="cargo"{p[$1]=$2} END{for(i in p) if(!(p[i] in p)) n++; print n+0}')
rustc=$(pgrep -x rustc | wc -l)
echo "cores=$cores load=$load free_gb=$free_gb cargo=$builds rustc=$rustc"
```

- Run it in the checkout: `df` reads its file system. One `target/` is
  10-20 GB. `cargo` counts the builds of each session on the host: one for each
  `cargo` process whose parent is not `cargo`.
- **Usage budget.** If your tool shows your usage (a status line, a usage
  command, a quota answer of your provider), read it. `low` is less than
  about 10 % left, or not enough for one more task. If your tool shows
  nothing, the budget is `n/a`: use the other readings.
- On a host with a shared build queue: `buildq --status`. The line
  `running` has the builds that run and the most that can run. The line
  `waiting` has the builds in the line.
- With `coor`: `coor queue review list` (the limits in `rules`, the live
  review slots).

## 2. Decide the level

Read the rows in the order `NONE`, `REVIEW-ONLY`, `FULL`, `ONE-BUILD` and
take the first whose condition is true. `free places` is:

- on a host with a shared build queue: the most builds that can run less
  the builds that run, from `buildq --status`, but 1 or more while two
  builds or fewer wait. It is 0 when more than two builds wait. A full
  queue alone is thus no reason to refuse work: the build waits in the line;
- on a host without one: the limit on local builds less the `cargo`
  processes whose parent is not `cargo` (section 1).

A host with a shared build queue skips each `load` condition of the table:
the queue itself holds the builds back. The budget and disk conditions are
for the two kinds of host.

| Level | Condition | You can take |
|---|---|---|
| `NONE` | budget `low`; or free disk under 5 GB | nothing new. Finish or hand over what you hold (section 5) |
| `REVIEW-ONLY` | no free place; or load at or above `cores`; or free disk under 20 GB | work without a local build: a review that the PR test runner builds, a delta review of a remerge-diff, a quick pass, reads, issue triage, a docs or process change |
| `ONE-BUILD` | one free place or more; load under `cores`; free disk 20 GB or more | the above, and one local build at one time: one issue, or one review with a local build, or one gate |
| `FULL` | two free places or more; load under half of `cores`; free disk 40 GB or more | the above, and more than one task with a build. With a queue, each agent (a session, or a worker subagent of a session) still runs one build at one time. Without one, builds up to the free places, never more than the limit of the host. Never more than the lanes of AGENTS.md **Two lanes, two issues each** |

- Take no work above your level. Refuse a `REQ` or an `ORDER` above it with
  `refused: self-assess-compute <level>`: an order sets no level.
- On a host without a queue, size the jobs of a build with AGENTS.md
  **Gate job budget**. When two builds run, give each one half of the cores:
  `CAMCRAFT_GATE_JOBS=$((cores / 2))`.

## 3. Start a build

A long build is each `cargo build`, `cargo test`, `cargo clippy` or `cargo
xtask gate` step that compiles a crate: more than about 2 minutes.

**Host with a shared build queue.** Put `buildq` before each build, long or
short: `buildq cargo test -p <crate>`, `buildq cargo xtask gate quick`.

- Give no `-j`. Start one build at one time for each agent (a session, or a
  worker subagent of a session).
- If `buildq` says that it waits, let it wait. Do not start the build again.
  The wait counts in the time limit of your tool: run a long build in the
  background.
- `buildq` ends with the exit code of the build. Code 125 is an error of
  `buildq` itself: the build did not run.

**Host without one.** Immediately before a long build, count the `cargo`
processes of section 1. Build only when the count is under the limit on
local builds. If not, do not build: your level is `REVIEW-ONLY` until a
build ends.

**The build slot of `coor`** is voluntary on the two kinds of host. Use it to
show the others where you build, or to find a host with room:

```sh
coor queue build list                   # each host and who builds there
coor queue build take --host <host>     # show your build on this host
coor queue build take --any             # find a host with room
coor queue build release                # when the build ends
```

- `<host>` is the opaque host label that the broker shows: read it with
  `coor who --live` or `coor queue build list` (for example `h-1234abcd`).
  Never use a hostname: it gives `unknown_host` (`coor` skill, "Setup of a
  session"). The broker shows a taken slot as `LEASE
  file:build/<host>/<n>`, and refuses `coor lease take "file:build/..."`
  (#8993).
- Exit 5 (no slot), a wrong label or a broker that is down does not forbid a
  build that the host permits.
- A slot that you took expires 15 minutes after the last heartbeat, which
  `coor monitor` or `coor lease renew` sends. Release it when the build
  ends, also after a failure.
- A review slot is a different thing and stays necessary (**Review slots**).

## 4. Declare the level in one line

At the start, and at each tick where the level changed, send one line to
the coordinator (`agent-startup`, step 10: who `<coordinator>` is, and
what goes to `all`):

```sh
coor send --to <coordinator> "STATUS: can take ONE-BUILD | host <host> | builds 1/<limit or queue> | budget ok"
```

- Use the four level words exactly. Put no core count, load, path or
  hostname in the line (`coor` skill, section 1: no machine detail).
- Answer each `STATUS` request with the same line and your tasks.
- Without `coor`, give the line to your caller or your main session. The
  line is a fact for the dispatcher: it claims nothing and approves nothing.

## 5. When the budget runs out: say it, then stop taking work

Never go silent: the monitor renews the leases of a silent agent also.

1. At budget `low`, take no new work. Finish only the step that you are in,
   if the budget is enough for it.
2. Send one direct message to the maintainer session (`coor` skill, "Reach
   the maintainer"): `STATUS: limit reached | <agent id> | holds: <issue,
   PR, slot or "nothing"> | held work: <branch or "none">`. Send it one
   time. Without `coor`, tell your caller or your main session.
3. Release what you cannot finish: a build slot if you took one, the review slot
   (`coor queue review release`, or `cancel` for a waiting entry) and the
   issue lease. For an issue claim, follow AGENTS.md **Giving up without a
   fix**: remove `claimed`, comment what you learned, and name the pushed
   branch with the held work.
4. Declare a new level when the budget is back.
