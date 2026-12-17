import os


class Local:
    def remove(self, *rest):
        return 1


other = Local()
other.remove('a')
text = "os.remove('a')"  # os.remove('a')
text2 = """os.remove('a')"""
