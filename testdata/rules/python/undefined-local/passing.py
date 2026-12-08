x = 1
def f():
    x = 2
    print(x)


def first(items):
    return (
        head
        if isinstance((head := items[0]), tuple)
        else [head]
    )
