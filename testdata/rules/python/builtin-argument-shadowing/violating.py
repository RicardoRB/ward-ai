def build(list, size):
    return list


def other(name, id=0, *, type):
    return name


class Writer(Base):
    @override
    def write(self, data):
        def keep(id):
            return id

        return keep(data)
