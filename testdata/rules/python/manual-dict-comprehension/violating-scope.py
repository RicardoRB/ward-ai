"""Loops that a dictionary comprehension replaces."""


def upper(labels):
    out = {}
    for label in labels:
        out[label] = label.upper()
    return out


async def awaited(labels, fetch):
    out = {}
    for label in labels:
        out[label] = await fetch(label)
    return out


class Sizes:
    sizes = {}
    for word in WORDS:
        sizes[word] = len(word)

    limit = 3
    short = {}
    for word in WORDS[:limit]:
        short[word] = word


def rebound_by_later_loop(labels, others):
    out = {}
    for label in labels:
        out[label] = 1
    for label in others:
        print(label)
    return out


def rebound_by_assignment(labels):
    out = {}
    for label in labels:
        out[label] = 1
    label = "done"
    return out, label


def name_used_otherwise(labels, record):
    out = {}
    for label in labels:
        out[label] = record.out
    record.save(label="x")
    print(record.label, [label for label in out])
    return out, lambda label: label


def rebound_on_each_path(labels, flag):
    out = {}
    for label in labels:
        out[label] = 1
    if flag:
        label = "yes"
    else:
        label = "no"
    return out, label


def rebound_each_pass(groups):
    for group in groups:
        out = {}
        for label in group:
            out[label] = 1
        yield out


def helper_that_reads_nothing(labels):
    out = {}

    def scaled(label):
        return label * 2

    for label in labels:
        out[label] = scaled(label)
    return out


def local_of_same_name(labels):
    def build(x):
        out = {}
        out[x] = x
        return out

    out = {}
    for label in labels:
        out[label] = build(label)
    return out


def parameter_of_same_name(labels):
    def size(out):
        return len(out)

    out = {}
    for label in labels:
        out[label] = size(label)
    return out


def element_is_no_alias(labels):
    out = {"first": 1}
    first = out["first"]
    other = out.get("first")
    for label in labels:
        out[label] = first + other
    return out


def alias_name_bound_elsewhere(labels):
    out = {}

    def keep():
        view = out
        return view

    view = len(labels)
    for label in labels:
        out[label] = view
    return out, keep


def alias_of_another_dict(labels):
    def keep():
        out = {}
        kept = out
        return kept

    kept = 2
    out = {}
    for label in labels:
        out[label] = kept
    return out, keep
