def f():
    raise ValueError()


def g():
    raise Failure() from cause
