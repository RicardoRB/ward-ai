import os


class Local:
    def wait(self, *rest):
        return 1


other = Local()
other.wait(1, 0)
text = "os.wait(1, 0)"  # os.wait(1, 0)
text2 = """os.wait(1, 0)"""


def plain():
    return os.wait(1, 0)


async def outer():
    def inner():
        return os.wait(1, 0)

    return inner
