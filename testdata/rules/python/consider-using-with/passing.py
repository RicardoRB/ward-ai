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
