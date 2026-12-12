import os
import subprocess
from os import system


def go(command):
    os.system(command)
    os.popen("ls")
    subprocess.getoutput(command)
    system(command)
