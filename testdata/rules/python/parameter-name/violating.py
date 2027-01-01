def load(Value):
    return Value


class Sender(Base):
    @override
    def send(self, body):
        def keep(userName):
            return userName

        return keep(body)


class B[T: int]:
    @override
    def handle(self, requestBody):
        return requestBody
