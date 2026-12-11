import os


class Local:
    def chmod(self, *rest):
        return 1


other = Local()
other.chmod('a', 0o600)
text = "os.chmod('a', 0o600)"  # os.chmod('a', 0o600)
text2 = """os.chmod('a', 0o600)"""
