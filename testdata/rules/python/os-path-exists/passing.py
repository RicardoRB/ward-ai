import os


class Local:
    def exists(self, *rest):
        return 1


other = Local()
other.exists('a')
text = "os.path.exists('a')"  # os.path.exists('a')
text2 = """os.path.exists('a')"""
