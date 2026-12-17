def run(task):
    try:
        task()
    except:
        pass
    try:
        task()
    except Exception:
        pass
    try:
        task()
    except BaseException:
        ...
