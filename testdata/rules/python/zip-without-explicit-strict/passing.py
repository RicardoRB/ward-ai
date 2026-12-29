names = [1]
values = [2]
zip(names, values, strict=True)
# zip(names, values)
_quoted = 'zip(names, values)'

import itertools
import itertools as tools
from itertools import count, cycle, repeat

zip(names, values, strict=False)
zip(names, count())
zip(count(1), names)
zip(names, cycle(values))
zip(names, repeat(0))
zip(names, itertools.count())
zip(names, tools.repeat(None))
numbers = count(1)
zip(names, numbers)


def pairs(names):
    ids = itertools.count()
    return zip(ids, names)
