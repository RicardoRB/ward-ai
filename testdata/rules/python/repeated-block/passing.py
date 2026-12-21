def three_copies(options):
    if options.get("host") is None:
        raise ValueError("host is missing")
    if options.get("port") is None:
        raise ValueError("port is missing")
    if options.get("user") is None:
        raise ValueError("user is missing")


def different_shapes(options, log):
    if options.get("host") is None:
        raise ValueError("host is missing")
    if options.get("port") is None:
        log.warning("port is missing")
    if options.get("user") is None:
        raise ValueError("user is missing")
    if options.get("password"):
        raise ValueError("password is missing")
    if options.get("database") is None:
        raise KeyError("database is missing")


def different_names(options):
    if options.host is None:
        raise ValueError("host")
    if options.port is None:
        raise ValueError("port")
    if options.user is None:
        raise ValueError("user")
    if options.password is None:
        raise ValueError("password")


def elif_chain(kind):
    if kind == "a":
        return handle_a(kind)
    elif kind == "b":
        return handle_b(kind)
    elif kind == "c":
        return handle_c(kind)
    elif kind == "d":
        return handle_d(kind)
    elif kind == "e":
        return handle_e(kind)


def dispatch_on_literals(kind):
    if kind == "a":
        return 1
    if kind == "b":
        return 2
    if kind == "c":
        return 3
    if kind == "d":
        return 4
    if kind == "e":
        return 5


def skips(items):
    for item in items:
        if item == 1:
            continue
        if item == 2:
            continue
        if item == 3:
            continue
        if item == 4:
            continue


def with_else(value, out):
    if value == 1:
        out.append("one")
    else:
        out.append("other")
    if value == 2:
        out.append("two")
    else:
        out.append("other")
    if value == 3:
        out.append("three")
    else:
        out.append("other")
    if value == 4:
        out.append("four")
    else:
        out.append("other")


def separate_blocks(value, out):
    if value == 1:
        out.append("one")
    for item in out:
        if item == 2:
            out.append("two")
    while value:
        if value == 3:
            out.append("three")
        value -= 1
    if value == 4:
        out.append("four")


if __name__ == "__main__":
    flag = 1
    if flag == 1:
        print("a")
    if flag == 1:
        print("b")
    if flag == 1:
        print("c")
    if flag == 1:
        print("d")


def a_string_and_a_comment():
    # if x: y()  if x: y()  if x: y()  if x: y()
    return "if x: y()"
