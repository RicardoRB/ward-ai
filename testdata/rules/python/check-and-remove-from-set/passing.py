def forget(seen, item, other):
    seen.discard(item)
    if item in seen:
        seen.remove(other)
    if item in seen:
        seen.remove(item)
        print(item)
    if item in seen:
        seen.remove(item)
    else:
        print(item)
    # if item in seen: seen.remove(item)
    _text = "if item in seen: seen.remove(item)"
