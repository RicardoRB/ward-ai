import subprocess


def go(path, command):
    subprocess.run(["/usr/bin/ls", "-l"])
    subprocess.run([path, "-l"])
    subprocess.run(command)
    subprocess.run(["./tool", "-l"])
    note = 'subprocess.run(["ls"])'
    # subprocess.run(["ls"])
    return note
