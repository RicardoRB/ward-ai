import os


class Local:
    def symlink(self, *rest):
        return 1


other = Local()
other.symlink('a', 'b')
text = "os.symlink('a', 'b')"  # os.symlink('a', 'b')
text2 = """os.symlink('a', 'b')"""
