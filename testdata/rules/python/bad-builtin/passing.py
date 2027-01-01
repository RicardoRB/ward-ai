def double(items):
    return [item * 2 for item in items]
# return list(map(lambda item: item * 2, items))
_quoted = 'return list(map(lambda item: item * 2, items))'


def map(pairs):
    return dict(pairs)


def filter(rows, wanted):
    return rows


map([])
filter([], True)
