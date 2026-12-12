def first(items):
    if not items:
        return None
    return items[0]


def stop(flag):
    if flag:
        return
    print("running")


def counter():
    yield 1
    return


# return inside a comment
TEXT = "return"
