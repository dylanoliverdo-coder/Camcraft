## #343 - The Browser keeps short rows under each setup; fixtures stand only there

**Decided.** Under each setup the Browser has Stock, Work zero, Tools and
Fixtures before the operations. A click opens the matching group of the
setup's page and makes the setup active. Tools lists the tools of the setup (the document's while no
operation uses one), and a click opens the tool in the tool library. Fixtures
lists the setup's fixtures, which do not stand among the Models. A fixture
whose setup was deleted has no such row: it stands under Models, with its mark.

**Why.** Without these rows the tools of the document were not in the Browser,
and a fixture among the Models read as a part.

**Amends.** The tree shape of #6570 ("the groups of the page are not rows")
and #7697 (no tool rows).

**Cost to change later.** Small: one module of rows (`browser_setup_props`).
