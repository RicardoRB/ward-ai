def f():
    value = 1
    print(value)
try:
    import json
except ImportError:
    json = None
print(json)


def keyed(rows):
    pairs = {email.name: email for email in rows}
    email = "last"
    return pairs, email


class Interrupted(Exception):
    pass


class Session:
    Interrupted = Interrupted


def first(select):
    return (
        select_expr
        if isinstance((select_expr := select[0]), tuple)
        else [select_expr]
    )
