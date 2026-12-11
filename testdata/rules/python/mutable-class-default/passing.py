from typing import ClassVar
import typing


class Box:
    shared: ClassVar[list] = []
    other: typing.ClassVar[dict] = {}
    __slots__ = []
    size = 0
    name = "box"
    pair = (1, 2)

    def __init__(self):
        self.items = []
        local = []


items = []
# class Box: items = []
_text = "class Box: items = []"
