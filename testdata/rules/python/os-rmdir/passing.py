import os


class Local:
    def rmdir(self, *rest):
        return 1


other = Local()
other.rmdir('a')
text = "os.rmdir('a')"  # os.rmdir('a')
text2 = """os.rmdir('a')"""
