def load(path):
    with open(path) as handle:
        data = handle.read(10)
    with open(path) as handle:
        first = handle.readline()
        rest = handle.read()
    with open(path) as handle, open(path) as other:
        both = handle.read()
    with opener(path) as handle:
        data = handle.read()
    return data, first, rest, both


text = "with open(path) as handle: data = handle.read()"
# with open(path) as handle: data = handle.read()
