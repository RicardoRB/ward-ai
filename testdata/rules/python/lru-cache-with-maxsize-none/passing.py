@functools.cache
def a(): pass


@lru_cache(maxsize=32)
def b(): pass


class Box:
    @lru_cache(maxsize=None)
    def c(self): pass

# @lru_cache(maxsize=None)
_quoted = '@lru_cache(maxsize=None)'
