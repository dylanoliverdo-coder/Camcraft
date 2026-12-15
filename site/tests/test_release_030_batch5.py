"""Provenance: merged CamCraft PRs listed in #5703, guide batch 5 (2D, 3D and drilling operations)."""

from pathlib import Path
import re
import unittest


GUIDE = Path(__file__).resolve().parents[1] / "content" / "guide"


def page(name):
    return re.sub(r"\s+", " ", (GUIDE / name).read_text())


class Release030Batch5(unittest.TestCase):
    def check(self, name, facts):
        text = page(name)
        for fact in facts:
            with self.subTest(page=name, fact=fact):
                self.assertIn(fact, text)

    def test_contour_page(self):
        self.check("operations/operations-2d.md", (
            "**Finish sequence.**", "on whole-model and stock sources",
            "**Start point on an open run.**", "**Unreadable parts refuse.**",
            "**Non-centre-cutting tools.**", "**Feed start height.**",
            "only 2D Contour and 2D Pocket read the feed-start height",
            "stays inside the lead-in air",
        ))

    def test_pocket_slot_adaptive(self):
        self.check("operations/operations-2d.md", (
            "**A hole through the floor is not an island.**", "list the others as `holes`",
            "**An open pocket is cut past its open edge.**", "### Pre-drilled entry",
            "**A typed entry point (2D Pocket).**", "`hole_exists: true`", "**Do not touch** keep-out",
            "a Slot plunges down a hole",
        ))

    def test_picks_circular_drill(self):
        self.check("operations/operations-2d.md", (
            "Trace takes a **Start point**", "Engrave takes the **Start point**",
            "An upright 2D Chamfer on closed loops",
            "cuts all the rings of one level in one walk at depth", "`EntryStandIn`",
            "refuses a hole that nothing has drilled", "thin floor that stands over a lower opening",
        ))

    def test_3d_pocket(self):
        self.check("operations/operations-3d.md", (
            "**Picked faces limit the clearing.**", "**A tool that is not centre-cutting (a face mill).**",
            "pre-drilled-entry",
        ))

    def test_setup_machine_and_reference_pages(self):
        self.check("set-up/setups.md", (
            "## Browser groups", "**New model group…**", "`create_model_group`", "carried as the column hull",
        ))
        self.check("check-and-post/machines.md", ("**Maxicam S0609**", "600 mm in X, 900 mm in Y"))
        self.check("fundamentals/feeds-and-speeds.md", ("`camcraft-tools speeds` refuses a tool diameter", "It prints no figure then"))
        self.check("reference/post-processors.md", ("table station of its tool", "a word that no station in use states"))


if __name__ == "__main__":
    unittest.main()
