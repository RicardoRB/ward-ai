def check(value):
    if value in [1, 2, 3]:
        return 1
    if value not in ("a", "b"):
        return 2
    return value in [None, True]
