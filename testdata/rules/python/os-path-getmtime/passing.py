import os


class Local:
    def getmtime(self, *rest):
        return 1


other = Local()
other.getmtime('a')
text = "os.path.getmtime('a')"  # os.path.getmtime('a')
text2 = """os.path.getmtime('a')"""
