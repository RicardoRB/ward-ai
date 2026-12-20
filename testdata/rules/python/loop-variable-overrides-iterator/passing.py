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


def live(states):
    for s in [s for s in states if s.live]:
        print(s)


def live_generator(states):
    for s in (s for s in states if s.live):
        print(s)


def live_set(states):
    for s in {s for s in states}:
        print(s)


def live_dict(states):
    for s in {s: 1 for s in states}:
        print(s)


def nested_comprehension(rows):
    for cell in [cell for row in rows for cell in row]:
        print(cell)


def own_scope_in_the_condition(items, limit):
    for item in [item for item in items if item < limit]:
        print(item)
