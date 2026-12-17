def hello(request):
    return request


def test_nested():
    def other():
        return 1

    return hello()
