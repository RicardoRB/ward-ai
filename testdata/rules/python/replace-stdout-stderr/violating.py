import subprocess

subprocess.run(['ls'], stdout=subprocess.PIPE, stderr=subprocess.PIPE)
