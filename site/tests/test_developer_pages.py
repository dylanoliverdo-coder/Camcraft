# The developer pages against the tree (#5665). Provenance: our own checks of our own pages.
import re
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]


def page(name):
    return (ROOT / "site/content/developers" / name).read_text(encoding="utf-8")


class DeveloperPages(unittest.TestCase):
    def test_crate_map_lists_every_workspace_member(self):
        manifest = (ROOT / "Cargo.toml").read_text(encoding="utf-8")
        block = re.search(r"^members\s*=\s*\[(.*?)\]", manifest, re.S | re.M).group(1)
        members = re.findall(r'"([^"]+)"', block)
        crates = page("crates.md")
        self.assertTrue(members)
        for member in members:
            with self.subTest(member=member):
                self.assertIn(f"| `{member}` |", crates)

    def test_releases_page_states_the_priorities_and_the_merge_rule(self):
        releases = page("releases.md")
        self.assertNotIn("`P0`", releases)
        self.assertIn("`P1` to `P9`", releases)
        self.assertIn("`feat` PR merges once its review is clean", releases)
        self.assertIn("stage `tag`", releases)

    def test_gates_page_names_the_light_lane_and_the_post_merge_run(self):
        gates = page("gates.md")
        self.assertIn("cargo xtask gate light", gates)
        self.assertIn("post-merge.yml", gates)
        self.assertNotIn("Nothing runs on push", gates)


if __name__ == "__main__":
    unittest.main()
