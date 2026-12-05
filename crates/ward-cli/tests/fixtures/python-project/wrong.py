from errors import Base, Sub


def run(go, log):
    try:
        go()
    except Base:
        raise
    except Sub:
        log()
