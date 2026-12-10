def route(command, point):
    match command:
        case "go" | "run":
            pass
        case 1 | 2.5 | -3 | 1 + 2j:
            pass
        case None | True | False:
            pass
        case b"bytes" | f"{x}" if False:
            pass
        case [first, second, *others]:
            pass
        case (only,):
            pass
        case []:
            pass
        case [*_]:
            pass
        case Point(x=0, y=0):
            pass
        case Point(1, 2, z=3) as origin:
            pass
        case pkg.Shape(side=side) if side > 2:
            pass
        case {"key": value, **rest}:
            pass
        case {}:
            pass
        case {1: one, pkg.CONST: two}:
            pass
        case str() | int():
            pass
        case (inner as name):
            pass
        case pkg.CONSTANT:
            pass
        case _:
            pass
    match (point, command):
        case (0, 0), "x":
            pass
        case [1, 2], _:
            pass
    match (point):
        case x if x:
            pass
