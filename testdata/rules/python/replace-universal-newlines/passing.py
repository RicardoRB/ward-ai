import subprocess

subprocess.run(['ls'], text=True)
subprocess.run(['ls'], universal_newlines=False)

# subprocess.run(a, universal_newlines=True)
_quoted = 'subprocess.run(a, universal_newlines=True)'
