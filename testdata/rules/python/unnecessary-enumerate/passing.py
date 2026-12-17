def run(items):
    for index, item in enumerate(items):
        print(index, item)
    for item in items:
        print(item)
    for _, _ in zip(items, items):
        print(1)
    for key, _ in items.items():
        print(key)
    text = "for index, _ in enumerate(items):"
    # for index, _ in enumerate(items):
    return text
