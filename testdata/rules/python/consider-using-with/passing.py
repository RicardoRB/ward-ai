with open('a.txt') as f:
    pass


def g():
    return open('b')


def chosen(flag, path):
    handle = open(path) if flag else open(path + ".bak")
    with handle:
        return handle.read()


def branched(flag, path):
    if flag:
        handle = open(path)
    else:
        handle = open(path + ".bak")
    with handle:
        return handle.read()


def noted(path):
    handle = open(path)

    def note():
        return 1

    with handle:
        return handle.read() + str(note())


def prepared(path):
    stream = open(path)
    size = 10
    name, label = path, "x"
    with stream:
        return stream.read(size)


def chosen(path, short):
    if short:
        stream = open(path)
    else:
        log(stream=path)
        stream = open(path + ".long")
    with stream:
        return stream.read()


def guarded(path):
    try:
        stream = open(path)
    except OSError:
        return None
    with stream:
        return stream.read()


def numbered(path):
    handle = open(path)
    left, right = 1, 2
    with handle:
        return handle.read()
