def one():
    try:
        return 1
    except ValueError:
        return 2
    finally:
        cleanup()


def two():
    try:
        compute()
    finally:
        return 3


def three():
    try:
        compute()
    except ValueError:
        return 2


def four():
    try:
        return 1
    except ValueError:
        pass
    finally:
        print("return 1")  # return in finally


def five():
    try:
        return 1
    finally:
        def inner():
            return 2
        inner()
