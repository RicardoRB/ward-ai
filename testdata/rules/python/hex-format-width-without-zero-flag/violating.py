def escape(text):
    return "".join("\\x%2x" % ord(c) for c in text)


def url_quote(c):
    return "%%%2X" % ord(c)


def unicode_escape(c):
    return "\\u{:4x}".format(ord(c))


def interpolated(c):
    return f"\\x{c:2x}"


def raw_prefix(c):
    return r"\x%3x" % c


def left_aligned(c):
    return "\\x%-2x" % c


def aligned_with_spaces(c):
    return "\\x{: >2x}".format(c)


def percent_in_format(c):
    return "%{:2X}".format(c)


def several_fields(a, b):
    return "{:02x}\\x{:2x}".format(a, b)


def implicit_concatenation(c):
    return "\\x" "%2x" % c
