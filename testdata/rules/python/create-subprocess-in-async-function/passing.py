import subprocess


class Local:
    def Popen(self, *rest):
        return 1


other = Local()
other.Popen(['ls'])
text = "subprocess.Popen(['ls'])"  # subprocess.Popen(['ls'])
text2 = """subprocess.Popen(['ls'])"""


def plain():
    return subprocess.Popen(['ls'])


async def outer():
    def inner():
        return subprocess.Popen(['ls'])

    return inner
