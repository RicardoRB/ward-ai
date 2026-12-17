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
