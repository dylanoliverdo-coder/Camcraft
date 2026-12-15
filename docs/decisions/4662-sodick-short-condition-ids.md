## #4662 (#4357, #4358) - Sodick wire posts: short condition ids pad to the C word; LN2W names Approach Pattern

**Decided.** Both Sodick wire posts (`sodick-wire.cps`, Mark 21;
`sodick-ln2w.cps`, LN2W) pass the operation's condition id through one
helper, `conditionWord`, when the `EdmCondition` parameter arrives. An id
of exactly `C` and one to three digits becomes `C` and three digits
(`C1` -> `C001`, `C02` -> `C002`; `C0` and `C00` -> `C000`, the row the
LN manual's header names "Approach", which was already accepted as
`C000`). Any other id is kept as it is and the
existing C-word check refuses it by name, for the cut and for a skim, as
before (`C`, `C1000`, `c1`, `C01A`, `C-1`, `1`). The machine-file row
lookup (`conditionRow`, the #3214 kerf-gap note) takes the row whose id is
the operation's own id first (the app picks the row by exact id), and only
then compares the padded forms on both sides, so an operation on `C1`
takes a row named `C001` when no row is named `C1` (pinned by
`a_short_id_takes_the_one_row_its_word_names`). The machine file may hold `C1` and `C001` as
two rows (`edm_conditions.rs` `id_key` keeps them apart), while the control
has one row `C001`: an operation whose id is padded (`C1`) to a word that
more than one row pads to is refused by name, for the cut and for a skim
("condition ids "C001" and "C1" of machine ... all post as C001 - the
control has one row C001; rename one in the machine file"). Otherwise
`C1` would post `C001` and the control's other row, and the kerf note
would state that row's gap, not the one the path used. An operation on
`C001` itself is that row, as before #4662. Because
the id is padded before the LN2W offset law runs, `C1` is the `C001` that
`H001` goes with (#4076).

The LN2W header of an offset program (a COMP record in any section) gets
one note: `THE LN2W MANUAL GLOBAL OFFSET CHANGING FLAG7D NOTES RECOMMEND
PARAMETER APPROACH PATTERN = 1 - CHECK IT AT THE CONTROL BEFORE START`. A
wire-centre program does not get it.

**Why.** Sodick Inc., "Wire EDM Machine Operation Training, LN1W / LN2W
Control" (part number 6300015, January 2012; public at
fab.cba.mit.edu/content/tools/sodick_edm/sodick_user_manual_small.pdf):
its taper program example writes `N0030 C1` (printed p. 67), and its word
list gives the three-digit word ("C001 for the first cut, C002 for the
second cut", p. 56). The post writes the three-digit word that both posts
already write and that the goldens pin; the short form is accepted as
input only. The same manual's p. 63 gives "Recommended to use parameter
"Approach Pattern =1"" as the third bullet of the notes of its GLOBAL
OFFSET CHANGING / FLAG7D section (the global offset change code); the
post never writes `FLAG7D`. Inferred, not stated: the manual gives it in
the FLAG7D notes; we show it on each offset program because the parameter
governs the control's offset approach (#4357), and the note says where the
manual gives it. The post cannot set a control parameter, so the header
names it for the operator, like the other operator notes.

**Dropped.** Writing the short form (`C1`) as the word: the existing
output and its goldens use three digits, and the issues ask for `C001`.
Refusing every table that holds two rows padding to one word: an
operation on `C001` itself names its own row, as on main. Reading `C` and
digits as one key in `id_key` (crates/post/src/machine): a wider change to
the machine table law than the issues ask. Case-insensitive ids (`c1`): the check was case-sensitive before and no
manual example uses lower case. Four digits and more: outside C000 to
C999. Writing `FLAG7D` or the Approach Pattern parameter itself: not a
program word in the manual's examples.

**Cost to change later.** Low: one helper and one note in each post; the
pins are `script_edm` `sodick_short_condition::*`.
