for i in range(2):
    def inner():
        return i
    print(inner)


def stored_key(targets, items, score, keys):
    for target in targets:
        keys.append(lambda item: score(item, target))


def returned_key(targets, score):
    for target in targets:
        if target:
            return lambda item: score(item, target)


def key_of_an_unknown_function(targets, items, score, build):
    for target in targets:
        build(items, key=lambda item: score(item, target))


def key_kept_by_a_lazy_function(targets, items, score, groupby):
    for target in targets:
        yield groupby(items, key=lambda item: score(item, target))


def key_function_named_in_the_loop(targets, items, score):
    for target in targets:
        def by_target(item):
            return score(item, target)

        print(sorted(items, key=by_target))


def key_of_a_lambda_that_makes_a_lambda(targets, items, score):
    for target in targets:
        print(sorted(items, key=lambda item: lambda: score(item, target)))


def imported_name_that_is_not_the_builtin(targets, items, score):
    from numpy import max

    for target in targets:
        print(max(items, key=lambda item: score(item, target)))
