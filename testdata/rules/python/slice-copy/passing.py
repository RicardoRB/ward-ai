def duplicate(items):
    first = items[1:]
    last = items[:-1]
    every = items[::2]
    return items.copy()
    # items[:]
    _text = "items[:]"
def clear(items):
    items[:] = []
    items[:] = list(items)
    del items[:]
