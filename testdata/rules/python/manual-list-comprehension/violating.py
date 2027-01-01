doubled = []
for item in items:
    doubled.append(item * 2)
positive = []
for item in items:
    if item > 0:
        positive.append(item)


def in_function(records):
    result = []
    for record in records:
        result.append(record.id)
    return result


def annotated(records):
    result: list[int] = []
    for record in records:
        result.append(record.id)
    return sorted(result)


def seeded(records):
    result = [0]
    for record in records:
        result.append(record.id)
    result = sorted(result)
    return result


def builtin_list(records):
    result = list()
    for record in records:
        result.append(record.id)
    return result


def before_outer_loop(groups):
    result = []
    for group in groups:
        for record in group:
            result.append(record.id)
    return result


def in_enclosing_block(records, wanted):
    if wanted:
        result = []
        for record in records:
            result.append(record.id)
        return result


def either_branch(records, wanted):
    if wanted:
        result = [wanted]
    else:
        result = []
    for record in records:
        result.append(record.id)
    return result


def own_list(records):
    result = load()

    def visit():
        result = []
        for record in records:
            result.append(record.id)
        return result

    return result, visit


class Catalog:
    names = []
    for entry in ENTRIES:
        names.append(entry.title)


def fresh_each_pass(groups):
    for group in groups:
        result = []
        for record in group:
            result.append(record.id)
        result = tuple(result)
        yield result


def bound_again_by_a_with(records):
    result = []
    for record in records:
        result.append(record.id)
    with open_record(result) as record:
        record.write()
    return record


def bound_again_in_a_with(records):
    result = []
    for record in records:
        result.append(record.id)
    with open_report() as report:
        record = report.write(result)
    return record
