def two(a, b):
    if a:
        pass
    if b:
        pass


def chain(a, b):
    if a:
        pass
    elif b:
        pass
    else:
        pass


def cleanup(a):
    try:
        pass
    except ValueError:
        pass
    finally:
        pass
    while a:
        pass


def outer(a):
    def inner(b, c):
        if b:
            pass
        if c:
            pass

    return inner


def wildcard(a):
    match a:
        case 1:
            pass
        case _:
            pass
