import os


class Local:
    def getatime(self, *rest):
        return 1


other = Local()
other.getatime('a')
text = "os.path.getatime('a')"  # os.path.getatime('a')
text2 = """os.path.getatime('a')"""
