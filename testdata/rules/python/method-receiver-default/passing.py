class A:
    @staticmethod
    def helper(x=None):
        return x

    def go(self, x=1):
        def inner(a=1):
            return a
        return inner(x)

    def only(self):
        pass


def free(a=1):
    return a

# def run(self=None): pass
TEXT = "def run(self=None): pass"
