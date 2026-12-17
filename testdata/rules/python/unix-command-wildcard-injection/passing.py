import os
import subprocess


def go(name):
    os.system("chmod 777 file")
    os.system("ls *")
    subprocess.run(["tar", "czf", "backup.tgz", name])
    note = "chmod 777 *"
    # os.system("chmod 777 *")
    return note
