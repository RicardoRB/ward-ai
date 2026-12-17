class A:
    pass


class B(A):
    pass


obj = A()
obj.__class__ = B
# obj.__class__ = 1
_quoted = 'obj.__class__ = 1'
