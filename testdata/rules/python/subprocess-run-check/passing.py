import subprocess


subprocess.run(["ls"], check=True)


def lsof():
    subprocess.run(("lsof", "-v"), check=True)
