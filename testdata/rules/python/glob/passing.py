import glob


class Local:
    def glob(self, *rest):
        return 1


other = Local()
other.glob('*.py')
text = "glob.glob('*.py')"  # glob.glob('*.py')
text2 = """glob.glob('*.py')"""
