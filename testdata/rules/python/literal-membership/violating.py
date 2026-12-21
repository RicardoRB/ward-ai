def check(value):
    if value in [1, 2, 3]:
        return 1
    if value not in ("a", "b"):
        return 2
    return value in [None, True]


def wrapped(first_long_name, second):
    return (
        first_long_name
        and second
        in [1, 2, 3]
    )
