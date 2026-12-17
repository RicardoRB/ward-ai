import subprocess

subprocess.run(['ls'], capture_output=True)
subprocess.run(['ls'], stdout=subprocess.PIPE)
subprocess.run(['ls'], stdout=subprocess.PIPE, stderr=subprocess.STDOUT)

# subprocess.run(a, stdout=PIPE, stderr=PIPE)
_quoted = 'subprocess.run(a, stdout=PIPE, stderr=PIPE)'
