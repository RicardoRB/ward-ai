import os


class Local:
    def getctime(self, *rest):
        return 1


other = Local()
other.getctime('a')
text = "os.path.getctime('a')"  # os.path.getctime('a')
text2 = """os.path.getctime('a')"""
