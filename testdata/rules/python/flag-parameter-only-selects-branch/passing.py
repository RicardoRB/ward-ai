def passed_on(config, quiet):
    if quiet:
        return 1
    return inner(config, quiet)


passed_on(cfg, True)


def combined(config, quiet, debug):
    if quiet and debug:
        return 1
    return 2


combined(cfg, True, False)


def not_literal(config, quiet):
    if quiet:
        return 1
    return 2


not_literal(cfg, flag)
not_literal(cfg, quiet=flag)


def never_called(config, quiet):
    if quiet:
        return 1
    return 2


def defined_twice(config, quiet):
    if quiet:
        return 1
    return 2


def defined_twice(config, quiet, extra):
    return 3


defined_twice(cfg, True, 1)


def loop_flag(items, again):
    while again:
        items.pop()
    return items


loop_flag([], True)


def stored(config, quiet):
    config.quiet = quiet
    return 1 if quiet else 2


stored(cfg, False)


def attribute_name(config, quiet):
    if config.quiet:
        return 1
    return 2


attribute_name(cfg, True)


def keyword_label(config, quiet):
    if quiet:
        return call(quiet=quiet)
    return 2


keyword_label(cfg, True)


def unused(config, quiet):
    return config


unused(cfg, True)


@cache
def decorated(config, quiet):
    if quiet:
        return 1
    return 2


decorated(cfg, True)


def number_flag(config, level):
    if level:
        return 1
    return 2


number_flag(cfg, 3)


def annotated(config, name: str):
    if name:
        return 1
    return 2


annotated(cfg, True)


def comprehension(items, keep):
    return [item for item in items if keep]


comprehension([], True)


class Store:
    def write(self, record, force):
        if force:
            return 1
        return 2

    def read(self, record):
        return write(record, True)


def write(record, force):
    return record, force


def method_called_by_name(record):
    write(record, True)
