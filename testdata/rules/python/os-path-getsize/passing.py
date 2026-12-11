import os


class Local:
    def getsize(self, *rest):
        return 1


other = Local()
other.getsize('a')
text = "os.path.getsize('a')"  # os.path.getsize('a')
text2 = """os.path.getsize('a')"""
