for x in y:
    print(x)


def visit(rec=None):
    return [1, 2, 3]


def walk():
    for x in visit(rec=lambda x: x > 1):
        print(x)


def documents(root):
    for path in sorted(root.path.glob("*.md")):
        print(path)


def entries(items):
    for key in sorted(items, key=len):
        print(key)
