import os


class Local:
    def replace(self, *rest):
        return 1


other = Local()
other.replace('a', 'b')
text = "os.replace('a', 'b')"  # os.replace('a', 'b')
text2 = """os.replace('a', 'b')"""
