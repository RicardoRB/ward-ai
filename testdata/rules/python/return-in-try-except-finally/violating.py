def one():
    try:
        return 1
    except ValueError:
        return 2
    finally:
        return 3


def two():
    try:
        compute()
    except ValueError:
        return 2
    finally:
        return 3


def three():
    try:
        return 1
    finally:
        return 3
