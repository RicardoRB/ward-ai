def run(options, key):
    if options.get(key):
        return 1
    if options.get(key, True):
        return 2
    if options.get(key, 5):
        return 3
    if options.get(key, False) is None:
        return 4
    value = options.get(key, False)
    note = "if options.get(key, False):"
    # if options.get(key, False):
    return value, note


def read(item, rows, key):
    if item.get("k", "").startswith("x"):
        return 1
    while rows.get("tail", "").strip():
        rows.pop("tail")
    if item.get(key, "")[0]:
        return 2
    if item.get(key, 0).bit_length():
        return 3
    if item.get("path", False).count("/"):
        return 4
    if len(item.get(key, "")):
        return 5
    return 0
