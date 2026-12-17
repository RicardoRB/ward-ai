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
