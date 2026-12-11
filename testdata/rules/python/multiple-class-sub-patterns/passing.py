class C:
    pass


def f(x):
    match x:
        case C(a=1, b=2):
            return 1
# case C(a=1, a=2):
_quoted = 'case C(a=1, a=2):'
