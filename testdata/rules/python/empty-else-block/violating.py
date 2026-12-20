def check(value, items):
    if value:
        print("a")
    else:
        pass

    if value:
        print("b")
    elif items:
        print("c")
    else: ...

    for item in items:
        print(item)
    else:
        pass

    while value:
        value -= 1
    else:
        ...

    try:
        print(value)
    except ValueError:
        print("d")
    else:
        pass
