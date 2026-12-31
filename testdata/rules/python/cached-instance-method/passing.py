import functools
@functools.lru_cache
def m(x):
    return x


class K:
    @cache.memoize(timeout=60)
    def m(self):
        return 1


from enum import Enum
from functools import cache


class Color(Enum):
    RED = 1

    @cache
    def label(self):
        return self.name


try:
    from enum import StrEnum
except ImportError:
    from strenum import StrEnum


class Shade(StrEnum):
    DARK = "dark"

    @functools.lru_cache(maxsize=None)
    def label(self):
        return self.value
