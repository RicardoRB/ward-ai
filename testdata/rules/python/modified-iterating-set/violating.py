s = {1}
for x in s:
    s.add(x)


def grow(source):
    seen = set(source)
    for item in seen:
        seen.discard(item)
