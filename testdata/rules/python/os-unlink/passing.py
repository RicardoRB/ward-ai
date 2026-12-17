import os


class Local:
    def unlink(self, *rest):
        return 1


other = Local()
other.unlink('a')
text = "os.unlink('a')"  # os.unlink('a')
text2 = """os.unlink('a')"""
