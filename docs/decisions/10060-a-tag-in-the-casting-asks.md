## #10060 - A tag of a jaw that stands in the casting asks for a review

**Decided, by the coordinator on the issue.** A fixture tag asks each operation that cuts a
stock with the solid of the body in it, as a move of the fixture to that place does. The
post is held until the review. The note is the one of a move (`LOOSE`).

**Why.** The gouge check reads a body with no tag. The strike check of a setup reads the
fixtures of that setup only. A jaw in the casting that gets the tag of the next setup is in
neither of them. So the refusal went away with no word, and the program posted.

**How.** `turn_places::version::tagged_in`, over the solid test of #10018
(`castings::cuts_solid`). `TagFixture` uses it. `ImportFixture` of the same shape is only a
tag, so it uses it too.

**A tag of a different setup asks too.** This is the same step for the check: a jaw of
Setup1 that becomes a jaw of Setup2 leaves the strike check of Setup1. The issue names the
first tag only. The tag that the body has already changes nothing and asks nothing. The first
setup and "no setup" are the same tag.

**The tag of the own setup asks too.** The strike check reads the jaw from then on, but the
decision names each operation that cuts the stock. One question too many is possible there.

**An operation with its places on the part asks at a tag of another setup.** It cuts the
casting too. The issue lists it as not run. It was run here: the gouge check refused a Slot
and a Pocket, and after the tag of Setup2 they posted with no note. At a tag of its own setup
such an operation asks nothing, because the strike check reads the jaw there. An import that
brings a jaw of another setup into the casting asks it too, by the same rule (`meets`).

**An import over a fixture asks too.** `ImportFixture` can give a fixture of Setup1 another
shape and the tag of Setup2 in one step. The update reads the new shape, but it asks no
operation with its places on the part, so four kinds of operation posted with no note. The
import asks them now, for a jaw and for a vise or a plate of CamCraft. When the tag is of
the own setup, such an operation gets no question: the strike check reads the new shape.

**The same shape over a vise or a plate.** The import makes it steel of the user, so it can be
the part from then on. It asks as each other fixture does when the tag is of another setup.

**A soft jaw.**
- A jaw that stands in the stock of the operation asks one time at its tag, also when the
  setup cuts it out of that casting on purpose. The document cannot tell the two jobs apart.
  The user confirms the review, and the program is the same. The test
  `a_change_of_a_soft_jaw_holds_the_setup_that_cuts_it_out_of_a_casting` says this now.
- An operation that cuts the jaw itself asks nothing: its source is the jaw, or its stock is
  made from the jaw.
- The only body in a box stock is the jaw that the setup cuts. Its tag for that setup asks
  nothing. Its tag for the next setup asks, because no check of the first setup reads it then.

**What stays silent.** A vise or a plate that CamCraft made is no part (#9881). An untag asks
nothing new: the gouge check reads the body again.

**Not in this change.** A jaw of the next setup that moves into the casting, or gets a new
version there by `UpdateModel`, still asks no operation with its places on the part (#10111).
An import of the new shape asks. A tag of another setup for a vise or a plate of CamCraft asks
nothing: it stays no part.

**The usual second setup asks more often.** Jaws of Setup2 often stand where Setup1 still
has raw stock. Their tag asks the operations of Setup1 one time. Eleven tests of such jobs
confirm the review first now, and each refusal that they assert stays.

**Dropped.** To put the question into `Changes::tag`. `ImportFixture` refuses an import when
that function has a result, because a turned setup moves the body. A question alone must not
refuse the import.

**Cost to change later.** Small: one function and its two callers.
