def check(value, other):
    if value:
        pass

    if value: pass

    if value:
        ...

    if value:
        print("a")
    elif other:
        pass
    else:
        print("b")

    if value:
        pass
    else:
        print("c")

    if value:
        print("d")
    elif other: ...
    return value
