import unittest


class Cases(unittest.TestCase):
    def test_one(self):
        with self.assertRaises(ValueError):
            pass
        assert 1 == 1


class Helper:
    def check(self):
        self.assertEqual(1, 1)
