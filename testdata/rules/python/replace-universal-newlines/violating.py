import subprocess

subprocess.run(['ls'], universal_newlines=True)
subprocess.check_output(['ls'], shell=False, universal_newlines=True)
