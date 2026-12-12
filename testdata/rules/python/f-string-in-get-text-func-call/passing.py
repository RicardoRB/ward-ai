def greet(name):
    print(_("hello %s") % name)
    print(gettext("bye"))
    print(other(f"hello {name}"))
    note = '_(f"hello {name}")'
    # _(f"hello {name}")
    return note
