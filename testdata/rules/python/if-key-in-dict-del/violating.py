def drop(cache, key):
    if key in cache:
        del cache[key]
    if "name" in cache: del cache["name"]
