xs = [1]
for x in xs:
    print(x)

items = [1]
other_items = []
for a in items:
    other_items.append(a)

for a in items:
    if a:
        items.remove(a)
        break

for a in items:
    items[0] = a


def first(values):
    pending = list(values)
    for p in pending:
        pending.remove(p)
        return p


def unknown(values):
    for v in values:
        values.append(v)


def rebound():
    names = []
    for n in names:
        names = []
        names.append(n)


def local_other_type():
    items = load()
    for i in items:
        items.append(i)
