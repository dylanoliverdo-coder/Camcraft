"""Provenance: merged CamCraft PRs listed in #5703, guide batch 4 (sheet cutting, import and geometry, other interface)."""

from pathlib import Path
import re
import unittest


GUIDE = Path(__file__).resolve().parents[1] / "content" / "guide"


def page(name):
    return re.sub(r"\s+", " ", (GUIDE / name).read_text())


class Release030Batch4(unittest.TestCase):
    def check(self, name, facts):
        text = page(name)
        for fact in facts:
            with self.subTest(page=name, fact=fact):
                self.assertIn(fact, text)

    def test_plasma_page(self):
        self.check("operations/operations-plasma.md", (
            "**Suppressing one automatic tab.**", "**Corner loops and overcut.**",
            "**Path rules and action points.**", "**Lock THC on small holes**",
            "**Add action point**", "**Lead-in rule**",
            "A tabbed contour takes no loop and no overcut",
        ))

    def test_laser_and_waterjet_pages(self):
        for name in ("operations/operations-laser.md", "operations/operations-waterjet.md"):
            self.check(name, ("**Suppress an automatic tab**", "**Corner loops and overcut.**"))
        self.check("operations/operations-laser.md", ("whole placed DXF profile",))

    def test_operations_pages(self):
        self.check("operations/_index.md", ("**Align WCS (3-2-1)**", "**Cancel generation**"))
        self.check("operations/operations-2d.md", (
            "**Finish in this operation**", "**Override finish feed**",
            "**Entry positions (pre-drilled)**", "enclosed cavity", "**Pick** button",
        ))

    def test_setup_pages(self):
        self.check("set-up/setups.md", (
            "**Move chains to layer**", "**Split into parts**", "zero-length polyline segment",
            "## Typed text for engraving", "**Add text…**", "## A new setup",
            "**New setup with this stock and work zero**", "**(this session)**", "32 MiB",
            "Escape closes the list", "drill the entry holes first",
        ))

    def test_reference_and_start_pages(self):
        self.check("reference/troubleshooting.md", ("worst-gap vertex",))
        self.check("reference/units-and-coordinates.md", ("without regard to case",))
        self.check("reference/refusals.md", ("share one row",))
        self.check("getting-started/workflows.md", ("the block follows the part",))
        self.check("getting-started/first-run.md", ("### About", "**Contributors**", "still opens the project"))


if __name__ == "__main__":
    unittest.main()
