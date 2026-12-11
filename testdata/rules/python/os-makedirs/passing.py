import os


class Local:
    def makedirs(self, *rest):
        return 1


other = Local()
other.makedirs('a/b')
text = "os.makedirs('a/b')"  # os.makedirs('a/b')
text2 = """os.makedirs('a/b')"""
