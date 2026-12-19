def f(x, y):
    if x:
        return (i for i in y)
    if (n := len(x)) > 1:
        return 2
    if (x and
            y):
        return ()
    if not (x):
        return (y).real
    return x

# if (x): return (y)
TEXT = "if (x): return (y)"
