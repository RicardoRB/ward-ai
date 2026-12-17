import os


class Local:
    def isdir(self, *rest):
        return 1


other = Local()
other.isdir('a')
text = "os.path.isdir('a')"  # os.path.isdir('a')
text2 = """os.path.isdir('a')"""
