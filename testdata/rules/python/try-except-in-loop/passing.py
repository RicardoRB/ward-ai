def read(items):
    try:
        for item in items:
            use(item)
    except ValueError:
        pass
    try:
        use(items)
    except ValueError:
        pass
    for item in items:
        try:
            use(item)
        finally:
            done()
    # for item in items: try: use(item) except ValueError: pass
    _text = "for item in items: try: use(item) except ValueError: pass"

def read_on(items):
    for item in items:
        try:
            use(item)
        except ValueError:
            continue
    while items:
        try:
            use(items.pop())
        except:
            pass


def carry_on(items):
    for item in items:
        try:
            use(item)
        except ValueError:
            pass
    for item in items:
        try:
            value = read(item)
        except KeyError:
            value = None
    for item in items:
        try:
            use(item)
        except ValueError:
            if item:
                raise
    for item in items:
        try:
            use(item)
        except ValueError:
            break
        except KeyError:
            continue
    for item in items:
        try:
            use(item)
        except ValueError:
            for other in item:
                break
    for item in items:
        def one():
            try:
                use(item)
            except ValueError:
                raise
