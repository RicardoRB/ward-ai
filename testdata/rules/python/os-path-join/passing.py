import os


class Local:
    def join(self, *rest):
        return 1


other = Local()
other.join('a', 'b')
text = "os.path.join('a', 'b')"  # os.path.join('a', 'b')
text2 = """os.path.join('a', 'b')"""
