def one(path):
    try:
        data = read(path)
    except OSError:
        return None
    else:
        return data


def two(path):
    try:
        return read(path)
    except OSError:
        return None


def three(path):
    try:
        check(path)
        return read(path)
    except OSError:
        return None


def four(path):
    try:
        data = read(path)
        print("return data")  # return data
    except OSError:
        return None
    return data


def five(path):
    try:
        check(path)
        return 1
    finally:
        done()
