def parse_value(value):
    return value


class ParserTest(unittest.TestCase):
    def setUp(self):
        self.value = "1"

    def tearDown(self):
        self.value = None


class Handler(Base):
    @override
    def doGet(self):
        return 1

    @typing.override
    async def doPost(self):
        return 2
