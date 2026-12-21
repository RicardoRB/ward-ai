def run(options, key):
    if options.get(key, False):
        return 1
    while options.get("retry", 0):
        options.pop("retry")
    if options.get(key, None):
        return 2
    if options.get(key, ""):
        return 3
    if options.get(key, 0):
        return 4
