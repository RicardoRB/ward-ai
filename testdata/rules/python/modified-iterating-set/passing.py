s = {1}
for x in s:
    print(x)

more = set()
for x in s:
    more.add(x)

for x in s:
    s.discard(x)
    raise ValueError(x)
