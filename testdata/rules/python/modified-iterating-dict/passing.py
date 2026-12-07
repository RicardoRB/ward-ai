d = {"a": 1}
for k in d:
    print(k)

other_d = {}
for k in d:
    other_d.pop(k)

for k in d:
    del d[k]
    break
