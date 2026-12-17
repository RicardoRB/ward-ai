def a(x):
    if x:
        raise ValueError("x")
    else:
        run()


def b(x):
    if x:
        raise ValueError("x")
    elif x > 1:
        raise ValueError("x")
    else:
        run()
