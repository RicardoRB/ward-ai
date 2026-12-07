def f(flag):
    if flag:
        return 1
    return 2


def matching(flag):
    try:
        int(flag)
    except ValueError:
        return False
    else:
        return True
