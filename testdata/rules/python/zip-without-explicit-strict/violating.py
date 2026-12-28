names = [1]
values = [2]
zip(names, values)

import itertools
from itertools import count, repeat
from mylib import cycle


def pairs(names, values, count_of):
    zip(names, repeat(0, 3))
    zip(names, repeat(0, times=3))
    zip(names, cycle(values))
    zip(names, count_of)
    zip(names, itertools.chain(values))


def shadowed(names, count):
    zip(names, count())


def rebound(names, values):
    ids = count()
    ids = values
    zip(names, ids)
