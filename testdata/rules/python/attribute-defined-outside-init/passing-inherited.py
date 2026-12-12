import typing as t


class Base:
    def __init__(self):
        self.phase = 0
        self.rows = []

    @property
    def level(self):
        return 1

    @level.setter
    def level(self, value):
        self._level = value


class Middle(Base):
    def advance(self):
        self.phase = 1


class Leaf(Middle, t.Generic[int]):
    def stop(self):
        self.phase = 2
        self.rows = None
        self.level = 3


class Wrapper(t.Generic[int], Base):
    def clear(self):
        self.rows = []
