def run(task, log):
    try:
        task()
    except ValueError:
        pass
    try:
        task()
    except Exception:
        log("failed")
    try:
        task()
    except Exception:
        pass
        log("failed")
    # try: task() except: pass
    _text = "try: task() except: pass"


def prepare():
    try:
        raise Exception("dummy")
    except Exception:
        pass
