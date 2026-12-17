def run(task):
    try:
        task()
    except ValueError:
        pass
    try:
        task()
    except:
        ...
