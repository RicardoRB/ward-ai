def load(path):
    with open(path) as handle:
        data = handle.read()
    return data


def load_again(path):
    with open(path, "rb") as handle:
        return handle.read()
