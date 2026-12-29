"""Loops that a dictionary comprehension could not replace."""


# the key, the value or the condition reads the dictionary being filled
def running_totals(labels):
    totals = {}
    for label, amount in labels:
        totals[label] = totals.get(label, 0) + amount
    return totals


def numbered(labels):
    positions = {}
    for label in labels:
        positions[label] = len(positions)
    return positions


def first_seen(labels):
    seen = {}
    for label in labels:
        if label not in seen:
            seen[label] = label.upper()
    return seen


def key_from_size(labels):
    by_slot = {}
    for label in labels:
        by_slot[label, len(by_slot)] = label
    return by_slot


def inside_lambda(labels):
    table = {}
    for label in labels:
        table[label] = sorted(labels, key=lambda other: table.get(other, 0))
    return table


def inside_comprehension(labels):
    table = {}
    for label in labels:
        table[label] = [other for other in labels if other in table]
    return table


def inside_text(labels):
    table = {}
    for label in labels:
        table[label] = f"{label} after {len(table)}"
    return table


def through_a_helper(labels, unique):
    table = {}
    for label in labels:
        table[label] = unique(table, label)
    return table


def walks_its_own_keys(extra):
    table = {"first": 1}
    for label in list(table) + extra:
        table[label] = 0
    return table


# the dictionary is reached through another name
def through_local_function(labels):
    table = {}

    def free(label):
        return label not in table

    for label in labels:
        if free(label):
            table[label] = 1
    return table


def through_bound_method(labels):
    table = {}
    lookup = table.get
    for label in labels:
        table[label] = lookup(label, 0) + 1
    return table


# forms that a comprehension cannot hold, or where they mean something else
def yielding(labels):
    table = {}
    for label in labels:
        table[label] = yield label
    return table


def yielding_from(labels):
    table = {}
    for label in labels:
        table[label] = yield from label
    return table


def yielding_key(labels):
    table = {}
    for label in labels:
        table[(yield label)] = label
    return table


def walrus_in_iterable(load):
    table = {}
    for label in (labels := load()):
        table[label] = 1
    return table, labels


def walrus_over_loop_name(labels):
    table = {}
    for label in labels:
        table[label] = (label := label.strip()) + "!"
    return table


class Child(Base):
    def fields(self, names):
        table = {}
        for name in names:
            table[name] = super().field(name)
        return table

    def snapshot(self, names):
        table = {}
        for name in names:
            table[name] = locals()
        return table


# a class body: its names are not visible inside a comprehension
class Palette:
    prefix = "tone-"
    tones = {}
    for tone in TONES:
        tones[tone] = prefix + tone


class Matrix:
    cells = {}
    for row in ROWS:
        for column in COLUMNS:
            cells[column] = row


class Registry:
    def normalise(name):
        return name.lower()

    lookup = {}
    for name in NAMES:
        if name:
            lookup[name] = normalise(name)


class Codes:
    import string

    digits = {}
    try:
        for letter in LETTERS:
            digits[letter] = string.digits
    except ValueError:
        pass


class Limits:
    with open_settings() as settings:
        floor = {}
        for key in KEYS:
            floor[key] = settings[key]


class Walrus:
    sizes = {}
    for word in WORDS:
        sizes[word] = (size := len(word)) * size


# the loop variable is still wanted after the loop
def last_label(labels):
    table = {}
    for label in labels:
        table[label] = 1
    return table, label


def augmented_after(pairs):
    table = {}
    for key, total in pairs:
        table[key] = total
    total += 1
    return table, total


def rebinds_from_itself(labels):
    table = {}
    for label in labels:
        table[label] = 1
    label = label.title()
    return table, label


def deleted_after(labels):
    table = {}
    for label in labels:
        table[label] = 1
    del label
    return table


def after_a_later_loop(labels, others):
    table = {}
    for label in labels:
        table[label] = 1
    for label in others:
        print(label)
    return table, label


def bound_in_one_branch(labels, reset):
    table = {}
    for label in labels:
        table[label] = 1
    if reset:
        label = None
    return table, label


def next_pass(groups):
    label = None
    for group in groups:
        print(label)
        table = {}
        for label in group:
            table[label] = 1
        yield table


def in_handler(labels):
    table = {}
    try:
        for label in labels:
            table[label] = int(label)
        label = None
    except ValueError:
        print(label)
    return table


def in_finally(labels):
    table = {}
    try:
        for label in labels:
            table[label] = 1
    finally:
        print(label)


def read_by_closure(labels):
    table = {}
    for label in labels:
        table[label] = 1

    def describe():
        return label

    return table, describe


def shared_counter(labels):
    global current_label
    table = {}
    for current_label in labels:
        table[current_label] = 1
    return table


module_table = {}
for module_key in MODULE_KEYS:
    module_table[module_key] = 1


def report():
    return module_key
