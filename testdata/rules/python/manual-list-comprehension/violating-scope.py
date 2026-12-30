"""Loops that a list comprehension replaces."""


async def awaited(values, fetch):
    out = []
    for value in values:
        out.append(await fetch(value))
    return out


class Table:
    items = []
    for i in SEQUENCE:
        items.append(i * 2)

    size = 3
    head = []
    for i in SEQUENCE[:size]:
        head.append(i + 1)


def attribute_of_same_name(records):
    out = []
    for record in records:
        out.append(record.out)
    return out


def keyword_of_same_name(records, build):
    out = []
    for record in records:
        out.append(build(out=record))
    return out


def rebound_by_later_loop(values, others):
    out = []
    for value in values:
        out.append(value * 2)
    for value in others:
        print(value)
    return out


def rebound_first(values):
    out = []
    for value in values:
        out.append(value * 2)
    value = 0
    return out, value


def other_names_only(values, record):
    out = []
    for value in values:
        out.append(value * 2)
    record.value = 1
    record.save(value=2)
    return out, [value for value in out], lambda value: value


def late_binding_stays(values):
    out = []
    for value in values:
        out.append(lambda: value)
    return out


rows = []
for entry in ENTRIES:
    rows.append(entry.id)


def own_entry(entry):
    return entry


def helper_that_reads_nothing(values):
    out = []
    size = len(out)

    def scaled(value):
        return value * size

    for value in values:
        out.append(scaled(value))
    return out


def local_of_same_name(rows):
    def build(x):
        out = []
        out.append(x)
        return out

    out = []
    for row in rows:
        out.append(build(row))
    return out


def parameter_of_same_name(rows):
    def size(out):
        return len(out)

    out = []
    for row in rows:
        out.append(size(row))
    return out


def element_is_no_alias(rows):
    out = [0]
    first = out[0]
    total = out.count(0)
    for row in rows:
        out.append(row + first + total)
    return out


def alias_name_bound_elsewhere(rows):
    out = []

    def other():
        view = out
        return view

    view = len(rows)
    for row in rows:
        out.append(row + view)
    return out, other


def alias_of_another_list(rows):
    def other():
        out = []
        kept = out
        return kept

    kept = 2
    out = []
    for row in rows:
        out.append(row * kept)
    return out, other
