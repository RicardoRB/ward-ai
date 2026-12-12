def stop(limit):
    for value in range(limit):
        yield value
    return


def nothing(limit):
    yield limit
    return None


def plain(limit):
    return limit


def outer(limit):
    def inner():
        return limit

    yield inner


async def stream(limit):
    yield limit
    return


note = "def f():\n    yield 1\n    return 2"
# return 2
