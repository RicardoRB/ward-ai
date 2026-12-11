def has(cache, key):
    if key in cache and cache[key]:
        return 1
    return "x" in cache and cache["x"]
