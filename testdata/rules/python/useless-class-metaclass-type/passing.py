class Plain:
    pass


class Child(Base, metaclass=Meta):
    pass

# class Plain(metaclass=type): pass
_quoted = 'class Plain(metaclass=type): pass'
