from enum import Enum


class Color(Enum):
    pass


class Ext(Color):
    pass


import enum


class Choices(enum.Enum):
    do_not_call = enum.nonmember(True)


class Text(Choices, enum.Enum):
    pass
