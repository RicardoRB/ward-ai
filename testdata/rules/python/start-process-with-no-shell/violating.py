import os
from os import execv


def go(program, args):
    os.execv(program, args)
    os.spawnl(os.P_NOWAIT, program, program)
    os.startfile(program)
    execv(program, args)
