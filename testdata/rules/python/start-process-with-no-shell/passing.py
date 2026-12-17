import os


def go(program, args, runner):
    runner.execv(program, args)
    note = "os.execv(program, args)"
    # os.execv(program, args)
    return os.getcwd(), note


def execv(program, args):
    return program


def other(program, args):
    return execv(program, args)
