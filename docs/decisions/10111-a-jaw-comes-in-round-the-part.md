## #10111 - A jaw of another setup that comes into the casting asks the operation on the part

**Decided.** An operation with its places on the part asks for a review when a fixture of a
different setup comes into the stock of its setup. The post is held until the review. The note
is the one of the step: a move (`LOOSE`) or a new version (`VERSION`).

**Why.** The operation names the part as its source, and it cuts the casting round the part all
the same. The gouge check reads no fixture. The strike check of a setup reads the fixtures of
that setup only. So no check read this jaw, and the old program posted. #10060 asks this
question at the tag. The other steps asked by the source of the operation only.

**The steps.** A move, a new version, and an import with another shape that also takes the jaw
from the tag of Setup1 to the tag of Setup2. In the last one the update reads the old tag, so
the import asks with the new one. The import of a jaw that has no tag yet is in #10060.

**How.** `castings::cuts_unread`, over `cuts_solid_round_part` of #10060. It is false for a
fixture of the setup of the operation: the strike check reads that one. `version::meets` of
#10060 uses it too, so the rule is in one place.

**Only what comes in asks**, at a move and at a new version. The solid after the step is read,
and not the solid before it. A jaw that goes out of the casting is not in the way any more, and
the places of this operation are on the part. An operation on the stock still asks at both, because the jaw can be what it
cuts (#9754, #10018). Read at both places, a step that makes the job safer would ask too.

**What stays silent.** A vise or a plate that CamCraft made (#9881), a jaw beside the casting,
and an operation on the jaw itself: it cuts the jaw on purpose.

**Dropped.** To give the stock of the setup to each operation as a source
(`bodies::sources`). Many other laws read that list, for the pose and the ride of the places.

**Not in this change.** The casting itself moves onto the jaw, or a larger version of it comes
in (#10144).

**Cost to change later.** Small: one function and its callers in `version.rs` and
`Changes::model`.
