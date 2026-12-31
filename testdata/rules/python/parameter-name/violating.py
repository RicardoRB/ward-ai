def load(Value):
    return Value


class Sender(Base):
    @override
    def send(self, body):
        def keep(userName):
            return userName

        return keep(body)
