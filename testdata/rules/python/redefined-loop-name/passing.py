def run(items):
    for item in items:
        value = item.strip()
        print(value)
    for item in items:
        item.name = "x"
    for item in items:
        pass
    item = 1
    # for item in items: item = 1
    _text = "for item in items: item = 1"
