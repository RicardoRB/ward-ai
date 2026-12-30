f = open('a.txt')


def elsewhere(path, other):
    handle = open(path)
    with other:
        return handle.read()
