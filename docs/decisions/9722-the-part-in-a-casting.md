## #9722 - A casting names the model that it is made from, not the part in it

**Decided.** An operation on a stock that is made from a model asks for a review
when another body in that stock changes its place to the operation. #8811 and #9459
did this for a new version and for the move of a jaw. Now the other ways ask too:

| Change | Before | Now |
|---|---|---|
| A move of a part with no tag in the casting | nothing; the old program posted | asks |
| A tag or an untag of that body in a turned setup | nothing | asks |
| A turn of the setup, while a jaw in the casting stands still | the places turned with the casting, with no word | they turn, and it asks |
| A move of the casting, while the part or a jaw in it stands still | the places went along, with no word | they go along, and it asks |
| A paste after such a move | nothing | asks |

**Which bodies.** One reader, `bodies::in_castings`: a body without a tag that has a
share of the casting, and a body with a tag whose solid is in it. A part that turns
with its casting asks nothing. A vise beside the casting or against it asks nothing.

**Cost.** One review click when a reference body overlaps a stock that is made from
the part itself and one of the two moves. A box stock has the same cost.

**This changes two earlier decisions.** #8877 said that a block made from a model
names its part, so an untag of another body in it asks nothing. #8878 said that a
move of the casting takes the places along, with no question. The two did not know
that a casting which is raw stock only is read by no other check. The tests of the
two now expect the question. A stock that is made from a tagged body stays as it was:
that body is what is cut, and the places stay with it.

**Dropped.** To read only a stock with the raw stock mark: the user can set the mark
after the change, and then no note is there (as in #9459).

**Dropped.** To take the places along with the part in the casting: nothing says that
the operation cuts the part and not the casting round it.

**Cost to change later.** Small: `in_castings` and its four callers.
