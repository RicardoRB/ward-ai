import os


class Local:
    def abspath(self, *rest):
        return 1


other = Local()
other.abspath('a')
text = "os.path.abspath('a')"  # os.path.abspath('a')
text2 = """os.path.abspath('a')"""
