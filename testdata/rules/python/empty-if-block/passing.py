def check(value, other):
    if value:
        print("a")
    elif other:
        print("b")

    for item in value:
        pass

    while other:
        ...

    with value:
        pass

    try:
        pass
    except ValueError:
        pass

    if value:
        # a comment is not a statement, the branch still has this call
        print("c")

    text = "if value: pass"
    # if value: pass
    return text


class Marker:
    ...


def stub(value):
    ...


class Protocolish:
    def method(self):
        pass
