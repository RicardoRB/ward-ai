from typing import List

copy = []
for item in items:
    copy.append(item)


def collect(rows: list, typed: List[int], source):
    for row in source:
        rows.append(row)
    for row in source:
        typed.append(row)


def merge(source):
    merged = list()
    merged += ["start"]
    for row in source:
        merged.append(row)


class Buffer:
    def __init__(self):
        self.rows: list[str] = []

    def fill(self, source):
        for row in source:
            self.rows.append(row)
