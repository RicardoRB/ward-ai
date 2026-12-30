def mentioned_in_a_sentence():
    return 1


def part_of_a_longer_identifier():
    return 2


def named_in_a_docstring():
    return 3


def named_in_a_comment():
    return 4


def named_only_inside_itself():
    return "named_only_inside_itself"


def named_in_an_open_call():
    return 6


def describe():
    "named_in_a_docstring"
    # "named_in_a_comment"
    return [
        "run mentioned_in_a_sentence first",
        "part_of_a_longer_identifier_v2",
        "path/to/mentioned_in_a_sentence",
        "named_in_an_open_call(",
    ]


describe()
