import os


class Local:
    def stat(self, *rest):
        return 1


other = Local()
other.stat('a')
text = "os.stat('a')"  # os.stat('a')
text2 = """os.stat('a')"""
