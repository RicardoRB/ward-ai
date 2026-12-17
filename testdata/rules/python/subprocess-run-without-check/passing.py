import subprocess


class Local:
    def run(self, *rest):
        return 1


other = Local()
other.run(['ls'])
text = "subprocess.run(['ls'])"  # subprocess.run(['ls'])
text2 = """subprocess.run(['ls'])"""
subprocess.run(['ls'], check=True)
subprocess.run(['ls'], check=False)
