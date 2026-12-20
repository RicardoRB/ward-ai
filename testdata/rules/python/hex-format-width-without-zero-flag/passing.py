def zero_flag(c):
    return "\\x%02x" % ord(c)


def zero_flag_format(c):
    return "\\x{:02x}".format(ord(c))


def zero_flag_interpolated(c):
    return f"\\x{c:02x}"


def zero_fill(c):
    return "\\x{:0>2x}".format(c)


def no_escape_before(c):
    return "value: %2x" % c


def after_other_text(c):
    return "\\x7f%2x" % c


def decimal(c):
    return "\\x%2d" % c


def no_width(c):
    return "\\x%x" % c


def not_a_format():
    return "\\x%2x"


def doubled_braces(c):
    return "\\x{{:2x}}".format(c)


def doubled_percent(c):
    return "%%2x" % ()


def other_method(c):
    return "\\x%2x".upper()


def bytes_literal(c):
    return b"\\x%2x" % c


def separate_literals(c):
    return "\\x" + "%2x" % c


def right_operand(c):
    return c % "\\x%2x"


def zero_flag_after_text(c):
    return "%%%02X" % ord(c)


def interpolated_without_spec(c):
    return f"\\x{c}"
