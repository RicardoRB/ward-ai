def run(task):
    try:
        task()
    except ValueError:
        pass
    try:
        task()
    except:
        ...


try:
    work()
except KeyError:
    pass  # already gone
except ValueError as error:
    pass
