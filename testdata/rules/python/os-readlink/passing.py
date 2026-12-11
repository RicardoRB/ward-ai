import os


class Local:
    def readlink(self, *rest):
        return 1


other = Local()
other.readlink('a')
text = "os.readlink('a')"  # os.readlink('a')
text2 = """os.readlink('a')"""
