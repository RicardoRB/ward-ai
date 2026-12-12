items = []
items.append(1)
items.extend([2, 3])
other = []
other.append(1)
print(other)
other.append(2)


def build(a, b):
    out = []
    out.append(a)
    out.insert(0, b)
    first = []
    second = []
    first.append(a)
    second.append(b)
    out.append(a, b)
    note = "out.append(a); out.append(b)"
    # out.append(a)
    # out.append(b)
    return out, first, second, note
