def a(x):
    if not x:
        ValueError("empty")
    RuntimeError("never raised")
    OSError()
