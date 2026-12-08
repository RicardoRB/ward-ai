import subprocess


subprocess.run(["ls"], check=True)


def lsof():
    subprocess.run(("lsof", "-v"), check=True)


def open_files():
    return subprocess.run(
        ("lsof", "-Ffn0", "-p", str(os.getpid())),
        stdout=subprocess.PIPE,
        stderr=subprocess.DEVNULL,
        check=True,
        text=True,
        encoding=locale.getpreferredencoding(False),
    ).stdout
