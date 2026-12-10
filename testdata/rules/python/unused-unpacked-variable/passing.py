def both(pair):
    first, second = pair
    return first + second


def ignored(pair):
    first, _second = pair
    return first


def plain(pair):
    value = pair
    return 1


def loops(rows):
    for key, value in rows:
        print(key)


def module_level(pair):
    return pair


left, right = (1, 2)
