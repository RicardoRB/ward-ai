import subprocess


def run(command):
    subprocess.run(command, shell=True)
    execute(command, shell=False)
    execute(command)
    note = "execute(command, shell=True)"
    # execute(command, shell=True)
    return note
