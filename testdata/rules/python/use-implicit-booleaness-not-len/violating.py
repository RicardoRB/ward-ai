items = []
if len(items):
    pass


def listed():
    values = [value for value in [1]]
    if len(values):
        return 1


def relisted():
    items = (x for x in [1])
    items = list(items)
    if len(items):
        return 1


shared = (x for x in [1])


def given(shared):
    if len(shared):
        return 1
