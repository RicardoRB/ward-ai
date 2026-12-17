import sys


def local():
    return 1


text = 'exit(1)'  # exit(1) quit(1)
sys.exit(1)
local()


def exit(code):
    return code


exit(1)
