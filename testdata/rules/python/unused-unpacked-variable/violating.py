def split(pair):
    first, second = pair
    return first


def nested(rows):
    (a, b), c = rows
    return a + c


def managed(opener):
    with opener() as (handle, extra):
        return handle


def starred(items):
    head, *tail = items
    return head
