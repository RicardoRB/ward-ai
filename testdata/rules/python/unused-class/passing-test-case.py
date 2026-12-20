import unittest
from unittest import TestCase as BaseCase


class ParserTests(unittest.TestCase):
    def test_empty(self):
        self.assertEqual(parse(""), [])


class CommonTests(unittest.TestCase):
    pass


class IndirectTests(CommonTests):
    pass


class AliasedTests(BaseCase):
    pass


class AsyncTests(unittest.IsolatedAsyncioTestCase):
    pass
