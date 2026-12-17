doubled = [item * 2 for item in items]
copy = []
for item in items:
    copy.append(item)
many = []
for item in items:
    many.append(item * 2)
    print(item)
for item in items:
    if item:
        many.append(item)
    else:
        print(item)
# for item in items: doubled.append(item * 2)
TEXT = "for item in items: doubled.append(item * 2)"
groups = {}
for item in items:
    groups[item.key].append(item * 2)
for item in items:
    if item:
        groups[item.key].append(item)
