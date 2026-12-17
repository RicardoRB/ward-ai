import os


class Local:
    def listdir(self, *rest):
        return 1


other = Local()
other.listdir('.')
text = "os.listdir('.')"  # os.listdir('.')
text2 = """os.listdir('.')"""
