class Base(TestCase):
    def narrow(self, value):
        assert isinstance(value, str)
        return value


class Api(django.test.TestCase):
    def helper(self, value):
        assert value
