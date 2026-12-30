def build(items, size):
    return items


def other(name, identifier=0, *, kind):
    return name


square = lambda list: list

import typing
from typing import override


class Reader(Base):
    @override
    def read(self, id):
        return id

    @typing.overload
    def find(self, type: int) -> int: ...
