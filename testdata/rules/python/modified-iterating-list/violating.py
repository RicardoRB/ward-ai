xs = [1]
for x in xs:
    xs.append(x)


def prune(values):
    pending = list(values)
    for p in pending:
        if p:
            pending.remove(p)
        print(p)


def narrow(values):
    kept = [v for v in values]
    for k in kept:
        for other in values:
            if other:
                kept.remove(k)
                break
