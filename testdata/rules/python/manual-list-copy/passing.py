copy = list(items)
more = []
for item in items:
    more.append(item * 2)
for item in items:
    if item:
        more.append(item)
for item in items:
    more.append(item)
    print(item)
# for item in items: copy.append(item)
TEXT = "for item in items: copy.append(item)"
