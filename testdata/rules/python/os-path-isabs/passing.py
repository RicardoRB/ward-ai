import os


class Local:
    def isabs(self, *rest):
        return 1


other = Local()
other.isabs('a')
text = "os.path.isabs('a')"  # os.path.isabs('a')
text2 = """os.path.isabs('a')"""
