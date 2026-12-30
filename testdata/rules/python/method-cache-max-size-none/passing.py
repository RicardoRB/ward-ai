import functools


class A:
    @functools.lru_cache(maxsize=128)
    def m(self, x):
        return x
# @functools.lru_cache(maxsize=None)
_quoted = '@functools.lru_cache(maxsize=None)'


class Color(Enum):
    @cache
    def label(self):
        return self.name

    @functools.lru_cache(maxsize=None)
    def shade(self):
        return self.value


class Size(enum.IntEnum):
    @lru_cache(None)
    def label(self):
        return self.name


class Kind(str, Flag):
    @cache
    def label(self):
        return self.name


class Named(Enum):
    pass


class Shade(Named):
    @cache
    def label(self):
        return self.name
