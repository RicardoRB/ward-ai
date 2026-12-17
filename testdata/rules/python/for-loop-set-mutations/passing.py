seen = set()
seen.update(names)
for name in names:
    seen.add(name.lower())
for name in names:
    if name:
        seen.add(name)
for name in names:
    seen.add(name)
    print(name)
for name in names:
    seen.add(name)
else:
    print("done")
# for name in names: seen.add(name)
TEXT = "for name in names: seen.add(name)"
