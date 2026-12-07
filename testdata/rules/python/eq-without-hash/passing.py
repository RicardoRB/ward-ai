class Point:
    def __eq__(self, other):
        return True

    def __hash__(self):
        return 1


class TestMock:
    def test_one(self, runner):
        runner.write(
            """
            class NumpyLike:
                def __init__(self, value):
                    self.value = value
                def __eq__(self, other):
                    raise ValueError("no")
            """
        )
