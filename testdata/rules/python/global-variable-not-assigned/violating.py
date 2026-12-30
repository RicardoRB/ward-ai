def read():
    global counter
    return counter


def read_only():
    global setting
    del local
    return setting
