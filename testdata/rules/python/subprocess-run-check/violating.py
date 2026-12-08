import subprocess


subprocess.run(["ls"])


subprocess.run(("lsof", "-v"))


def nested():
    subprocess.run(("lsof", str(os.getpid())), env=dict(check=1))
