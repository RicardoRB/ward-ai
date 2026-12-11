import py


class Local:
    def local(self, *rest):
        return 1


other = Local()
other.local('a')
text = "py.path.local('a')"  # py.path.local('a')
text2 = """py.path.local('a')"""
