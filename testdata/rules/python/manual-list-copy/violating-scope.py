"""Copying loops that list() replaces."""


def plain(items, record):
    out = []
    for item in items:
        out.append(item)
    record.item = 1
    return out


class Copies:
    out = []
    for item in ITEMS:
        out.append(item)


def rebound(items, others):
    out = []
    for item in items:
        out.append(item)
    for item in others:
        print(item)
    return out
