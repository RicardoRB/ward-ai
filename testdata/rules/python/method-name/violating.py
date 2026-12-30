def ParseValue(value):
    return value


class Sender(Base):
    @override
    def send(self):
        def sendNow():
            return 1

        return sendNow()


def override(function):
    return function


class Local:
    @override
    def doLocal(self):
        return 1
