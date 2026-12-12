async def lines(path):
    with open(path) as handle:
        data = handle.readline()
    yield data


def plain(path):
    with open(path) as handle:
        yield handle.readline()


async def inner(path):
    with open(path) as handle:
        def make():
            yield 1
        return make
