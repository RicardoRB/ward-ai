def run(items, flag):
    if flag:
        print(1)
    else:
        print(2)
    for item in items:
        print(item)
    else:
        print(3)
    if flag:
        pass
    try:
        print(1)
    except ValueError:
        pass
    else:
        print(4)
    text = "else: pass"
    # else: pass
    return text
