values = [1]
print(*values, sep="")


def build(**kw):
    return kw


def make(a, b):
    return build(items=[*a, *b], other=1)
