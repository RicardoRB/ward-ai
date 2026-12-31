def check(value, message):
    if value < 0:
        raise ValueError("negative")
    if value > 9:
        raise ValueError(message)
    if value > 8:
        raise ValueError
    note = 'raise ValueError("the value must not be negative")'
    # raise ValueError("the value must not be negative")
    return note


def missing():
    raise NotImplementedError("this part is not written yet")
