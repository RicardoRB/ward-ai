import functools


class A:
    @functools.lru_cache(maxsize=None)
    def m(self, x):
        return x


class Token(str):
    @cache
    def label(self):
        return self


class Outer(enum.Enum):
    class Inner:
        @functools.lru_cache(maxsize=None)
        def size(self):
            return 1
