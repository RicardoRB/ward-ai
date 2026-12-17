import os


class Local:
    def dirname(self, *rest):
        return 1


other = Local()
other.dirname('a/b')
text = "os.path.dirname('a/b')"  # os.path.dirname('a/b')
text2 = """os.path.dirname('a/b')"""
