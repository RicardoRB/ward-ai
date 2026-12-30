def load(value):
    return value


def on_error(_: Exception, __):
    return "failed"


class Handler(Base):
    @override
    def handle(self, requestBody):
        return requestBody
