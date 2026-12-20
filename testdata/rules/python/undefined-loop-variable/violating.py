def f(items):
    for item in items:
        pass
    return item


def walrus_in_a_comprehension_of_another_name(xs, ys, find, use):
    if any((hit := find(x)) for x in xs):
        use(hit)
    for item in ys:
        print(item)
    return item


def read_after_a_loop_without_other_binding(xs):
    for i in xs:
        pass
    print(i)


def comprehension_binds_another_name(xs, ys, find, use):
    for hit in ys:
        print(hit)
    if any(x for x in xs if (seen := find(x))):
        use(hit, seen)


def comprehension_target_is_not_the_walrus_name(xs, ys, use):
    for hit in ys:
        print(hit)
    use([hit for hit in xs])
    return hit


def walrus_in_a_lambda_binds_nothing_outside(xs, ys, find, use):
    for hit in ys:
        print(hit)
    check = lambda x: (hit := find(x))
    use(check, hit)
