class BrokenError(Exception):
    pass


class Plain:
    pass


class Holder(dict):
    pass


class Warned(Warning):
    pass


# class Broken(Exception):
text = "class Broken(Exception): pass"
