class HttpServer:
    pass


def parse_response(value):
    return value

from typing import override


class Reader(Base):
    @override
    def parseHTTPHeader(self):
        return 1
