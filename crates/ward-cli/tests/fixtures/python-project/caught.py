from errors import Base, Sub


def run(go, log):
    try:
        go()
    except Sub:
        raise
    except Base:
        log()
