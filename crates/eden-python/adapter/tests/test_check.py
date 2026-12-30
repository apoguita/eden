"""The check on written-out examples: py -3.13 -B test_check.py"""

import pathlib
import sys
import unittest

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent.parent))

import check


def file(source):
    return {"f.py": {"hash": source, "names": check.names(source)}}


OLD = "class World:\n    _fields_ = [('x', c_uint32)]\n    def go(self, a): ...\n"


class Check(unittest.TestCase):
    def test_same(self):
        self.assertEqual(check.compare(file(OLD), file(OLD)), [])

    def test_new_and_changed(self):
        new = OLD.replace("('x', c_uint32)", "('x', c_float), ('y', c_uint32)").replace("a)", "a, b)")
        self.assertEqual(
            check.compare(file(OLD), file(new)),
            [
                "changed file: f.py",
                "  new: World.y",
                "  changed: World.x: c_uint32 -> c_float",
                "  changed: World.go: self, a -> self, a, b",
            ],
        )

    def test_removed(self):
        self.assertEqual(
            check.compare(file(OLD), file("class World: ...\n")),
            ["changed file: f.py", "  removed: World.x", "  removed: World.go"],
        )

    def test_other_code(self):
        self.assertEqual(
            check.compare(file(OLD), file(OLD + "# note\n")),
            ["changed file: f.py", "  the same names, other code"],
        )

    def test_files(self):
        self.assertEqual(check.compare({}, file(OLD)), ["new file: f.py"])
        self.assertEqual(check.compare(file(OLD), {}), ["removed file: f.py"])


if __name__ == "__main__":
    unittest.main()
