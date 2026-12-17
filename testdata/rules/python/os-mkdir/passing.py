import os


class Local:
    def mkdir(self, *rest):
        return 1


other = Local()
other.mkdir('a')
text = "os.mkdir('a')"  # os.mkdir('a')
text2 = """os.mkdir('a')"""
