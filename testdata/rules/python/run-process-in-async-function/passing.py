import subprocess


class Local:
    def run(self, *rest):
        return 1


other = Local()
other.run(['ls'])
text = "subprocess.run(['ls'])"  # subprocess.run(['ls'])
text2 = """subprocess.run(['ls'])"""


def plain():
    return subprocess.run(['ls'])


async def outer():
    def inner():
        return subprocess.run(['ls'])

    return inner
