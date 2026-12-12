def numbers(items):
    for item in items:
        value = item * 2
        yield value


def rows(cursor):
    row = cursor.fetch()
    yield row
