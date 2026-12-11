import io


def read(path):
    with open(path) as handle:
        return handle.read()


async def other(path):
    return io.open
