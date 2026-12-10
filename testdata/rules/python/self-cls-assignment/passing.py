class Box:
    def reset(self):
        value = None
        return value


def get_class(class_id):
    cls = REGISTRY.get(class_id)
    return cls


class Pair:
    def swap(first, self):
        self = first
        return self

    @staticmethod
    def make(self):
        self = 1
        return self

    def outer(self):
        def inner(self):
            self = 1
            return self

        return inner
