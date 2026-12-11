import unittest


class Cases(unittest.TestCase):
    def test_one(self):
        with self.assertRaises(ValueError):
            pass
        with self.assertRaisesRegex(ValueError, "x"):
            pass
