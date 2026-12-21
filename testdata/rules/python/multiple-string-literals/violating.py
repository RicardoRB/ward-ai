def route(kind):
    if kind == "alpha-name":
        return "alpha-name"
    if kind == "alpha-name":
        return "alpha-name"
    return None


import typing
from typing import Literal

Mode = Literal["read-mode", "write-mode"]


def open_it(mode: typing.Literal["read-mode"]):
    if mode == "read-mode":
        return "read-mode"
    if mode == "read-mode":
        return "read-mode"
    return None


class Local:
    def Literal(self, key):
        return key


def not_the_typing_one(local: Local):
    first = local.Literal["unit-name"]
    second = local.Literal["unit-name"]
    third = local.Literal["unit-name"]
    fourth = local.Literal["unit-name"]
    return first, second, third, fourth
