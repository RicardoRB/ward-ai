def read():
    global counter
    return counter


def read_only():
    global setting
    del local
    return setting


def drop(key):
    global cache
    del cache[key]


def unset():
    global box
    del box.setting


def load():
    global setting
    from setting import thing

    return thing
