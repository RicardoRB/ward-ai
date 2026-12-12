def pick(value):
    if value == 1:
        return 1
    if value == 2:
        return 2
    if value == 3:
        return 3
    if value == 4:
        return 4
    if value == 5:
        return 5
    return 0


def nested(value):
    def inner():
        if value == 1:
            return 1
        if value == 2:
            return 2
        if value == 3:
            return 3
        if value == 4:
            return 4
    return inner


# return 1 return 2 return 3 return 4 return 5 return 6 return 7
TEXT = "return 1 return 2 return 3 return 4 return 5 return 6 return 7"
