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
