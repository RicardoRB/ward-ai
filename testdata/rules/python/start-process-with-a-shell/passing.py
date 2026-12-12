import os
import subprocess


def go(command, runner):
    runner.system(command)
    subprocess.run([command])
    note = "os.system(command)"
    # os.system(command)
    return os.getcwd(), note


def system(command):
    return command


def other(command):
    return system(command)
