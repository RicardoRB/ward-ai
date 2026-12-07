def f(a, b):
    return a


f(1)


def make(factory):
    f = factory()
    return f


def other():
    return f(1)
