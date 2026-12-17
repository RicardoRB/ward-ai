def a(x):
    if x:
        raise ValueError("x")
    run()


def b(x):
    if x:
        y = 1
    else:
        raise ValueError("x")


def c(x):
    if x:
        log(x)
        raise ValueError("x")
    log(x)

# raise else
text = "raise else"
