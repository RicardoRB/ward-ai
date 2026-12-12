def short(code):
    if code == "a":
        return "alpha"
    elif code == "b":
        return "beta"
    return None


def mixed(code, other):
    if code == "a":
        return "alpha"
    elif other == "b":
        return "beta"
    elif code == "c":
        return "gamma"


def computed(code):
    if code == "a":
        return compute()
    elif code == "b":
        return "beta"
    elif code == "c":
        return "gamma"


def repeated(code):
    if code == "a":
        return 1
    elif code == "a":
        return 2
    elif code == "c":
        return 3


# if code == "a": return 1
text = "if code == 'a': return 1"
