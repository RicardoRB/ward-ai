def label(first, last, parts):
    a = "-".join(parts)
    b = "-".join([first])
    c = "-".join([item for item in parts])
    d = "-".join([first, *parts])
    e = "-".join(first for first in parts)
    f = "-".join(["-".join(parts), last][:1])
    g = 'x'.join if first else None
    note = '"-".join([first, last])'
    # "-".join([first, last])
    return a, b, c, d, e, f, g, note


def pair(first, second):
    return b":".join((first, second)), rb"-".join([first, second])
    h = "".join([f"{first}", f"/{last}" if last else ""])
