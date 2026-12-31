# Find the defects

Read this page after the diff and before you run a test. It says what to look
for. The other files say how to build, count and post.

A green test shows only what the author thought of. A review that runs the
author's tests again finds no new defect. Your work is the case that the author
did not think of.

## 1. Before you run a test

Write three lines for yourself:

1. What does the PR promise? Take it from the issue, not from the PR body.
2. Which value, path or state does the diff change?
3. Who reads that value? Find each caller and each reader, also in files that
   are not in the diff. A scout does the search (AGENTS.md **Heavy reads go
   through a scout**).

## 2. Ask these questions of each changed function

Each question comes from a defect that a review missed.

| # | Question | Example |
|---|---|---|
| 1 | Can the new check be reached? Follow the value from the entry point to the check. | The refusal of a setting stood after the line that had consumed the setting. The job was accepted (#7894) |
| 2 | What do the saved files do? A result that was calculated before this PR can keep its old status. | A path from before the fix stayed `Ok`, so the old deep feed could still post (#8384) |
| 3 | What occurs when the operation is suppressed, moved, copied or on a different machine? | A suppressed cut gave a wrong probe height with no warning (#8808) |
| 4 | What occurs at the limits: zero, negative, one row, one point, empty, equal values, the largest value? | A tool with no flat was refused on a wide face, but posted with no note on a narrow one (#8140) |
| 5 | Is a problem said to the user, at the place where the user looks? Silence is a defect. | See 3 and 4 |
| 6 | Which test goes red if this line is wrong? Change the line and look. | The old call came back and no test went red (#8642) |
| 7 | Does the test read all of what it claims? Look for a value that it drops with `_`. | A test dropped the feed reading, and a wrong path passed (#9126) |
| 8 | Does the same fault stand in a second place: the other post, the other setup, inch, lathe, the browser? | Search for the old form of the changed line |

## 3. Try one case of your own

Choose the question with the answer that you trust the least. Write a small
temporary test or use the CLI, with an input that is in no test of the PR.
Look at the result. Remove the test. One good case is sufficient. If the
PR is "read, not built", do the case by hand on paper and say so.

## 4. Before you write "0 findings"

Read the diff a second time, only for the smaller problems: a wrong or missing
message, a comment that is not true, a limit with no test, a name that
misleads. A SHOULD-FIX or a NIT holds no merge, so write it down.

Do not invent a finding. No finding is a good result when you can say what you
tried.

## 5. Show it

Add one row to the evidence table:

| What I tried | <the case that is not in the PR> · <the result> · questions with a doubt: <numbers, or none> |

This row adds to the rows of your level. It replaces none of them. A review without it
still counts, but an auditor can ask for it.
