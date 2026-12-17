import unittest


class Case(unittest.TestCase):
    def test_it(self):
        self.assertEqual(1, 1)
        self.assertRegex("a", "a")
        self.assertTrue(True)
        self.assertEquals
        # self.assertEquals(1, 1)
        _text = "self.assertEquals(1, 1)"


def helper(other):
    other.assertEquals(1, 1)
