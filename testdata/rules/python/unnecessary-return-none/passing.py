def value():
    return 1


def maybe(flag):
    if flag:
        return None
    return 2


def bare():
    return


def generator():
    yield 1
    return None


# return None inside a comment
TEXT = "return None"
