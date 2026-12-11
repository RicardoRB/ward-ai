import os


class Local:
    def getcwd(self, *rest):
        return 1


other = Local()
other.getcwd()
text = "os.getcwd()"  # os.getcwd()
text2 = """os.getcwd()"""
