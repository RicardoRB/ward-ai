"""Loops that a list comprehension could not replace."""


# the value or the condition reads the list being filled
def unique(values):
    out = []
    for value in values:
        if value not in out:
            out.append(value)
    return out


def offset(values):
    out = []
    for value in values:
        out.append(len(out) + value)
    return out


def helped(values, helper):
    out = []
    for value in values:
        out.append(helper(out, value))
    return out


def lazily(values):
    out = []
    for value in values:
        out.append(lambda: out[0] + value)
    return out


def nested(values):
    out = []
    for value in values:
        out.append(sum(item for item in out) + value)
    return out


def described(values):
    out = []
    for value in values:
        out.append(f"{value} of {len(out)}")
    return out


def doubles_itself(extra):
    out = [1]
    for value in [*extra, *out]:
        out.append(value * 2)
    return out


# the list is reached through another name
def through_local_function(values):
    out = []

    def missing(value):
        return value not in out

    for value in values:
        if missing(value):
            out.append(value)
    return out


def through_lambda(values):
    out = []
    size = lambda: len(out)
    for value in values:
        out.append(size() + value)
    return out


def through_alias(values):
    out = []
    view = out
    for value in values:
        if value not in view:
            out.append(value)
    return out


def through_bound_method(values):
    out = []
    count = out.count
    for value in values:
        out.append(count(value))
    return out


# forms that a comprehension cannot hold, or where they mean something else
def yielding(values):
    out = []
    for value in values:
        out.append((yield value))
    return out


def spread(groups):
    out = []
    for group in groups:
        out.append(*group)
    return out


def walrus_binds_list(values):
    out = []
    for value in values:
        out.append((out := value))
    return out


def walrus_in_iterable(load):
    out = []
    for value in (batch := load()):
        out.append(value * 2)
    return out, batch


class Child(Base):
    def fields(self, names):
        out = []
        for name in names:
            out.append(super().field(name))
        return out

    def listing(self, names):
        out = []
        for name in names:
            out.append(dir())
        return out


# a class body: its names are not visible inside a comprehension
class Scaled:
    factor = 3
    items = []
    for value in VALUES:
        items.append(value * factor)


class Filtered:
    allowed = {"a"}
    items = []
    for value in VALUES:
        if value in allowed:
            items.append(value)


class Grid:
    cells = []
    for row in ROWS:
        for column in COLUMNS:
            cells.append((row, column))


class Built:
    class Unit:
        pass

    units = []
    for name in NAMES:
        units.append(Unit(name))


# the loop variable is still wanted after the loop
def last_value(values):
    out = []
    for value in values:
        out.append(value * 2)
    return out, value


def passed_on(values):
    out = []
    for value in values:
        out.append(value * 2)
    value = finish(value)
    return out, value


def in_later_loop_header(values):
    out = []
    for value in values:
        out.append(value * 2)
    for value in value.children:
        print(value)
    return out


def in_loop_else(values, others):
    out = []
    for value in values:
        out.append(value * 2)
    for value in others:
        pass
    else:
        print(value)
    return out


def next_pass(groups):
    best = None
    for group in groups:
        if best:
            print(best)
        out = []
        for best in group:
            out.append(best * 2)
        yield out


def while_test(queue):
    item = True
    while item:
        out = []
        for item in queue.take():
            out.append(item.id)
    return out


def read_in_comprehension(values):
    out = []
    for value in values:
        out.append(value * 2)
    return [value + other for other in out]


def outward(values):
    last = None

    def collect():
        nonlocal last
        out = []
        for last in values:
            out.append(last * 2)
        return out

    return collect


rows = []
for record in RECORDS:
    rows.append(record.id)


def describe():
    return record
