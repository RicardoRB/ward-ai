max(1, max(2, value))
min(min(a, b), limit)

first = min(min(a, b, key=len), c, key=len)


def attributed(a, b, c):
    return max(a, max(b, c)).real
