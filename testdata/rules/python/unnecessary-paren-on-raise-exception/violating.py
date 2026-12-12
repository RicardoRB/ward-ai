def f():
    raise ValueError()


def g():
    raise KeyError() from cause
