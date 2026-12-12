def read(items):
    for item in items:
        try:
            use(item)
        except ValueError:
            continue
    while items:
        try:
            use(items.pop())
        except:
            pass
