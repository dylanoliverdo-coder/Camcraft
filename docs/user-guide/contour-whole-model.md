# 2D Contour on a whole model

A **2D Contour** with no faces or edges picked cuts around the whole part.
When the part grows outward below Top Z (a shoulder, a step, a chamfer), the
contour follows each lower, wider outline down to Bottom Z.

## A new outline steps down from Top Z

The contour does not know the stock outline. It takes the material outside
the part to stand up to Top Z, or up to the stock top when the stock stands
over Top Z. An outline that reaches outside every pass cut before it is cut
from Top Z down, one stepdown at a time. The first pass of the new outline is
never buried at the level where that outline appears.

## The thin strip of a slow chamfer

An outline that reaches less than 0.05 mm outside the passes cut before it
is not stepped down from Top Z. It is cut at its own level only. That pass
also cuts the thin strip outside the earlier passes, the full height from
Top Z down to the pass, in one cut.

This happens on a slow chamfer or a slight draft: each depth band then grows
by less than 0.05 mm. A measured case: a round chamfer that grows 0.02 mm for
each mm of depth, with a stepdown of 2 mm, leaves strips 0.04 mm wide. The
last band cuts its strip 20 mm tall, from Top Z down to Bottom Z.

The radial engagement of such a cut is under 0.05 mm, as on a light finish
pass, but over the whole flute length that is in the cut. If your tool or
material cannot take that, use a smaller stepdown, or cut the chamfer with
its own operation.

## Notes the contour gives

- "the outline changes between Z a and Z b but has no floor level there":
  a wall between two depth bands has no level where the tool can stand
  clear of the part. That wall is not cut. Use a smaller stepdown.
- "the ring at (x, y) has no floor level between Z a and Z b": the same for
  one outline of a band that cuts other outlines.
- "stock stays near (x, y) between the sweeps of two outlines": the contour
  does not clear the stock between the passes around two outlines.
- "levels below skipped": an outline ends on solid part material, and no
  later band cuts the levels below it. Where the part cannot be sectioned,
  the contour stops there by name instead.
  A bore that narrows below gives no such note: the narrower bore is cut in
  the next band.
