import os


class Local:
    def samefile(self, *rest):
        return 1


other = Local()
other.samefile('a', 'b')
text = "os.path.samefile('a', 'b')"  # os.path.samefile('a', 'b')
text2 = """os.path.samefile('a', 'b')"""
