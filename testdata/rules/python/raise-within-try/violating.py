def a(x):
    try:
        if not x:
            raise ValueError("empty")
        run(x)
    except ValueError:
        recover()
    try:
        raise KeyError("k")
    except LookupError:
        recover()
