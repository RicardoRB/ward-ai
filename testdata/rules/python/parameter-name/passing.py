def load(value):
    return value


def on_error(_: Exception, __):
    return "failed"

from typing import override


class Handler(Base):
    @override
    def handle(self, requestBody):
        return requestBody


class A[T: int](Base):
    @override
    def handle(self, requestBody):
        return requestBody
