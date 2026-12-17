def kind(value):
    match value:
        case 1:
            return "one"
        case _:
            return "other"
    match value:
        case 1:
            return "one"
        case other:
            return other
    # match value: case 1: pass
    _text = "match value: case 1: pass"
