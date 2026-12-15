"""Provenance: CamCraft PRs listed in #5703, guide batch 6 (the Failed state, generation progress and Cancel, the Issues card)."""

from pathlib import Path
import re
import unittest


GUIDE = Path(__file__).resolve().parents[1] / "content" / "guide"


def page(name):
    return re.sub(r"\s+", " ", (GUIDE / name).read_text())


class Release030Batch6(unittest.TestCase):
    def check(self, name, facts):
        text = page(name)
        for fact in facts:
            with self.subTest(page=name, fact=fact):
                self.assertIn(fact, text)

    def test_issues_card(self):
        self.check("getting-started/first-run.md", (
            "## The Issues card", "### The Issues pill", "**Choose tool**",
            "**Show refusal**", "**Regenerate**", "**Choose machine**",
            "counts apart as \"refused\"", "has three tabs: **Issues**",
            "a stored Failed state", "when you close the **Post refused** window",
            # The Jobs and Checks tabs (#5700) are on main for v0.31.0.
            "### Jobs", "### Checks", "did not run",
        ))
        text = page("getting-started/first-run.md")
        self.assertNotIn("Only a post that passes lifts it", text)
        self.assertNotIn("has one tab, **Issues**", text)

    def test_progress_and_cancel(self):
        self.check("operations/_index.md", (
            "### Failed state, progress and Cancel", "two checks", "**Cancel generation**",
            "\"step 7\"", "A 2D operation shows no percentage",
            "no toolpath and no history entry", "clears the jobs that wait",
        ))
        self.assertNotIn("Jobs tab", page("operations/_index.md"))

    def test_failed_state(self):
        self.check("reference/refusals.md", (
            "## A failed operation", "not current", "An edit of the inputs ends the failure.",
            "its last generation failed", "\"status\": \"failed\"",
        ))


if __name__ == "__main__":
    unittest.main()
