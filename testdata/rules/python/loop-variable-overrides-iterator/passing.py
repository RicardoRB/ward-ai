for x in y:
    print(x)


def visit(rec=None):
    return [1, 2, 3]


def walk():
    for x in visit(rec=lambda x: x > 1):
        print(x)
