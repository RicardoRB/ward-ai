class Money:
    def __init__(self):
        self.cents = 0

    def __repr__(self):
        return "Money"
# def __money__(self):
_quoted = 'def __money__(self):'


class Page:
    def __html__(self):
        return ""


class Alias:
    def __mro_entries__(self, bases):
        return ()
