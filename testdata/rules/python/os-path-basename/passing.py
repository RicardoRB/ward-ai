import os


class Local:
    def basename(self, *rest):
        return 1


other = Local()
other.basename('a/b')
text = "os.path.basename('a/b')"  # os.path.basename('a/b')
text2 = """os.path.basename('a/b')"""
