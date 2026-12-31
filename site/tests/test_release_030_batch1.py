"""Provenance: merged CamCraft PRs listed in #5703, guide batch A (workspace)."""

from pathlib import Path
import re
import unittest


GUIDE = Path(__file__).resolve().parents[1] / "content" / "guide"


def flat(page):
    return re.sub(r"\s+", " ", (GUIDE / page).read_text())


class Release030BatchA(unittest.TestCase):
    def test_window_section_describes_the_revd_workspace(self):
        text = flat("getting-started/first-run.md")
        for fact in (
            "**The application bar**", "**View** stands beside **File**", "**Debug**",
            "**Save current setup…**", "**Delete setup**", "**Reset to default**",
            "**Search commands**", "Press **S**", "**View > Ribbon**",
            "**never** (not generated yet)", "**refused** (the post refuses it)",
            "**not set**", "three chips", "**Regenerate all stale**",
            "### Cards, folds and pills", "SolidCraft's panel host",
            "### In the viewport", "**The Display pill**", "**The hint line**",
            "**The heights key**", "**The Move types key**", "Feed, Plunge, Rapid",
            "**Direction arrows**", "**The view compass**", "(+X, -Y, +Z)",
            "4.5:1", "### Look and contrast",
        ):
            with self.subTest(fact=fact):
                self.assertIn(fact, text)

    def test_old_ribbon_group_list_is_gone(self):
        text = flat("getting-started/first-run.md")
        self.assertNotIn("**Operation groups** for the machine", text)
        self.assertNotIn("128 x 260 pixels", text)

    def test_pill_sizes_are_in_points(self):
        text = flat("getting-started/first-run.md")
        # The compact width follows the number of toolbar buttons, so the
        # guide names no fixed width for it.
        self.assertIn("In a narrow view the pill shrinks to the Display button alone", text)
        self.assertIn("128 points wide and 260 points high", text)

    def test_toolpaths_are_a_button_of_the_default_bar_and_a_row_of_the_display_menu(self):
        # The default bar (viewport_toolbar.rs, DEFAULT) ends with the toolpaths button, and the
        # Display menu (display_menu.rs, items()) has the flyout Show with the row All toolpaths
        # (#9962). Wireframe is a Display mode.
        text = flat("getting-started/first-run.md")
        self.assertNotIn("they stay in the Display menu", text)
        self.assertIn("then the **Show or hide toolpaths** button", text)
        self.assertIn("the flyout **Show** (**All toolpaths**, **Machine**", text)
        self.assertIn("Pick the wireframe look in the Display menu, under **Display mode**", text)


if __name__ == "__main__":
    unittest.main()
