def uses_enumerate(items):
    for index, item in enumerate(items):
        print(index, item)


def step_two(items):
    index = 0
    for item in items:
        index += 2


def reset(items):
    index = 0
    for item in items:
        index += 1
        index = 0


def conditional(items):
    index = 0
    for item in items:
        if item:
            index += 1


def unset(items, index):
    for item in items:
        index += 1


def text():
    # index += 1
    return "index += 1"
