import os


class Local:
    def commonprefix(self, *rest):
        return 1


other = Local()
other.commonprefix(['a/b', 'a/c'])
text = "os.path.commonprefix(['a/b', 'a/c'])"  # os.path.commonprefix(['a/b', 'a/c'])
text2 = """os.path.commonprefix(['a/b', 'a/c'])"""
