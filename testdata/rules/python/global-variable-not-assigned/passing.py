def bump():
    global counter
    counter = 1


def reload():
    global setting
    from vendor import setting


def renamed():
    global setting
    import vendor as setting


def forget():
    global setting
    del setting
