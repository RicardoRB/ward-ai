def has(cache, key, other):
    if cache.get(key):
        return 1
    if key in cache and cache[other]:
        return 2
    if key in cache and cache[key] > 1:
        return 3
    if key in cache or cache[key]:
        return 4
    # key in cache and cache[key]
    _text = "key in cache and cache[key]"
