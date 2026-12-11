def run():
    value = 1
    a = 2
    b = 3
    c = 4
    d = 5
    return value


def overwritten_late(kind):
    model = "base"
    a = 2
    b = 3
    c = 4
    d = 5
    model = kind
    return model
