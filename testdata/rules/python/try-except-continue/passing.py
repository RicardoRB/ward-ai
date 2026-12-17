for x in y:
    try:
        f()
    except ValueError:
        log()
        continue
for x in y:
    try:
        f()
    except KeyError:
        continue
