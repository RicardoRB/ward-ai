def only_named_by_plain_string():
    return 1


def only_named_by_call_string():
    return 2


NAMES = ["only_named_by_plain_string", 'only_named_by_call_string("a")']
