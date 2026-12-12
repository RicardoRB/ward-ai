import os


class Local:
    def isfile(self, *rest):
        return 1


other = Local()
other.isfile('a')
text = "os.path.isfile('a')"  # os.path.isfile('a')
text2 = """os.path.isfile('a')"""
