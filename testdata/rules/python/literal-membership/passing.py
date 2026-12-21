def check(value, other):
    if value in {1, 2, 3}:
        return 1
    if value in [other, 2]:
        return 2
    if value in other:
        return 4
    if value == [1, 2]:
        return 5
    if value in [x for x in other]:
        return 6
    note = "value in [1, 2, 3]"
    # value in [1, 2, 3]
    return note


def multi_line(value, other):
    return (
        value
        in other
    )


def chained(value):
    return 0 < value in [1, 2, 3]
