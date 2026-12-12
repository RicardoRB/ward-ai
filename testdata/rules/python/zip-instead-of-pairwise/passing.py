def gaps(values, other):
    a = zip(values, values[2:])
    b = zip(values, other[1:])
    c = zip(values[1:], values)
    d = zip(values, values[1:], other)
    e = zip(values, values[:-1])
    f = "zip(values, values[1:])"
    # zip(values, values[1:])
    return a, b, c, d, e, f
