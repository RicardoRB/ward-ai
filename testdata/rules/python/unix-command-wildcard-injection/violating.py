import os
import subprocess


def go():
    os.system("chmod 777 *")
    os.popen("tar czf backup.tgz *")
    subprocess.run("rsync -a * remote:", shell=True)
