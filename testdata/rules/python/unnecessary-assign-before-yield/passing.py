def numbers(items):
    for item in items:
        value = item * 2
        yield value
        print(value)


def direct(items):
    for item in items:
        yield item * 2


def other(items):
    value = 1
    yield items
    # value = 2
    text = "value"
    return text


def nonlocal_target():
    result = 1

    def inner():
        nonlocal result
        result = 2
        yield result

    return inner
