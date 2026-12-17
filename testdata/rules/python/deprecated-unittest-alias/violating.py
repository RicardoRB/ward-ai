import unittest


class Case(unittest.TestCase):
    def test_it(self):
        self.assertEquals(1, 1)
        self.assertRegexpMatches("a", "a")
        self.assert_(True)
