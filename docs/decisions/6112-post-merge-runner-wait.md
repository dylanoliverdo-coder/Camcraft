## #6112 - A `verdict` job can wait for a runner

**What was decided.** The delay is accepted and written in the header of
`post-merge.yml`. No job changes.

**Why.** A job of a newer run can take a free runner first. The `verdict` of an
older run then waits until a runner is free again. The result comes late, but it
is not lost, and the report script goes by the order of the commits.

**Measured** (GitHub run records of pushes to `main`, four runners with the
label). The wait is the time from the creation of a job to its start.

| Pushes to `main` | `verdict` jobs | Longest wait | More than 5 minutes |
|---|---|---|---|
| 12-29 06:24Z to 12-30 16:42Z (quiet) | 58 | 0.1 min | 0 |
| 12-26 to 12-27, the 60 newest runs | 55 | 10.8 min | 2 |
| 12-22, the 60 newest runs | 48 | 105.7 min (run 51053594992) | 20 |
| 12-16, three runs that a comment on #6112 names | 3 | 74.3 min (run 49778270262) | 3 |

The last three rows are from the review of PR #10190. The wait is thus short when
few pushes come, and more than one hour when many come together. It is accepted
for the two cases.

**Cost that is accepted.** `post-merge-hold.sh` passes over a run that is not
completed. While the `verdict` of a run with a red lane waits, that run does not
hold, and no `main is red` issue exists for it. The check for a free runner before
a merge limits this but does not remove it.

**The other two points of the issue** are on `main`: `queue: max` on the `report`
job (#8045) keeps each waiting report, and `post-merge-report.sh` skips a commit
that is older than the last reported one.

**Considered and dropped.**

- A runner for `verdict` and `report` only: it takes a runner from the lanes at
  all times, to remove a delay that shows only when many pushes come together.
- `verdict` on a runner of GitHub: it uses billed minutes.

**Cost to change later.** Small: a runner label in two jobs.
