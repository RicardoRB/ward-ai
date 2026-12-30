def check(value):
    if value < 0:
        raise ValueError("the value must not be negative")
    if value > 9:
        raise errors.LimitError("too large for this table", value)


def refused():
    raise RuntimeError("this part is not written yet")
