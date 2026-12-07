def f(flag):
    if flag:
        return 1


def partial(flag):
    try:
        int(flag)
    except ValueError:
        return False
