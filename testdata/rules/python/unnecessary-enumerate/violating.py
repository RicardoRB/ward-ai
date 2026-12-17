def run(items):
    for index, _ in enumerate(items):
        print(index)
    for _, item in enumerate(items):
        print(item)
    for position, _unused in enumerate(items, 1):
        print(position)
