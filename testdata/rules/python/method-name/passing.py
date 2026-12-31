def parse_value(value):
    return value


class ParserTest(unittest.TestCase):
    def setUp(self):
        self.value = "1"

    def tearDown(self):
        self.value = None

import typing
from typing import override


class Handler(Base):
    @override
    def doGet(self):
        return 1

    @typing.override
    async def doPost(self):
        return 2


try:
    from typing import override
except ImportError:
    def override(function):
        return function


def helper():
    from mylib import override
    return override


class Derived(Base):
    @override
    def BadName(self):
        return 1
