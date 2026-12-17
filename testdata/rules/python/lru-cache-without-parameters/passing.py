@lru_cache
def a(): pass


@lru_cache(maxsize=8)
def b(): pass


@functools.lru_cache
def c(): pass

# @lru_cache()
_quoted = '@lru_cache()'
