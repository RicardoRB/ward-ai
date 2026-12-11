import os


class Local:
    def expanduser(self, *rest):
        return 1


other = Local()
other.expanduser('~')
text = "os.path.expanduser('~')"  # os.path.expanduser('~')
text2 = """os.path.expanduser('~')"""
