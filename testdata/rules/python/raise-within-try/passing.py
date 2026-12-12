def a(x):
    try:
        run(x)
    except ValueError:
        raise
    try:
        run(x)
    except ValueError:
        raise RuntimeError("failed")
    try:
        raise ValueError("x")
    finally:
        cleanup()
    try:
        def inner():
            raise ValueError("x")
        run(inner)
    except ValueError:
        recover()

# try raise ValueError
text = "try raise ValueError"


def b(x):
    try:
        raise TransportError("x")
    except ValidationError:
        recover()
    try:
        raise KeyError("k")
    except (ValueError, TypeError):
        recover()
