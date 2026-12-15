"""Provenance: merged CamCraft PRs listed in #3909, guide batch 4."""

from pathlib import Path
import re
import unittest


GUIDE = Path(__file__).resolve().parents[1] / "content" / "guide"


def section(page, heading):
    text = (GUIDE / page).read_text()
    marker = f"## {heading}\n"
    assert marker in text, f"Missing guide section: {heading}"
    body = text.split(marker, 1)[1].split("\n## ", 1)[0]
    return re.sub(r"\s+", " ", body)


class Release027Batch4(unittest.TestCase):
    def facts(self, text, *facts):
        for fact in facts:
            with self.subTest(fact=fact):
                self.assertIn(fact, text)

    def test_3765_approach_distance_is_outside_the_stock_edge(self):
        text = section("operations/operations-2d.md", "2D Offset")
        self.facts(text, "**Approach distance**", "**Lead in / Lead out**",
                   "2 mm", "outside the stock edge", "**Inside** or **Outside**",
                   "2D Pocket and 2D Adaptive", "one undo step",
                   "`links.approach.approach_distance`",
                   "the approach distance outside the stock must be zero or a positive length in mm")

    def test_3770_plasma_warnings_are_findings(self):
        text = section("operations/operations-plasma.md", "Plasma Profile")
        self.facts(text, "`plasma_tip_up`", "`plasma_kerf_crossing`",
                   "`blocks_post: false`", "finding", "operation's warnings",
                   "do not hold the post")

    def test_3775_tap_feed_keeps_the_pitch(self):
        text = section("check-and-post/posting.md", "Post processors")
        self.facts(text, "**G84 tap feed:**", "`F34.5`", "`F35`",
                   "three decimals", "four decimals", "`F750.`", "`F750`",
                   "0.01 percent", "Fanuc, Doosan DNM, Mazak",
                   "Siemens 840D, Tormach and LinuxCNC", "No G84 is written")

    def test_3777_part_rapid_has_its_own_message(self):
        text = section("reference/troubleshooting.md", "Verify warnings (collisions)")
        self.facts(text, "### `tool meets the part on rapid move <n>`",
                   "`rapid_in_part`", "their own group", "lift or a drop",
                   "blocks the post")

    def test_3780_waterline_ring_links_are_checked(self):
        text = section("operations/operations-3d.md", "3D Finish")
        self.facts(text, "between two rings", "same level",
                   "**Hop below clearance (Retract Z)**", "swept ball",
                   "clearance height", "Only the height of that link changes")

    def test_3787_fanuc_family_feed_words_keep_the_point(self):
        text = section("check-and-post/posting.md", "Post processors")
        self.facts(text, "Fanuc, Doosan DNM and Mazak also write the point on a whole feed word",
                   "`F80.`", "0.01 inch/min", "rotary feed")

    def test_3790_start_sides_share_one_ring_set(self):
        text = section("operations/operations-2d.md", "2D Offset")
        self.facts(text, "same rings", "offsets of the part", "fill rings",
                   "start side and the ring order", "**Auto** selects",
                   "full tool width is named")


if __name__ == "__main__":
    unittest.main()
