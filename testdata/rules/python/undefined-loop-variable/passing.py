def condition_of_a_comprehension(xs, ys, find, use):
    for hit in ys:
        print(hit)
    if any(x for x in xs if (hit := find(x))):
        use(hit)


def condition_of_a_list_comprehension(xs, ys, find, use):
    for hit in ys:
        print(hit)
    names = [x for x in xs if (hit := find(x))]
    use(names, hit)


def later_iterable_of_a_comprehension(xs, ys, find, use):
    for hit in ys:
        print(hit)
    pairs = [y for x in xs for y in (hit := find(x))]
    use(pairs, hit)


def element_of_a_generator(xs, ys, find, use):
    for hit in ys:
        print(hit)
    if any((hit := find(x)) for x in xs):
        use(hit)


def first_iterable_of_a_comprehension(xs, ys, find, use):
    for hit in ys:
        print(hit)
    pairs = [x for x in (hit := find(xs))]
    use(pairs, hit)


def walrus_in_a_generator_then_loop(xs, ys, find, use):
    if any((hit := find(x)) for x in xs):
        use(hit)
    for hit in ys:
        print(hit)


def walrus_in_a_condition_then_loop(ys, find, use):
    if (hit := find()):
        use(hit)
    for hit in ys:
        print(hit)


def element_after_the_condition_that_binds_it(xs, ys, find):
    for hit in ys:
        print(hit)
    return [hit for x in xs if (hit := find(x))]


def walrus_in_a_nested_comprehension(xs, ys, find, use):
    for hit in ys:
        print(hit)
    if any(any(y for y in x if (hit := find(y))) for x in xs):
        use(hit)
