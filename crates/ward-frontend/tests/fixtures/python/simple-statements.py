import os, sys as system
import a.b.c as abc
from . import sibling
from .. import parent as up
from .pkg.mod import (alpha, beta as gamma,)
from tools import *
global_total = 0


def counters():
    global global_total
    seen = 1

    def inner():
        nonlocal seen
        seen += 1
        return seen

    del seen, global_total
    assert inner() > 0, "positive"
    pass


x: int = 3
y: "list[int]"
x += 1; x -= 1; x *= 2; x /= 2; x //= 3; x %= 4; x **= 2; x @= x
x <<= 1; x >>= 1; x &= 1; x |= 2; x ^= 3
first, *rest = [1, 2, 3]
(a, b), c = (1, 2), 3
a = b = c = 0
raise ValueError("bad") from None
