def check(value, items):
    if value:
        print("a")
    else:
        print("b")

    if value:
        print("a")
    elif items:
        print("c")

    for item in items:
        print(item)
    else:
        print("done")

    try:
        print(value)
    except ValueError:
        pass
    finally:
        pass

    label = "else: pass"
    # else: pass
    return label if value else None
