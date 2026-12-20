for x in x:
    print(x)


def nested(path):
    for path in sorted(path.glob("*.md")):
        print(path)


def comprehension_over_the_variable(x):
    for x in [y for y in x]:
        print(x)


def comprehension_reads_the_variable(rows, row):
    for row in [cell for cell in rows if cell == row]:
        print(row)


def call_in_the_iterable(x):
    for x in f(x):
        print(x)
