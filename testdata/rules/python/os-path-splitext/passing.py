import os


class Local:
    def splitext(self, *rest):
        return 1


other = Local()
other.splitext('a.txt')
text = "os.path.splitext('a.txt')"  # os.path.splitext('a.txt')
text2 = """os.path.splitext('a.txt')"""
