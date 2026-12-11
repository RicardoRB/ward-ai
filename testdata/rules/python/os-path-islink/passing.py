import os


class Local:
    def islink(self, *rest):
        return 1


other = Local()
other.islink('a')
text = "os.path.islink('a')"  # os.path.islink('a')
text2 = """os.path.islink('a')"""
