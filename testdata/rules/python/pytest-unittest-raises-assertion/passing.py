import pytest
import unittest


class Cases(unittest.TestCase):
    def test_one(self):
        with pytest.raises(ValueError):
            pass
        self.assertEqual(1, 1)


class Helper:
    def check(self):
        with self.assertRaises(ValueError):
            pass
