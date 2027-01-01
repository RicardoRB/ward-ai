doubled = [item * 2 for item in items]
copy = []
for item in items:
    copy.append(item)
many = []
for item in items:
    many.append(item * 2)
    print(item)
for item in items:
    if item:
        many.append(item)
    else:
        print(item)
# for item in items: doubled.append(item * 2)
TEXT = "for item in items: doubled.append(item * 2)"
groups = {}
for item in items:
    groups[item.key].append(item * 2)
for item in items:
    if item:
        groups[item.key].append(item)

class Report:
    def collect(self, other, sources):
        for source in sources:
            self.lines.append(source.title)
        for source in sources:
            other.lines.append(source.title)
        for source in sources:
            other._pending.append(source.title)
        for source in sources:
            sources_by_name.setdefault(source.kind, []).append(source.title)


def extend(rows, records):
    for record in records:
        rows.append(record.id)


def extend_or_start(records, rows=None):
    if rows is None:
        rows = []
    for record in records:
        rows.append(record.id)
    return rows


def shared(records):
    global audit_trail
    audit_trail = []
    for record in records:
        audit_trail.append(record.id)


def outer(records):
    seen = []

    def visit():
        for record in records:
            seen.append(record.id)

    visit()
    return seen


def from_call(records):
    queue = open_queue()
    for record in records:
        queue.append(record.id)


def from_either(records, fresh):
    if fresh:
        result = []
    else:
        result = open_queue()
    for record in records:
        result.append(record.id)


def started_as_none(records, ready):
    result = None
    if ready:
        result = []
    for record in records:
        result.append(record.id)


def paired(records):
    kept, dropped = [], []
    for record in records:
        kept.append(record.id)


def reused_across_passes(batches, records):
    result = []
    for batch in batches:
        for record in records:
            result.append(record.id)
        result = batch.sink()


def held_by_context(records):
    with open_queue() as queue:
        for record in records:
            queue.append(record.id)


def member_of_pair(records):
    for bucket in make_buckets():
        for record in records:
            bucket.append(record.id)


def read_by_the_item_of_a_with(records):
    result = []
    for record in records:
        result.append(record.id)
    with open_report(record) as report:
        report.write(result)


def read_in_the_body_of_a_with(records):
    result = []
    for record in records:
        result.append(record.id)
    with open_report() as report:
        report.write(result, record)


def read_after_a_with(records):
    result = []
    for record in records:
        result.append(record.id)
    with open_report() as report:
        report.write(result)
    return record
