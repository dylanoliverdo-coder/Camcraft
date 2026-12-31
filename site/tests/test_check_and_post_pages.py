# The check-and-post pages against the tree (#5662). Provenance: our own checks of our own pages.
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
PAGES = ROOT / "site/content/guide/check-and-post"


def page(name):
    return " ".join((PAGES / name).read_text(encoding="utf-8").split())


class CheckAndPostPages(unittest.TestCase):
    def test_post_inventory_has_a_row_for_each_shipped_script(self):
        source = (PAGES / "posting.md").read_text(encoding="utf-8")
        rows = [line for line in source.splitlines() if line.startswith("|")]
        scripts = sorted(path.name for path in (ROOT / "assets/posts").glob("*.cps"))
        self.assertTrue(scripts)
        for script in scripts:
            with self.subTest(script=script):
                self.assertEqual(1, sum(f"`{script}`" in row for row in rows))

    def test_machines_page_states_what_posts_for_laser_and_waterjet(self):
        machines = page("machines.md")
        self.assertIn("**Grbl 1.1 Laser** post", machines)
        self.assertIn("the post gate refuses a waterjet operation by name", machines)
        self.assertNotIn("laser program is not posted", machines)
        self.assertNotIn("no laser operation", machines)

    def test_part_in_spindle_box_warns_about_the_unchecked_collet(self):
        machines = page("machines.md").replace("> ", "")
        self.assertIn("are not checked for collisions yet", machines)

    def test_order_of_operations_states_the_drill_first_refusal(self):
        order = page("order-of-operations.md")
        self.assertIn("is not drilled yet", order)
        self.assertNotIn("not part of this release", order)


if __name__ == "__main__":
    unittest.main()
