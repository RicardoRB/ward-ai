x = 1
def f():
    print(x)
    x = 2


def late(items):
    value = head if items else None
    head = items[0]
    return value, head
