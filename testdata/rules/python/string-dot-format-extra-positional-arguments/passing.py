value = "{0}{1}".format(1, 2)


class Err(Exception):
    def __repr__(self):
        return "{}.{} {!r}: {} ".format(
            self.__class__.__module__,
            self.__class__.__name__,
            self.__class__.__doc__,
            " ".join(map(str, self.args)),
            # repr(self.args)
        )
