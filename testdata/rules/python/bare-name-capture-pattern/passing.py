v = 1
match v:
    case 1:
        pass
    case _:
        pass
match v:
    case x if x > 0:
        pass
    case y:
        pass
def indent(option):
    match option:
        case None | False:
            return 0
        case True:
            return -1
        case int():
            return max(option, 0)
        case _:
            return 1
