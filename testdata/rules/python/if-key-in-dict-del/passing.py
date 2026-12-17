def drop(cache, key, other):
    cache.pop(key, None)
    if key in cache:
        del cache[other]
    if key in cache:
        del cache[key]
        cache.clear()
    if key in cache:
        del cache[key]
    else:
        print(key)
    # if key in cache: del cache[key]
    _text = "if key in cache: del cache[key]"
