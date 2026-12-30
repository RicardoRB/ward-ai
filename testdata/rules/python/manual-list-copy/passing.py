import array
from collections import deque

from project.stacks import Stack

copy = list(items)


def not_a_copy(items, more: list):
    for item in items:
        more.append(item * 2)
    for item in items:
        if item:
            more.append(item)
    for item in items:
        more.append(item)
        print(item)


# for item in items: copy.append(item)
TEXT = "for item in items: copy.append(item)"


async def read(stream):
    lines = []
    async for line in stream:
        lines.append(line)
    async with stream as source:
        async for line in source:
            lines.append(line)
    return lines


def fill(source, target, pile: Stack):
    queue = deque()
    for item in source:
        queue.append(item)
    numbers = array.array("i")
    for item in source:
        numbers.append(item)
    stack = Stack()
    for item in source:
        stack.append(item)
    for item in source:
        target.append(item)
    for item in source:
        pile.append(item)
    for item in source:
        stack.rows.append(item)


def reassigned(source):
    rows = []
    rows = deque(rows)
    for item in source:
        rows.append(item)


class Buffer:
    def __init__(self, rows):
        self.rows = rows

    def fill(self, source):
        for item in source:
            self.rows.append(item)
        for item in source:
            self.shared.append(item)


from other import thing as Rows


def extend(rows: Rows, source):
    for row in source:
        rows.append(row)


def unrelated_import():
    from typing import List as Rows

    return Rows


def newest(rows: list, source):
    for row in source:
        rows.append(row)
    return row
