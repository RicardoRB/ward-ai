mapping = {}
for key, value in pairs:
    mapping[key] = value
for key in keys:
    if key:
        mapping[key] = 1
headers = {}
for key, value in spec.headers.items():
    headers[key] = value


def in_function(entries):
    table = dict()
    for key, value in entries:
        table[key] = value
    return table


def annotated(entries):
    table: dict[str, int] = {"a": 1}
    for key, value in entries:
        table[key] = value
    return table


def merged_base(entries, defaults):
    table = {**defaults}
    for key, value in entries:
        table[key] = value
    return table


def keyed(entries):
    table = dict(start=1)
    for key, value in entries:
        table[key] = value
    return table


def in_loop(groups):
    table = {}
    for group in groups:
        for key, value in group:
            table[key] = value
    return table
