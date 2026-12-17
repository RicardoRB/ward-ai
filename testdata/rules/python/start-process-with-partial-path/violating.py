import subprocess


def go(path):
    subprocess.run(["ls", "-l"])
    subprocess.Popen(["ruff"])
    subprocess.check_output(["git", "status"], cwd=path)
