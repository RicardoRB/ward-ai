def one(path):
    try:
        data = read(path)
        return data
    except OSError:
        return None


def two(path):
    try:
        check(path)
        return
    except OSError:
        raise


def three(path):
    try:
        check(path)
        return 1
    except OSError:
        pass
    finally:
        done()
