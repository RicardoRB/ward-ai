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
    # try: task() except ValueError: pass
    _text = "try: task() except ValueError: pass"


try:
    work()
except KeyError:
    pass  # already gone

try:
    work()
except KeyError:
    # nothing to remove
    pass

try:
    work()
except KeyError as ignored:
    pass

try:
    work()
except KeyError as _:
    ...
