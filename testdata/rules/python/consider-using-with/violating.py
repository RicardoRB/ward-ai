f = open('a.txt')


def elsewhere(path, other):
    handle = open(path)
    with other:
        return handle.read()


def reused(first, second):
    stream = open(first)
    stream.read()
    stream = open(second)
    with stream:
        return stream.read()


def reopened(lock, path):
    with lock:
        pass
    lock = open(path)
    return lock.read()


def wrapped(path):
    data = load(open(path))
    with data:
        return data


def sometimes(path, wanted):
    stream = open(path)
    if wanted:
        with stream:
            return stream.read()
    return None


def called(path):
    stream = open(path)
    prepare()
    with stream:
        return stream.read()


async def awaited(path):
    stream = open(path)
    await ready
    with stream:
        return stream.read()


def raised(path, wanted):
    stream = open(path)
    if not wanted:
        raise ValueError
    with stream:
        return stream.read()


def unpacked(path, pair):
    handle = open(path)
    left, right = pair
    with handle:
        return handle.read()
