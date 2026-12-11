def run(items, flag):
    if flag:
        print(1)
    else:
        pass
    for item in items:
        print(item)
    else:
        pass
    while flag:
        flag = False
    else:
        pass
    try:
        print(1)
    except ValueError:
        print(2)
    else:
        pass
    finally:
        print(3)
