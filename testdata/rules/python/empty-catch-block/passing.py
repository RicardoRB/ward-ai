def run(task, log):
    try:
        task()
    except ValueError:
        log("failed")
    try:
        task()
    except ValueError:
        pass
        log("failed")
    try:
        task()
    finally:
        pass
    # try: task() except ValueError: pass
    _text = "try: task() except ValueError: pass"
