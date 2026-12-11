import os


class Local:
    def rename(self, *rest):
        return 1


other = Local()
other.rename('a', 'b')
text = "os.rename('a', 'b')"  # os.rename('a', 'b')
text2 = """os.rename('a', 'b')"""
