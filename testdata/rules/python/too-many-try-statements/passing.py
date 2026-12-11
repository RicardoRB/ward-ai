def run(a):
    try:
        a.one()
    except ValueError:
        a.two()
        a.three()


def guarded(a):
    try:
        if a.ready():
            a.one()
            a.two()
    except ValueError:
        return None
