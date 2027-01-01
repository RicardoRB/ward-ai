"""Copying loops whose variable is wanted afterwards."""


def last_item(items):
    out = []
    for item in items:
        out.append(item)
    return out, item


def next_pass(groups):
    entry = None
    for group in groups:
        print(entry)
        out = []
        for entry in group:
            out.append(entry)
        yield out


copied = []
for row in ROWS:
    copied.append(row)


def final_row():
    return row
