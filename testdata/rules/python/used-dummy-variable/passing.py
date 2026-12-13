def run(items):
    _unused = 0
    __private = 1
    total = 0
    _ = 2
    for item in items:
        total += item
    return total


# _total = 1; print(_total)
TEXT = "_total = 1; print(_total)"


_cache = None


def cached():
    global _cache
    if _cache is None:
        _cache = build()
    return _cache
